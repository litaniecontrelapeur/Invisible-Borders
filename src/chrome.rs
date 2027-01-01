//! Borderless window controls. Windows handles the move and resize loops.
use crate::theme::palette;
use eframe::egui::{
    self, vec2, Align2, Color32, CursorIcon, FontId, Rect, ResizeDirection, Sense, Stroke,
    StrokeKind, ViewportCommand,
};

const EDGE: f32 = 5.;
const BUTTON: f32 = 46.;
const CONTROL_HEIGHT: f32 = 38.;

pub fn github(ui: &mut egui::Ui, icon: &mut Option<egui::TextureHandle>) {
    let p = palette(ui);
    let scale = ui.ctx().pixels_per_point();
    let side = (20. * scale).round().clamp(1., 1024.) as usize;
    if icon.as_ref().is_some_and(|t| t.size() != [side, side]) {
        *icon = None;
    }
    let texture = icon.get_or_insert_with(|| {
        ui.ctx()
            .load_texture("GitHub", crate::icons::github(side), Default::default())
    });
    let (r, response) = ui.allocate_exact_size(vec2(28., 30.), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, "GitHub"));
    ui.painter().image(
        texture.id(),
        {
            let size = egui::Vec2::splat(side as f32 / scale);
            let start = r.center() - size * 0.5;
            Rect::from_min_size(
                egui::pos2(
                    (start.x * scale).round() / scale,
                    (start.y * scale).round() / scale,
                ),
                size,
            )
        },
        Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        if response.hovered() { p.accent } else { p.text },
    );
    if response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("View Invisible Borders on GitHub")
        .clicked()
    {
        ui.ctx().open_url(egui::OpenUrl::new_tab(
            "https://github.com/litaniecontrelapeur/Invisible-Borders",
        ));
    }
}

fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

pub fn header(ui: &mut egui::Ui) {
    let p = palette(ui);
    let full = maximized(ui.ctx());
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
    let mark = Rect::from_min_size(row.min + vec2(18., 9.), vec2(28., 28.));
    let paint = ui.painter();

    let light = !ui.visuals().dark_mode;
    let id = egui::Id::new(("original-icon", light));
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let icon = crate::icons::app(light);
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            let texture = ui
                .ctx()
                .load_texture("Invisible Borders", image, Default::default());
            ui.ctx()
                .data_mut(|data| data.insert_temp(id, texture.clone()));
            texture
        });
    paint.image(
        texture.id(),
        mark,
        Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        Color32::WHITE,
    );
    paint.text(
        mark.right_center() + vec2(10., 0.),
        Align2::LEFT_CENTER,
        "Invisible Borders",
        FontId::proportional(21.),
        p.text,
    );
    let start = row.right() - 3. * BUTTON;

    let drag_rect = Rect::from_min_max(egui::pos2(EDGE, EDGE), egui::pos2(start, row.bottom()));
    let drag = ui.interact(
        drag_rect,
        ui.id().with("move-window"),
        Sense::click_and_drag(),
    );
    if drag.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!full));
    } else if drag.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    for (n, title) in [
        "Minimize",
        if full { "Restore" } else { "Maximize" },
        "Close to tray",
    ]
    .iter()
    .enumerate()
    {
        let rect = Rect::from_min_size(
            egui::pos2(start + n as f32 * BUTTON, row.top()),
            vec2(BUTTON, CONTROL_HEIGHT),
        );
        let response = ui.interact(rect, ui.id().with(("window-button", n)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, *title));
        let highlighted = response.hovered() || response.has_focus();
        let close = highlighted && n == 2;
        if highlighted {
            paint.rect_filled(
                rect,
                0,
                if close {
                    Color32::from_rgb(197, 43, 58)
                } else {
                    p.active
                },
            );
        }
        let c = rect.center();
        let stroke = Stroke::new(1.4_f32, if close { Color32::WHITE } else { p.text });
        match n {
            0 => {
                paint.line_segment([c - vec2(6., 0.), c + vec2(6., 0.)], stroke);
            }
            1 if full => {
                let back = Rect::from_center_size(c + vec2(1.5, -1.5), vec2(10., 10.));
                paint.rect_stroke(back, 1, stroke, StrokeKind::Inside);
                paint.rect(
                    back.translate(vec2(-3., 3.)),
                    1,
                    if highlighted { p.active } else { p.base },
                    stroke,
                    StrokeKind::Inside,
                );
            }
            1 => {
                paint.rect_stroke(
                    Rect::from_center_size(c, vec2(12., 12.)),
                    1,
                    stroke,
                    StrokeKind::Inside,
                );
            }
            _ => {
                for d in [vec2(5., 5.), vec2(5., -5.)] {
                    paint.line_segment([c - d, c + d], stroke);
                }
            }
        }
        if response.clicked() {
            ui.ctx().send_viewport_cmd(match n {
                0 => ViewportCommand::Minimized(true),
                1 => ViewportCommand::Maximized(!full),
                _ => ViewportCommand::Close,
            });
        }
    }
}

fn edge(bounds: Rect, pos: egui::Pos2) -> Option<(ResizeDirection, CursorIcon)> {
    use ResizeDirection::*;
    if !bounds.contains(pos)
        || (pos.x >= bounds.right() - 3. * BUTTON && pos.y < bounds.top() + CONTROL_HEIGHT)
    {
        return None;
    }
    let left = pos.x - bounds.left() <= EDGE;
    let top = pos.y - bounds.top() <= EDGE;
    let right = bounds.right() - pos.x <= EDGE;
    let bottom = bounds.bottom() - pos.y <= EDGE;
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => (NorthWest, CursorIcon::ResizeNwSe),
        (_, true, true, _) => (NorthEast, CursorIcon::ResizeNeSw),
        (true, _, _, true) => (SouthWest, CursorIcon::ResizeNeSw),
        (_, true, _, true) => (SouthEast, CursorIcon::ResizeNwSe),
        (true, _, _, _) => (West, CursorIcon::ResizeHorizontal),
        (_, true, _, _) => (East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (North, CursorIcon::ResizeVertical),
        (_, _, _, true) => (South, CursorIcon::ResizeVertical),
        _ => return None,
    })
}
pub fn resize(ctx: &egui::Context) {
    if maximized(ctx) {
        return;
    }
    let Some((direction, cursor)) = ctx.input(|i| edge(i.screen_rect(), i.pointer.hover_pos()?))
    else {
        return;
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge_hit_testing() {
        let bounds = Rect::from_min_size(egui::Pos2::ZERO, vec2(780., 575.));
        for pos in [
            bounds.left_top(),
            bounds.left_bottom(),
            bounds.right_bottom(),
            bounds.left_center(),
            bounds.right_center(),
            bounds.center_top(),
            bounds.center_bottom(),
        ] {
            assert!(edge(bounds, pos).is_some());
        }
        assert!(edge(bounds, bounds.right_top()).is_none());
        assert!(edge(bounds, bounds.center()).is_none());
        assert!(edge(bounds, egui::pos2(742., 35.)).is_none());
    }
}

#[cfg(test)]
mod button_tests {
    use super::*;
    #[test]
    fn header_buttons() {
        let ctx = egui::Context::default();
        let frame = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(780., 575.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new())
                        .show(ctx, header);
                },
            )
        };
        frame(vec![]);
        for (x, expected) in [
            (665., ViewportCommand::Minimized(true)),
            (711., ViewportCommand::Maximized(true)),
            (779., ViewportCommand::Close),
        ] {
            let pos = egui::pos2(x, 1.);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            frame(vec![egui::Event::PointerMoved(pos), button(true)]);
            let out = frame(vec![button(false)]);
            assert!(out.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&expected));
        }
    }
}
