use crate::{audio::Track, diagnostics::Shared, muxer, settings::Config, storage};
use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::SystemTime,
};
pub type Signal = Arc<AtomicU8>;
pub const RUN: u8 = 0;
pub const PAUSE: u8 = 1;
pub const STOP: u8 = 2;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn record(
    c: Config,
    source: usize,
    devices: [Option<cpal::Device>; 2],
    stats: Shared,
    state: Signal,
) -> Result<String> {
    let folder = storage::folder();
    fs::create_dir_all(&folder)?;
    if storage::free(&folder) < 512 * 1024 * 1024 {
        return Err("Less than 512 MiB available".into());
    }

    if state.load(Ordering::Acquire) == STOP {
        return Ok(String::new());
    }
    stats.lock().unwrap().message.clear();
    let dir = folder.join(format!(
        "Frame-{}.partial",
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_millis()
    ));
    fs::create_dir(&dir)?;
    let mut tracks = vec![];
    let mut missing = Vec::new();
    for (i, device) in devices.into_iter().enumerate() {
        match Track::open(i, device, &dir) {
            Ok(track) => tracks.push(track),
            Err(_) => missing.push(["системный звук", "микрофон"][i]),
        }
    }
    let notice = if missing.is_empty() {
        String::new()
    } else {
        format!("Недоступно: {}", missing.join(", "))
    };
    stats.lock().unwrap().message = notice.clone();
    let (frames, warning) = crate::dxgi::record(source, &c, &dir, &mut tracks, &stats, &state)?;
    stats.lock().unwrap().message = "AAC / mux…".into();
    let mut inputs = vec![];
    for t in &mut tracks {
        t.finish(frames as f64 / c.fps as f64)?;
        inputs.push((t.path.clone(), t.rate));
    }
    let attenuation = match tracks.as_slice() {
        [system, mic] => crate::balance::correction(&system.meter, &mic.meter),
        _ => 1.,
    };
    drop(tracks);
    let path = muxer::finish(&dir, &inputs, attenuation)?;
    stats.lock().unwrap().bytes = path.metadata()?.len();
    for (p, _) in inputs {
        let _ = fs::remove_file(p);
    }
    if let Ok(list) = fs::read_to_string(dir.join("segments.txt")) {
        for i in 0..list.lines().filter(|l| l.starts_with("file ")).count() {
            let _ = fs::remove_file(dir.join(format!("part{i}.mkv")));
        }
        let _ = fs::remove_file(dir.join("segments.txt"));
    }
    let _ = fs::remove_file(dir.join("encoder.log"));
    let _ = fs::remove_dir(dir);
    Ok(format!(
        "{warning} {notice} {}",
        path.file_name().unwrap().to_string_lossy()
    ))
}
