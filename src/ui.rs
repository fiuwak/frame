use crate::{
    app::*,
    audio::Sources,
    desktop,
    diagnostics::Shared,
    dxgi::Preview,
    engine::Engine,
    settings::{Config, SIZES},
    storage,
};
use eframe::egui::*;
use std::{
    sync::atomic::Ordering,
    thread::{self, JoinHandle},
    time::Duration,
};

pub struct Recorder {
    logo: TextureHandle,
    audio: [Sources; 2],
    preview: Option<Preview>,
    texture: Option<TextureHandle>,
    monitor: Option<usize>,
    attempt: u8,
    enabled: bool,
    screens: Vec<(usize, String, desktop::Screen)>,
    selected: usize,
    size: usize,
    preparing: Option<JoinHandle<std::io::Result<Engine>>>,
    engine: Option<Engine>,
    job: Option<JoinHandle<String>>,
    state: Signal,
    stats: Shared,
    status: String,
    closing: bool,
}
impl Recorder {
    pub fn new(ctx: Context) -> Self {
        ctx.set_theme(Theme::Dark);
        let mut v = Visuals::dark();
        v.panel_fill = Color32::BLACK;
        v.window_fill = Color32::from_gray(21);
        v.selection.bg_fill = Color32::from_rgb(44, 91, 184);
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.animation_time = 0.;
            s.spacing.item_spacing = vec2(8., 10.);
            s.spacing.button_padding = vec2(10., 7.);
            s.spacing.interact_size.y = 30.;
        });
        Self {
            logo: ctx.load_texture(
                "E",
                ColorImage::from_rgba_unmultiplied([64, 64], &crate::icon::mark(64)),
                TextureOptions::LINEAR,
            ),
            audio: std::array::from_fn(Sources::enumerate),
            preview: None,
            texture: None,
            monitor: None,
            attempt: 0,
            enabled: true,
            screens: desktop::monitors().unwrap_or_default(),
            selected: 0,
            size: 1,
            preparing: Some(thread::spawn(Engine::prepare)),
            engine: None,
            job: None,
            state: Signal::default(),
            stats: Shared::default(),
            status: String::new(),
            closing: false,
        }
    }
    fn draw_preview(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let current = self.screens.get(self.selected).filter(|_| {
            self.enabled
                && self.engine.is_some()
                && !self.closing
                && !ctx.input(|i| i.viewport().minimized.unwrap_or(false))
        });
        let id = current.map(|p| p.0);
        if self.monitor != id {
            self.preview = None;
            self.texture = None;
            self.monitor = id;
            self.attempt = 0;
        }
        if let Some((_, _, screen)) = current {
            if self.preview.as_ref().is_some_and(Preview::done) {
                self.preview = None;
                self.texture = None;
            }
            while self.preview.is_none() && self.attempt < 2 {
                let [w, h] = screen.size;
                let gpu = self.attempt == 0 && (w * 9).abs_diff(h * 16) <= 9;
                self.attempt = if gpu { 1 } else { 2 };
                self.preview = Preview::start(*screen, gpu, ctx.clone()).ok();
            }
            if let Some(view) = &self.preview {
                if let Some(image) = view.image() {
                    if let Some(tex) = self.texture.as_mut() {
                        tex.set(image, TextureOptions::LINEAR);
                    } else {
                        self.texture =
                            Some(ctx.load_texture("monitor", image, TextureOptions::LINEAR));
                    }
                }
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
        if self.enabled {
            let w = ui.available_width();
            let h = (ui.available_height() - 323.).clamp(54., 240.);
            let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            ui.painter().rect_filled(rect, 7., Color32::from_gray(13));
            if let Some(tex) = &self.texture {
                let factor = (h / 240.).min(w / 426.);
                ui.painter().image(
                    tex.id(),
                    Rect::from_center_size(rect.center(), tex.size_vec2() * factor),
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            } else {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    if self.attempt >= 2 && self.preview.is_none() {
                        "Предпросмотр недоступен"
                    } else {
                        "…"
                    },
                    FontId::proportional(14.),
                    Color32::GRAY,
                );
            }
        }
    }
    fn start(&mut self) {
        self.stats = Shared::default();
        self.status.clear();
        self.state.store(RUN, Ordering::Release);
        let (signal, stats, m, c) = (
            self.state.clone(),
            self.stats.clone(),
            self.screens[self.selected].0,
            Config::new(self.size),
        );
        let devices = std::array::from_fn(|i| self.audio[i].device());
        self.job = Some(thread::spawn(move || {
            record(c, m, devices, stats, signal).unwrap_or_else(|e| e.to_string())
        }));
    }
}
impl eframe::App for Recorder {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.preparing.as_ref().is_some_and(|j| j.is_finished()) {
            match self.preparing.take().unwrap().join() {
                Ok(Ok(engine)) => self.engine = Some(engine),
                Ok(Err(e)) => self.status = e.to_string(),
                Err(_) => self.status = "Ошибка запуска".into(),
            }
        }
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            self.status = self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| "Ошибка записи".into());
        }
        let busy = self.job.is_some();
        let waiting = self.preparing.is_some();
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let close = !minimized && crate::title::draw(ctx, &self.logo);
        if close && !busy && !waiting {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if (close || ctx.input(|i| i.viewport().close_requested())) && (busy || waiting) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing = true;
            self.state.store(STOP, Ordering::Release);
        }
        if self.closing && !busy && !waiting {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if minimized {
            self.preview = None;
            self.texture = None;
            self.monitor = None;
            self.attempt = 0;
            if self.closing {
                ctx.request_repaint_after(Duration::from_millis(150));
            }
            return;
        }
        let mode = self.state.load(Ordering::Acquire);
        let (seconds, bytes, message) = {
            let stats = self.stats.lock().unwrap();
            (stats.elapsed as u64, stats.bytes, stats.message.clone())
        };
        CentralPanel::default()
            .frame(Frame::new().fill(Color32::BLACK).inner_margin(18))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.toggle_value(&mut self.enabled, "Предпросмотр");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Записи").clicked() {
                            let folder = storage::folder();
                            let _ = std::fs::create_dir_all(&folder);
                            let _ = std::process::Command::new("explorer.exe")
                                .arg(folder)
                                .spawn();
                        }
                    });
                });
                self.draw_preview(ui);
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([98., 30.], Label::new("Монитор"));
                        ComboBox::from_id_salt("display")
                            .width(ui.available_width() - 50.)
                            .truncate()
                            .selected_text(self.screens.get(self.selected).map_or("—", |p| &p.1))
                            .show_ui(ui, |ui| {
                                for (i, (_, label, _)) in self.screens.iter().enumerate() {
                                    ui.selectable_value(&mut self.selected, i, label);
                                }
                            });
                        if ui.button("↻").clicked() {
                            self.screens = desktop::monitors().unwrap_or_default();
                            self.selected = 0;
                            self.monitor = None;
                            for (i, source) in self.audio.iter_mut().enumerate() {
                                let mut fresh = Sources::enumerate(i);
                                fresh.selected = fresh
                                    .list
                                    .iter()
                                    .position(|p| p.0 == source.list[source.selected].0)
                                    .unwrap_or(0);
                                *source = fresh;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add_sized([98., 30.], Label::new("Размер"));
                        ComboBox::from_id_salt("resolution")
                            .width(ui.available_width() - 2.)
                            .selected_text(format!("{}p", SIZES[self.size][1]))
                            .show_ui(ui, |ui| {
                                for (i, [w, h]) in SIZES.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut self.size,
                                        i,
                                        format!("{h}p    ·    {w} × {h}"),
                                    );
                                }
                            });
                    });
                    for (i, source) in self.audio.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add_sized([98., 30.], Label::new(["Звук системы", "Микрофон"][i]));
                            ComboBox::from_id_salt(("audio", i))
                                .width(ui.available_width() - 2.)
                                .truncate()
                                .selected_text(&source.list[source.selected].0)
                                .show_ui(ui, |ui| {
                                    for (index, (label, _)) in source.list.iter().enumerate() {
                                        ui.selectable_value(&mut source.selected, index, label);
                                    }
                                });
                        });
                    }
                });
                ui.horizontal(|ui| {
                    let color = if busy && mode == RUN {
                        Color32::from_rgb(252, 72, 93)
                    } else {
                        Color32::GRAY
                    };
                    ui.colored_label(color, "●");
                    ui.label(
                        RichText::new(format!(
                            "{:02}:{:02}:{:02}",
                            seconds / 3600,
                            seconds / 60 % 60,
                            seconds % 60
                        ))
                        .monospace()
                        .size(27.),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.weak(format!("{:.1} МБ", bytes as f64 / 1e6));
                    });
                });
                ui.horizontal(|ui| {
                    let size = vec2((ui.available_width() - 17.) / 3., 42.);
                    if ui
                        .add_enabled(
                            !busy && self.engine.is_some() && !self.screens.is_empty(),
                            Button::new(RichText::new("Запись").color(Color32::WHITE))
                                .fill(Color32::from_rgb(201, 42, 66))
                                .min_size(size),
                        )
                        .clicked()
                    {
                        self.start()
                    }
                    if ui
                        .add_enabled(
                            busy && mode != STOP,
                            Button::new(if mode == PAUSE {
                                "Продолжить"
                            } else {
                                "Пауза"
                            })
                            .min_size(size),
                        )
                        .clicked()
                    {
                        self.state.fetch_xor(1, Ordering::AcqRel);
                    }
                    if ui
                        .add_enabled(busy && mode != STOP, Button::new("Стоп").min_size(size))
                        .clicked()
                    {
                        self.state.store(STOP, Ordering::Release);
                    }
                });
                let status = if waiting {
                    "Подготовка…"
                } else if busy && mode == STOP {
                    "Сохранение…"
                } else if busy {
                    &message
                } else {
                    &self.status
                };
                ui.add(Label::new(RichText::new(status).weak()).truncate())
                    .on_hover_text(status);
            });
        if busy || waiting {
            ctx.request_repaint_after(Duration::from_millis(if waiting || mode == STOP {
                100
            } else {
                1000
            }));
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.preview = None;
    }
}
