use crate::{encoder, settings::Config};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub adapter: u32,
    pub output: u32,
    pub size: [u32; 2],
    pub vendor: u32,
}
#[cfg(windows)]
pub fn monitors() -> Result<Vec<(usize, String, Screen)>, String> {
    let mut items = Vec::new();
    use windows::Win32::Graphics::Dxgi::*;
    // SAFETY: DXGI returns owned COM interfaces, retained until enumeration completes.
    // The HMONITOR is only compared by value. No raw pointer is dereferenced.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| e.to_string())?;
        for adapter in 0.. {
            let Ok(gpu) = factory.EnumAdapters1(adapter) else {
                break;
            };
            for output in 0.. {
                let Ok(port) = gpu.EnumOutputs(output) else {
                    break;
                };
                let desc = port.GetDesc().map_err(|e| e.to_string())?;
                if !desc.Monitor.0.is_null() && desc.AttachedToDesktop.as_bool() {
                    let r = desc.DesktopCoordinates;
                    let label = String::from_utf16_lossy(&desc.DeviceName)
                        .trim_end_matches(char::from(0))
                        .trim_start_matches([char::from(92), char::from(46)])
                        .to_owned();
                    items.push((
                        desc.Monitor.0 as usize,
                        format!(
                            "{}   ·   {} × {}",
                            label,
                            r.right - r.left,
                            r.bottom - r.top
                        ),
                        Screen {
                            adapter,
                            output,
                            size: [(r.right - r.left) as u32, (r.bottom - r.top) as u32],
                            vendor: gpu.GetDesc1().map_err(|e| e.to_string())?.VendorId,
                        },
                    ));
                }
            }
        }
    }
    Ok(items)
}
#[cfg(windows)]
pub fn resolve(m: usize) -> Result<Screen, String> {
    monitors()?
        .into_iter()
        .find(|p| p.0 == m)
        .map(|p| p.2)
        .ok_or("Монитор отключён".into())
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Path {
    Direct,
    Gpu,
    Download,
    Software,
}
impl Screen {
    pub fn device(self) -> Command {
        let mut cmd = encoder::ff();
        cmd.args([
            "-init_hw_device",
            &format!("d3d11va=screen:{}", self.adapter),
            "-filter_hw_device",
            "screen",
        ]);
        cmd
    }
    pub fn command(self, c: &Config, path: Path, name: &str) -> Result<Command, String> {
        let mut cmd = self.device();
        let [w, h] = self.size;
        let [a, b] = c.size;
        let mut graph = format!(
            "ddagrab=output_idx={}:draw_mouse=1:framerate={}:dup_frames=1",
            self.output, c.fps
        );
        if path == Path::Direct {
            if [w, h] != [a, b] {
                return Err("Native dimensions required".into());
            }
        } else if path == Path::Gpu {
            if (w * b).abs_diff(h * a) > h {
                return Err("Letterboxing required".into());
            }
            graph.push_str(&format!(",scale_d3d11=width={a}:height={b}:format=nv12"));
            if name.ends_with("_qsv") {
                graph.push_str(",hwmap=derive_device=qsv,format=qsv");
            }
        } else {
            graph.push_str(",hwdownload,format=bgra");
            if [w, h] != [a, b] {
                graph.push_str(&format!(",scale={a}:{b}:flags=fast_bilinear:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={a}:{b}:(ow-iw)/2:(oh-ih)/2"));
            }
            graph.push_str(",format=yuv420p");
        }
        graph.push_str(",setsar=1[v]");
        cmd.args([
            "-filter_complex_threads",
            "1",
            "-filter_complex",
            &graph,
            "-map",
            "[v]",
            "-r",
            &c.fps.to_string(),
            "-fps_mode",
            "cfr",
        ]);
        encoder::options(&mut cmd, c, name, matches!(path, Path::Gpu | Path::Direct));
        if name.ends_with("_nvenc") {
            cmd.args([
                "-preset",
                "p1",
                "-tune",
                "ll",
                "-rc-lookahead",
                "0",
                "-bf",
                "0",
            ]);
        }
        Ok(cmd)
    }
    pub fn candidates(self, c: &Config) -> Vec<(Path, String)> {
        let mut all = vec![];
        let vendor = match self.vendor {
            0x10de => "nvenc",
            0x8086 => "qsv",
            0x1002 => "amf",
            _ => "",
        };
        if vendor == "nvenc" && self.size == c.size {
            all.push((Path::Direct, "h264_nvenc".into()))
        }
        if !vendor.is_empty() {
            all.push((Path::Gpu, format!("h264_{vendor}")));
            all.push((Path::Download, format!("h264_{vendor}")));
        }
        for suffix in ["nvenc", "qsv", "amf"] {
            if suffix != vendor {
                all.push((Path::Download, format!("h264_{suffix}")));
            }
        }
        all.push((Path::Software, "libx264".into()));
        all
    }
}
#[test]
fn all_sizes() {
    let s = Screen {
        adapter: 1,
        output: 2,
        size: [1920, 1080],
        vendor: 0x10de,
    };
    for i in 0..6 {
        let c = Config::new(i);
        let (route, name) = s.candidates(&c).remove(0);
        let args = format!("{:?}", s.command(&c, route, &name).unwrap());
        assert!(args.contains("ddagrab=output_idx=2:draw_mouse=1:framerate=60"));
        assert!(!args.contains("hwdownload"));
        assert!(!args.contains("offset_x"));
        if i != 1 {
            assert!(args.contains(&format!("width={}:height={}", c.size[0], c.size[1])))
        }
        assert_eq!(s.candidates(&c).last().unwrap().0, Path::Software);
    }
}
#[test]
fn interactive_stop() {
    use std::{io::Write, process::Stdio, time::Duration};
    let mut child = encoder::ff()
        .args([
            "-filter_complex",
            "testsrc2=size=128x72:rate=30,realtime[v]",
            "-map",
            "[v]",
            "-stdin",
            "-stats_period",
            "0.1",
            "-progress",
            "pipe:1",
            "-nostats",
            "-frames:v",
            "150",
            "-f",
            "null",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(650));
    child.stdin.take().unwrap().write_all(b"q\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let log = String::from_utf8(output.stdout).unwrap();
    assert!(log.contains("progress=end"));
    let n = log
        .lines()
        .rev()
        .find_map(|s| s.strip_prefix("frame="))
        .unwrap()
        .trim()
        .parse::<usize>()
        .unwrap();
    assert!((1..150).contains(&n));
}

pub const PREVIEW_W: usize = 426;
pub const PREVIEW_H: usize = 240;
pub const PREVIEW_FPS: u32 = 5;
fn thumbnail_filter() -> String {
    format!(
        "scale={PREVIEW_W}:{PREVIEW_H}:flags=fast_bilinear:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={PREVIEW_W}:{PREVIEW_H}:(ow-iw)/2:(oh-ih)/2,format=rgb24"
    )
}
impl Screen {
    pub fn preview_graph(self, gpu: bool) -> String {
        let source = format!(
            "ddagrab=output_idx={}:draw_mouse=1:framerate={PREVIEW_FPS}:dup_frames=1",
            self.output
        );
        if gpu {
            format!(
                "{source},scale_d3d11=width={PREVIEW_W}:height={PREVIEW_H}:format=nv12,hwdownload,format=nv12,format=rgb24[v]"
            )
        } else {
            format!("{source},hwdownload,format=bgra,{}[v]", thumbnail_filter())
        }
    }
}
#[test]
fn preview_format() {
    let screen = Screen {
        adapter: 1,
        output: 2,
        size: [1920, 1080],
        vendor: 0x10de,
    };
    for gpu in [false, true] {
        let graph = screen.preview_graph(gpu);
        assert!(graph.contains("output_idx=2:draw_mouse=1:framerate=5:"));
        assert!(graph.ends_with("format=rgb24[v]"));
    }
    for size in ["1280x720", "800x600", "720x1280"] {
        let input = format!("testsrc2=size={size}:rate={PREVIEW_FPS}:duration=1");
        let out = encoder::ff()
            .args([
                "-f",
                "lavfi",
                "-i",
                &input,
                "-vf",
                &thumbnail_filter(),
                "-threads",
                "1",
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout.len(), 426 * 240 * 3 * 5);
    }
}
