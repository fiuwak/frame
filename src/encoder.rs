use crate::settings::Config;
use std::process::Command;
pub fn ff() -> Command {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = if cfg!(test) {
            Command::new("ffmpeg.exe")
        } else {
            Command::new(crate::engine::path())
        };
        c.creation_flags(0x08000000);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-n"]);
    cmd
}
pub fn options(cmd: &mut Command, c: &Config, name: &str, gpu: bool) {
    let rate = format!("{}M", c.mbps);
    if !gpu {
        cmd.args(["-pix_fmt", "yuv420p"]);
    }
    cmd.args(["-c:v", name, "-b:v", &rate, "-g", &(c.fps * 2).to_string()]);
    if name == "libx264" {
        cmd.args(["-preset", "ultrafast", "-threads", "3"]);
    }
}
