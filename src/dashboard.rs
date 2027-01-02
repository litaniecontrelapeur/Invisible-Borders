use crate::{chrome, icons, theme, tray, win};
use eframe::egui::{self, Frame, RichText as Text};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};
use theme::{palette, Mode, DARK, LIGHT};

const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR")
);
const DEFAULT_HEIGHT: f32 = 302.;
const MIN_WIDTH: f32 = 670.;
pub fn open() -> eframe::Result {
    let taskbar = tray::taskbar_enabled();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icons::app(false))
            .with_decorations(false)
            .with_resizable(true)
            .with_maximize_button(false)
            .with_taskbar(taskbar)
            .with_inner_size([740., DEFAULT_HEIGHT])
            .with_min_inner_size([MIN_WIDTH, DEFAULT_HEIGHT]),
        ..Default::default()
    };
    eframe::run_native(
        &format!("Invisible Borders {VERSION}"),
        options,
        Box::new(|cc| {
            crate::placement::install(cc)?;
            theme::configure(&cc.egui_ctx);
            let mode = Mode::load();
            mode.apply(&cc.egui_ctx);
            let app = Dashboard {
                taskbar,
                mode,
                controller: Some(Controller::start(cc.egui_ctx.clone())?),

                ..Default::default()
            };
            Ok(Box::new(app))
        }),
    )
}

type Status = Option<(bool, bool, bool, usize)>;
struct Controller {
    commands: SyncSender<usize>,
    replies: Receiver<(usize, Status)>,
}

impl Controller {
    fn start(ctx: egui::Context) -> std::io::Result<Self> {
        Self::connect(ctx, win::control)
    }

    fn connect(
        ctx: egui::Context,
        mut control: impl FnMut(usize) -> Status + Send + 'static,
    ) -> std::io::Result<Self> {
        let (commands, requests) = mpsc::sync_channel(1);
        // Backpressure prevents a minimized window accumulating stale snapshots.
        let (responses, replies) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("panel-status".into())
            .spawn(move || {
                let mut previous = None;
                let mut last_success = Instant::now();
                let mut command = 0;
                loop {
                    // A slow DWM operation must never block painting or window controls.
                    let status = control(command);
                    if status.is_some() {
                        last_success = Instant::now();
                    } else if last_success.elapsed() >= Duration::from_secs(5) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        break;
                    }
                    if should_notify(previous, status, command) {
                        if responses.send((command, status)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                        previous = Some(status);
                    }
                    command = match requests.recv_timeout(Duration::from_millis(1000)) {
                        Ok(action) => action,
                        Err(RecvTimeoutError::Timeout) => 0,
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                }
            })?;
        Ok(Self { commands, replies })
    }
}

fn should_notify(previous: Option<Status>, current: Status, command: usize) -> bool {
    command != 0 || previous != Some(current)
}

#[derive(Default)]
struct Dashboard {
    github: Option<egui::TextureHandle>,
    mode: Mode,
    taskbar: bool,
    toast: Option<(String, bool, Instant)>,
    armed: Option<Instant>,
    enabled: bool,
    startup: bool,
    popups: bool,
    count: usize,
    controller: Option<Controller>,
    busy: bool,
    ready: bool,
}
fn panel(ui: &egui::Ui) -> Frame {
    let p = palette(ui);
    Frame::new()
        .fill(p.card)
        .stroke((1., p.muted.gamma_multiply(0.18)))
        .corner_radius(10)
        .inner_margin(13)
}

fn switch(ui: &mut egui::Ui, label: &str, on: bool) -> bool {
    let p = palette(ui);
    let (bounds, response) = ui.allocate_exact_size(egui::vec2(44., 32.), egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label));
    let track = egui::Rect::from_center_size(bounds.center(), egui::vec2(42., 22.));
    let paint = ui.painter();
    paint.rect_filled(track, 11, if on { p.accent } else { p.base });
    if !on || response.hovered() || response.has_focus() {
        paint.rect_stroke(
            track,
            11,
            (
                1.,
                if response.hovered() || response.has_focus() {
                    p.text
                } else {
                    p.muted
                },
            ),
            egui::StrokeKind::Inside,
        );
    }
    paint.circle_filled(
        track.center() + egui::vec2(if on { 10. } else { -10. }, 0.),
        7.,
        if on { p.base } else { p.muted },
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if on { "Enabled" } else { "Disabled" })
        .clicked()
}
impl Dashboard {
    fn notice(&mut self, message: impl Into<String>, ok: bool) {
        self.toast = Some((message.into(), ok, Instant::now()));
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Some(reply) = self
            .controller
            .as_ref()
            .and_then(|c| c.replies.try_recv().ok())
        {
            let (command, status) = reply;
            if command != 0 {
                self.busy = false;
            }
            let Some((enabled, startup, popups, count)) = status else {
                self.ready = false;
                self.notice("Controller unavailable", false);
                continue;
            };
            self.ready = true;
            self.enabled = enabled;
            self.startup = startup;
            self.popups = popups;
            self.count = count;
            match command {
                0 => {}
                3 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                _ => self.notice(
                    match command {
                        1 if enabled => "Invisible borders enabled",
                        1 => "Borders paused",
                        2 => "Borders reapplied",
                        6 if popups => "Dialogs and popups included",
                        6 => "Dialogs and popups excluded",
                        4 if startup => "Startup enabled",
                        _ => "Startup disabled",
                    },
                    true,
                ),
            }
        }
    }

    fn group(&self, ui: &mut egui::Ui, i: usize) -> Option<usize> {
        let p = palette(ui);
        let borders = i == 0;
        let tint = if borders { p.accent } else { p.blue };
        panel(ui)
            .show(ui, |ui| {
                let rect = ui.available_rect_before_wrap();
                ui.allocate_rect(rect, egui::Sense::hover());
                let mut head = rect;
                head.set_height(24.);
                let paint = ui.painter();
                let center = head.left_center() + egui::vec2(10., 0.);
                if borders {
                    paint.rect_stroke(
                        egui::Rect::from_center_size(center, egui::vec2(19., 16.)),
                        3,
                        (1.6, tint),
                        egui::StrokeKind::Inside,
                    );
                    paint.hline(center.x - 8. ..=center.x + 8., center.y - 3., (1.4, tint));
                } else {
                    for x in [-5., 5.] {
                        for y in [-5., 5.] {
                            paint.rect_filled(
                                egui::Rect::from_center_size(
                                    center + egui::vec2(x, y),
                                    egui::Vec2::splat(8.),
                                ),
                                1,
                                tint,
                            );
                        }
                    }
                }
                paint.text(
                    head.left_center() + egui::vec2(30., 0.),
                    egui::Align2::LEFT_CENTER,
                    if borders { "Borders" } else { "Windows" },
                    egui::FontId::proportional(18.),
                    p.text,
                );
                if borders {
                    let color = if self.enabled { p.accent } else { p.muted };
                    let badge = egui::Rect::from_center_size(
                        head.right_center() - egui::vec2(38., 0.),
                        egui::vec2(76., 22.),
                    );
                    paint.rect_filled(badge, 11, color.gamma_multiply(0.12));
                    paint.circle_filled(badge.left_center() + egui::vec2(12., 0.), 3., color);
                    paint.text(
                        badge.center() + egui::vec2(6., 0.),
                        egui::Align2::CENTER_CENTER,
                        if self.enabled { "Active" } else { "Paused" },
                        egui::FontId::proportional(13.),
                        color,
                    );
                }
                let divider = head.bottom() + 9.;
                paint.hline(rect.x_range(), divider, (1., p.muted.gamma_multiply(0.20)));
                let top = divider + 5.;
                let height = (rect.bottom() - top) / 3.;
                let confirm = self
                    .armed
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(6));
                let mut action = None;
                for n in 0..3 {
                    let row = egui::Rect::from_min_size(
                        egui::pos2(rect.left(), top + n as f32 * height),
                        egui::vec2(rect.width(), height),
                    );
                    let mut line = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(row)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    let label = if borders {
                        [
                            "Invisible borders",
                            "Tracked windows",
                            "Exit and restore borders",
                        ][n]
                    } else {
                        ["Start at sign-in", "Taskbar icon", "Dialogs and popups"][n]
                    };
                    line.label(Text::new(label).size(14.));
                    if borders && n == 1 {
                        line.label(Text::new(self.count.to_string()).color(p.accent).strong());
                    }
                    line.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if borders {
                            let title = [
                                if self.enabled { "Pause" } else { "Enable" },
                                "Reapply",
                                if confirm { "Confirm" } else { "Exit" },
                            ][n];
                            let (fg, bg) = match n {
                                0 => (p.accent, p.active),
                                1 => (p.text, ui.visuals().widgets.inactive.weak_bg_fill),
                                _ => (p.danger, p.danger.gamma_multiply(0.10)),
                            };
                            let button = egui::Button::new(Text::new(title).strong().color(fg))
                                .fill(bg)
                                .min_size([94., 32.].into())
                                .corner_radius(7);
                            let response = ui.add_enabled(n != 1 || self.enabled, button);
                            if response.hovered() || response.has_focus() {
                                ui.painter().rect_stroke(
                                    response.rect,
                                    7,
                                    (1., fg),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if response.clicked() {
                                action = Some(n + 1);
                            }
                        } else {
                            let on = [self.startup, self.taskbar, self.popups][n];
                            if switch(ui, label, on) {
                                action = Some(n + 4);
                            }
                        }
                    });
                }
                action
            })
            .inner
    }
    fn cards(&self, ui: &mut egui::Ui) -> Option<usize> {
        ui.columns(2, |cols| {
            let left = self.group(&mut cols[0], 0);
            let right = self.group(&mut cols[1], 1);
            left.or(right)
        })
    }
}
impl eframe::App for Dashboard {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.receive(ctx);
        if let Some(t) = self.armed {
            let remaining = Duration::from_secs(6).saturating_sub(t.elapsed());
            if remaining.is_zero() {
                self.armed = None;
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
        let p = if ctx.theme() == egui::Theme::Dark {
            DARK
        } else {
            LIGHT
        };
        if let Some((_, ok, t)) = &self.toast {
            let remaining =
                Duration::from_secs(if *ok { 3 } else { 5 }).saturating_sub(t.elapsed());
            if remaining.is_zero() {
                self.toast = None;
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
        egui::TopBottomPanel::bottom("footer")
            .frame(
                Frame::new()
                    .fill(p.card)
                    .inner_margin(egui::Margin::symmetric(16, 6)),
            )
            .show(ctx, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), 32.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        if let Some((text, ok, _)) = &self.toast {
                            ui.allocate_ui(egui::vec2(ui.available_width() - 280., 30.), |ui| {
                                ui.add(
                                    egui::Label::new(Text::new(text).color(if *ok {
                                        p.accent
                                    } else {
                                        p.danger
                                    }))
                                    .truncate(),
                                )
                                .on_hover_text(text);
                            });
                        } else {
                            ui.label(
                                Text::new("Made by litaniecontrelapeur")
                                    .size(14.)
                                    .color(p.text),
                            );
                            chrome::github(ui, &mut self.github);
                            ui.separator();
                            ui.label(Text::new(format!("v{VERSION}")).size(13.).color(p.muted));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().interact_size.y = 30.;
                            if let Err(error) = self.mode.selector(ui) {
                                self.notice(error.to_string(), false);
                            }
                            ui.separator();
                            ui.label(
                                Text::new(if self.taskbar {
                                    "Tray + taskbar"
                                } else {
                                    "Tray only"
                                })
                                .color(p.accent),
                            );
                        });
                    },
                );
            });
        egui::TopBottomPanel::top("title")
            .frame(Frame::new().fill(p.base))
            .show(ctx, chrome::header);
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.base)
                    .inner_margin(egui::Margin::symmetric(16, 12)),
            )
            .show(ctx, |ui| {
                if let Some(index) = ui
                    .add_enabled_ui(self.ready && !self.busy, |ui| self.cards(ui))
                    .inner
                {
                    let armed = self
                        .armed
                        .take()
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(6));
                    if index == 5 {
                        let new = !self.taskbar;
                        let result = tray::set_taskbar(frame, new);
                        self.taskbar = tray::taskbar_enabled();
                        match result {
                            Ok(()) => self.notice(
                                if new {
                                    "Taskbar icon enabled"
                                } else {
                                    "Tray only"
                                },
                                true,
                            ),
                            Err(e) => self.notice(e.to_string(), false),
                        }
                    } else if index == 3 && !armed {
                        self.armed = Some(Instant::now());
                        self.notice("Select Confirm within 6 seconds to exit.", true);
                    } else {
                        self.armed = None;
                        if let Some(controller) = &self.controller {
                            self.busy = controller.commands.try_send(index).is_ok();
                        }
                    }
                }
            });

        chrome::resize(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panel_commands_are_serialized_and_disconnect_cleanly() {
        let (done, exit) = mpsc::channel::<()>();
        let mut active = true;
        let controller = Controller::connect(egui::Context::default(), move |command| {
            let _keep_alive = &done;
            if command == 1 {
                active = !active;
            }
            Some((active, false, false, if active { 3 } else { 0 }))
        })
        .unwrap();
        let wait = Duration::from_secs(2);
        assert_eq!(
            controller.replies.recv_timeout(wait).unwrap(),
            (0, Some((true, false, false, 3)))
        );
        for command in [1, 1, 2].into_iter().cycle().take(90) {
            controller.commands.try_send(command).unwrap();
            let (reply, state) = controller.replies.recv_timeout(wait).unwrap();
            if command == 1 {
                active = !active;
            }
            assert_eq!(reply, command);
            assert_eq!(state.unwrap().0, active);
        }
        drop(controller);
        assert!(matches!(
            exit.recv_timeout(wait),
            Err(RecvTimeoutError::Disconnected)
        ));
    }
    #[test]
    fn idle_polling_only_repaints_on_change_or_command() {
        let active = Some((true, false, false, 3));
        assert!(should_notify(None, active, 0));
        assert!(!should_notify(Some(active), active, 0));
        assert!(should_notify(Some(active), active, 2));
        assert!(should_notify(Some(active), Some((false, false, false, 0)), 0));
        assert!(should_notify(Some(active), None, 0));
        assert!(!should_notify(Some(None), None, 0));
        assert!(should_notify(Some(None), active, 0));
    }
    #[test]
    fn status_cards_fit_minimum_width() {
        let ctx = egui::Context::default();
        theme::configure(&ctx);
        let app = Dashboard {
            count: 1024,
            enabled: true,
            ..Default::default()
        };

        for (width, height) in [
            (MIN_WIDTH, DEFAULT_HEIGHT),
            (740., DEFAULT_HEIGHT),
            (940., 520.),
        ] {
            for scale in [1., 1.25, 1.5, 2.] {
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, height),
                    )),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let _ = ctx.run(input, |ctx| {
                    egui::TopBottomPanel::top("header")
                        .frame(Frame::new())
                        .show(ctx, chrome::header);
                    egui::TopBottomPanel::bottom("bottom")
                        .exact_height(44.)
                        .show(ctx, |_| {});
                    egui::CentralPanel::default()
                        .frame(Frame::new().inner_margin(egui::Margin::symmetric(16, 12)))
                        .show(ctx, |ui| {
                            let space = ui.available_rect_before_wrap();
                            let cards = ui.scope(|ui| app.cards(ui));
                            assert_eq!(cards.inner, None);
                            assert!((cards.response.rect.bottom() - space.bottom()).abs() < 1.);
                            assert!((cards.response.rect.width() - space.width()).abs() < 1.);
                            assert!(space.height() >= 170.);
                        });
                });
            }
        }
    }
}
