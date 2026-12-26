use crate::{
    app::{PAUSE, STOP, Signal},
    audio::Track,
    desktop::{Path as Route, Screen, resolve},
    diagnostics::Shared,
    settings::Config,
};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::HANDLE, System::JobObjects::*};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
struct Session {
    child: Child,
    _job: OwnedHandle,
}
impl Session {
    fn launch(cmd: &mut Command) -> Result<Self> {
        // SAFETY: CreateJobObjectW returns a fresh owned handle. The structure and
        // borrowed process handle stay valid through synchronous Windows calls.
        unsafe {
            let raw = CreateJobObjectW(None, windows::core::PCWSTR::null())?;
            let job = OwnedHandle::from_raw_handle(raw.0);
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                raw,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                std::mem::size_of_val(&info) as u32,
            )?;
            let mut child = cmd.stdin(Stdio::piped()).spawn()?;
            if let Err(e) = AssignProcessToJobObject(raw, HANDLE(child.as_raw_handle())) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.into());
            }
            Ok(Self { child, _job: job })
        }
    }
    fn quit(&mut self) -> Result<bool> {
        if let Some(mut input) = self.child.stdin.take() {
            let _ = input.write_all(b"q\n");
        }
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait()? {
                return Ok(status.success());
            }
            if start.elapsed() > Duration::from_secs(5) {
                self.child.kill()?;
                self.child.wait()?;
                return Err("DXGI: encoder timeout".into());
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn choose(screen: Screen, c: &Config, state: &Signal, dir: &Path) -> Result<(Route, String)> {
    for (route, name) in screen.candidates(c) {
        if state.load(Ordering::Acquire) == STOP {
            return Err("Stopped".into());
        }
        let Ok(mut cmd) = screen.command(c, route, &name) else {
            continue;
        };
        cmd.args(["-frames:v", "1", "-f", "null", "-"])
            .stderr(fs::File::create(dir.join("encoder.log"))?)
            .stdout(Stdio::null());
        let mut probe = Session::launch(&mut cmd)?;
        let now = Instant::now();
        while now.elapsed() < Duration::from_secs(5) && state.load(Ordering::Acquire) != STOP {
            if let Some(status) = probe.child.try_wait()? {
                if status.success() {
                    return Ok((route, name));
                }
                break;
            }
            thread::sleep(Duration::from_millis(40));
        }
    }
    Err(format!(
        "DXGI: {}",
        fs::read_to_string(dir.join("encoder.log")).unwrap_or_default()
    )
    .into())
}
pub fn record(
    m: usize,
    c: &Config,
    dir: &Path,
    tracks: &mut [Track],
    shared: &Shared,
    state: &Signal,
) -> Result<(u64, String)> {
    let screen = resolve(m)?;

    let (route, name) = choose(screen, c, state, dir)?;
    let fps = c.fps as f64;
    let mut total = 0;
    let mut files = String::new();
    let mut bytes = 0;
    let mut warning = String::new();
    for index in 0.. {
        while state.load(Ordering::Acquire) == PAUSE {
            for t in tracks.iter_mut() {
                t.drain(Instant::now(), 0., 0., true)?;
            }
            thread::sleep(Duration::from_millis(80));
        }
        if state.load(Ordering::Acquire) == STOP {
            break;
        }
        if resolve(m).ok() != Some(screen) {
            warning = "DXGI: display changed".into();
            break;
        }
        let filename = format!("part{index}.mkv");
        let path = dir.join(&filename);
        let mut cmd = screen.command(c, route, &name)?;
        cmd.args([
            "-stdin",
            "-stats_period",
            "0.1",
            "-progress",
            "pipe:1",
            "-nostats",
            "-cluster_time_limit",
            "1000",
        ])
        .arg(&path)
        .stderr(fs::File::create(dir.join("encoder.log"))?)
        .stdout(Stdio::piped());
        let mut session = Session::launch(&mut cmd)?;
        let pipe = session.child.stdout.take().unwrap();
        let frames = Arc::new(AtomicU64::new(0));
        let count = frames.clone();
        let progress = thread::spawn(move || {
            for line in BufReader::new(pipe)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if let Some(n) = line.strip_prefix("frame=") {
                    count.store(n.trim().parse().unwrap_or_default(), Ordering::Release)
                }
            }
        });
        let start = Instant::now();
        let mut origin = None;
        let mut check = start;
        let mut last = start;
        let mut previous = 0;
        let base = total as f64 / fps;
        loop {
            let n = frames.load(Ordering::Acquire);
            if n != previous {
                previous = n;
                last = Instant::now();
            }
            if session.child.try_wait()?.is_some() {
                warning = format!("DXGI: {}", fs::read_to_string(dir.join("encoder.log"))?);
                break;
            }
            if last.elapsed() > Duration::from_secs(8) {
                warning = "DXGI: no frames".into();
                break;
            }
            if state.load(Ordering::Acquire) != 0 {
                break;
            }
            if n > 0 {
                let at = *origin.get_or_insert_with(|| {
                    Instant::now() - Duration::from_secs_f64(n as f64 / fps).min(start.elapsed())
                });
                let elapsed = base + at.elapsed().as_secs_f64();
                for t in tracks.iter_mut() {
                    if let Err(e) = t.drain(at, base, elapsed, false) {
                        warning = e;
                        break;
                    }
                }
                if !warning.is_empty() {
                    break;
                }
                let mut s = shared.lock().unwrap();
                s.elapsed = elapsed;
            }
            if check.elapsed() >= Duration::from_secs(1) {
                check = Instant::now();
                let used = bytes
                    + fs::metadata(&path).map_or(0, |f| f.len())
                    + tracks
                        .iter()
                        .filter_map(|t| fs::metadata(&t.path).ok())
                        .map(|m| m.len())
                        .sum::<u64>();
                shared.lock().unwrap().bytes = used;
                if crate::storage::free(dir) < used + 256 * 1024 * 1024 {
                    warning = "Low disk space".into();
                    break;
                }
                if resolve(m).ok() != Some(screen) {
                    warning = "DXGI: display changed".into();
                    break;
                }
            }
            thread::sleep(Duration::from_millis(32));
        }
        let ok = session.quit()?;
        let _ = progress.join();
        let n = frames.load(Ordering::Acquire);
        if !ok || n == 0 {
            if warning.is_empty() {
                warning = "DXGI: incomplete segment".into()
            }
            break;
        }
        {
            let at = origin.unwrap_or_else(|| {
                Instant::now() - Duration::from_secs_f64(n as f64 / fps).min(start.elapsed())
            });
            for t in tracks.iter_mut() {
                if let Err(e) = t.drain(at, base, base + n as f64 / fps, false) {
                    warning = e;
                }
            }
        }
        total += n;
        bytes += path.metadata()?.len();
        files.push_str(&format!(
            "file '{filename}'\nduration {:.9}\n",
            n as f64 / fps
        ));
        fs::write(dir.join("segments.txt"), &files)?;
        {
            let mut s = shared.lock().unwrap();
            s.elapsed = total as f64 / fps;
        }
        if !warning.is_empty() || state.load(Ordering::Acquire) == STOP {
            break;
        }
    }
    if total == 0 {
        return Err(if warning.is_empty() {
            "DXGI: no video".into()
        } else {
            warning.into()
        });
    }
    Ok((total, warning))
}

pub struct Preview {
    _session: Session,
    reader: thread::JoinHandle<()>,
    pixels: Arc<std::sync::Mutex<Option<eframe::egui::ColorImage>>>,
}
impl Preview {
    pub fn start(
        screen: Screen,
        gpu: bool,
        ctx: eframe::egui::Context,
    ) -> std::result::Result<Self, String> {
        use crate::desktop::{PREVIEW_H, PREVIEW_W};
        use std::io::Read;
        let mut cmd = screen.device();
        cmd.args([
            "-filter_complex_threads",
            "1",
            "-filter_complex",
            &screen.preview_graph(gpu),
            "-map",
            "[v]",
            "-threads",
            "1",
            "-fps_mode",
            "passthrough",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        let mut session = Session::launch(&mut cmd).map_err(|e| e.to_string())?;
        let mut pipe = session.child.stdout.take().unwrap();
        let pixels = Arc::new(std::sync::Mutex::new(None));
        let target = pixels.clone();
        let reader = thread::spawn(move || {
            let mut raw = vec![0; PREVIEW_W * PREVIEW_H * 3];
            while pipe.read_exact(&mut raw).is_ok() {
                let image = eframe::egui::ColorImage::from_rgb([PREVIEW_W, PREVIEW_H], &raw);
                *target.lock().unwrap() = Some(image);
                ctx.request_repaint();
            }
            ctx.request_repaint();
        });
        Ok(Self {
            _session: session,
            reader,
            pixels,
        })
    }
    pub fn done(&self) -> bool {
        self.reader.is_finished()
    }
    pub fn image(&self) -> Option<eframe::egui::ColorImage> {
        self.pixels.lock().unwrap().take()
    }
}
