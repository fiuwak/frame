#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod audio;
#[cfg(any(windows, test))]
mod balance;
#[cfg(any(windows, test))]
mod desktop;
#[cfg(windows)]
mod diagnostics;
#[cfg(windows)]
mod dxgi;
#[cfg(any(windows, test))]
mod encoder;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod icon;
#[cfg(any(windows, test))]
mod muxer;
#[cfg(any(windows, test))]
mod settings;
#[cfg(windows)]
mod storage;
#[cfg(windows)]
mod title;

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows 10/11 x64 required");
}

#[cfg(windows)]
mod ui;
#[cfg(windows)]
fn main() -> eframe::Result {
    eframe::run_native(
        "Frame Recorder",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_decorations(false)
                .with_icon(eframe::egui::IconData {
                    rgba: icon::mark(64),
                    width: 64,
                    height: 64,
                })
                .with_inner_size([494., 692.])
                .with_min_inner_size([460., 510.]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(ui::Recorder::new(cc.egui_ctx.clone())))),
    )
}

#[cfg(test)]
#[path = "../eframe/src/native/motion.rs"]
mod motion;
