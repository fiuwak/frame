use eframe::egui::*;

pub fn draw(ctx: &Context, logo: &TextureHandle) -> bool {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let mut close = false;
    TopBottomPanel::top("caption")
        .exact_height(38.)
        .show_separator_line(false)
        .frame(Frame::new().fill(Color32::BLACK))
        .show(ctx, |ui| {
            let bounds = ui.max_rect();
            let left = bounds.left_center();
            let mut drag = bounds;
            drag.max.x -= 138.;
            drag.min.y += 4.;
            drag.min.x += 4.;
            let area = ui.interact(drag, ui.id().with("drag"), Sense::click_and_drag());
            if area.double_clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized))
            } else if area.drag_started_by(PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag)
            }
            ui.painter().image(
                logo.id(),
                Rect::from_center_size(left + vec2(23., 0.), Vec2::splat(22.)),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
            ui.painter().text(
                left + vec2(42., 0.),
                Align2::LEFT_CENTER,
                "Frame Recorder",
                FontId::proportional(14.),
                Color32::from_gray(224),
            );
            let stroke = Stroke::new(1.2_f32, Color32::from_gray(228));
            for i in 0..3 {
                let c = bounds.right_center() - vec2(23. + 46. * i as f32, 0.);
                let rect = Rect::from_center_size(c, vec2(46., 38.));
                let response = ui.interact(rect, ui.id().with(i), Sense::click());
                let p = ui.painter();
                if response.hovered() {
                    p.rect_filled(
                        rect,
                        0.,
                        if i == 0 {
                            Color32::from_rgb(194, 36, 51)
                        } else {
                            Color32::from_gray(38)
                        },
                    );
                }
                match i {
                    0 => {
                        for y in [-5., 5.] {
                            p.line_segment([c - vec2(5., y), c + vec2(5., y)], stroke);
                        }
                        close = response.clicked();
                    }
                    1 => {
                        let r = Rect::from_center_size(c, Vec2::splat(10.));
                        if maximized {
                            p.rect_stroke(
                                r.translate(vec2(1.5, -1.5)),
                                0.,
                                stroke,
                                StrokeKind::Inside,
                            );
                            p.rect(
                                r.translate(vec2(-1.5, 1.5)),
                                0.,
                                if response.hovered() {
                                    Color32::from_gray(38)
                                } else {
                                    Color32::BLACK
                                },
                                stroke,
                                StrokeKind::Inside,
                            );
                        } else {
                            p.rect_stroke(r, 0., stroke, StrokeKind::Inside);
                        }
                        if response.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized))
                        }
                    }
                    _ => {
                        p.line_segment([c - vec2(5., 0.), c + vec2(5., 0.)], stroke);
                        if response.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true))
                        }
                    }
                }
            }
        });
    if !maximized && let Some(p) = ctx.pointer_hover_pos() {
        use viewport::ResizeDirection::*;
        let r = ctx.screen_rect();
        let x = if p.x < r.left() + 5. {
            -1
        } else if p.x > r.right() - 5. {
            1
        } else {
            0
        };
        let y = if p.y < r.top() + 4. {
            -1
        } else if p.y > r.bottom() - 5. {
            1
        } else {
            0
        };
        let zone = match (x, y) {
            (-1, -1) => Some((NorthWest, CursorIcon::ResizeNwSe)),
            (1, 1) => Some((SouthEast, CursorIcon::ResizeNwSe)),
            (-1, 1) => Some((SouthWest, CursorIcon::ResizeNeSw)),
            (1, -1) => Some((NorthEast, CursorIcon::ResizeNeSw)),
            (-1, 0) => Some((West, CursorIcon::ResizeHorizontal)),
            (1, 0) => Some((East, CursorIcon::ResizeHorizontal)),
            (0, -1) => Some((North, CursorIcon::ResizeVertical)),
            (0, 1) => Some((South, CursorIcon::ResizeVertical)),
            _ => None,
        };
        if let Some((dir, cursor)) = zone {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }
    close
}
