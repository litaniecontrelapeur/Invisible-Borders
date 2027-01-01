use crate::activity;
use eframe::egui::{self, Color32 as Color};
use std::fs;

#[derive(Clone, Copy)]
pub struct Palette {
    pub base: Color,
    pub card: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub active: Color,
    pub danger: Color,
    pub blue: Color,
}
pub fn palette(ui: &egui::Ui) -> Palette {
    if ui.visuals().dark_mode { DARK } else { LIGHT }
}
const fn rgb(hex: u32) -> Color {
    Color::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
pub const DARK: Palette = Palette {
    base: rgb(0x10151e),
    card: rgb(0x1a2230),
    text: rgb(0xf1f6fb),
    muted: rgb(0xa4b5cb),
    accent: rgb(0x4fdebe),
    active: rgb(0x15483f),
    danger: rgb(0xff9692),
    blue: rgb(0x87bfff),
};
pub const LIGHT: Palette = Palette {
    base: rgb(0xeff3f8),
    card: Color::WHITE,
    text: rgb(0x15283d),
    muted: rgb(0x526781),
    accent: rgb(0x006957),
    active: rgb(0xc6efe4),
    danger: rgb(0xab2937),
    blue: rgb(0x165aa3),
};
pub fn configure(ctx: &egui::Context) {
    for (theme, p) in [(egui::Theme::Light, LIGHT), (egui::Theme::Dark, DARK)] {
        ctx.style_mut_of(theme, |s| {
            s.visuals.override_text_color = Some(p.text);
            s.visuals.panel_fill = p.base;
            s.visuals.window_fill = p.card;
            s.visuals.selection.bg_fill = p.active;
            s.visuals.selection.stroke.color = p.accent;
            let dark = theme == egui::Theme::Dark;
            s.visuals.widgets.inactive.weak_bg_fill =
                if dark { rgb(0x253143) } else { rgb(0xdce6f1) };
            for w in [
                &mut s.visuals.widgets.inactive,
                &mut s.visuals.widgets.hovered,
                &mut s.visuals.widgets.active,
            ] {
                w.corner_radius = egui::CornerRadius::same(6);
                w.expansion = 0.;
            }
            s.visuals.widgets.noninteractive.bg_stroke.color = p.muted.gamma_multiply(0.2);
            s.visuals.widgets.hovered.weak_bg_fill =
                if dark { rgb(0x39516a) } else { rgb(0xcbddeb) };
            s.visuals.extreme_bg_color = if dark { rgb(0x08111c) } else { rgb(0xfafcff) };
            s.spacing.item_spacing = egui::vec2(10., 10.);
            s.spacing.button_padding = egui::vec2(12., 8.);
        });
    }
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    #[default]
    System,
    Light,
    Dark,
}
impl Mode {
    fn parse(value: &str) -> Self {
        match value.trim() {
            "Light" => Self::Light,
            "Dark" => Self::Dark,
            _ => Self::System,
        }
    }
    pub fn load() -> Self {
        Self::parse(&fs::read_to_string(activity::logs().join("theme.txt")).unwrap_or_default())
    }
    pub fn apply(self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(match self {
            Self::System => egui::SystemTheme::SystemDefault,
            Self::Light => egui::SystemTheme::Light,
            Self::Dark => egui::SystemTheme::Dark,
        }));
        ctx.set_theme(match self {
            Self::System => egui::ThemePreference::System,
            Self::Light => egui::ThemePreference::Light,
            Self::Dark => egui::ThemePreference::Dark,
        });
    }
    pub fn selector(&mut self, ui: &mut egui::Ui) -> std::io::Result<()> {
        let old = *self;
        egui::ComboBox::from_id_salt("appearance")
            .width(80.)
            .selected_text(format!("{self:?}"))
            .show_ui(ui, |ui| {
                for mode in [Self::System, Self::Light, Self::Dark] {
                    ui.selectable_value(self, mode, format!("{mode:?}"));
                }
            })
            .response
            .on_hover_text("System follows Windows appearance");
        ui.label(egui::RichText::new("Theme").color(palette(ui).muted));
        if old != *self {
            self.apply(ui.ctx());
            ui.ctx().request_repaint();
            fs::write(activity::logs().join("theme.txt"), format!("{self:?}"))?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences() {
        assert_eq!(Mode::parse(""), Mode::System);
        assert_eq!(Mode::parse("invalid"), Mode::System);
        for mode in [Mode::System, Mode::Light, Mode::Dark] {
            assert_eq!(Mode::parse(&format!("{mode:?}")), mode);
        }
    }
    #[test]
    fn system_tracks_windows() {
        let ctx = egui::Context::default();
        configure(&ctx);
        for system in [egui::Theme::Light, egui::Theme::Dark] {
            for choice in [Mode::System, Mode::Light, Mode::Dark] {
                choice.apply(&ctx);
                let _ = ctx.run(
                    egui::RawInput {
                        system_theme: Some(system),
                        ..Default::default()
                    },
                    |ctx| {
                        assert_eq!(
                            ctx.theme(),
                            match choice {
                                Mode::System => system,
                                Mode::Light => egui::Theme::Light,
                                Mode::Dark => egui::Theme::Dark,
                            }
                        );
                    },
                );
            }
        }
    }
}
