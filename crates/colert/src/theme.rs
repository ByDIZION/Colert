//! Цвета и шрифты.

use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, TextStyle, SystemTheme, Theme, ThemePreference};
use colert_core::store::Look;

#[derive(Clone, Copy)]
pub struct Palette {
    pub ground: Color32,
    pub side: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub good: Color32,
    pub bad: Color32,
}

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

const DARK: Palette = Palette {
    ground: rgb(0x15181C),
    side: rgb(0x101215),
    card: rgb(0x1D2126),
    raised: rgb(0x2A3037),
    line: rgb(0x2C3239),
    text: rgb(0xEDEEEA),
    muted: rgb(0x9DA5AC),
    accent: rgb(0xF4A63C),
    on_accent: rgb(0x1D1405),
    good: rgb(0x6CC79A),
    bad: rgb(0xF08377),
};

const LIGHT: Palette = Palette {
    ground: rgb(0xF5F6F6),
    side: rgb(0xE9ECED),
    card: rgb(0xFFFFFF),
    raised: rgb(0xE6EAEC),
    line: rgb(0xD9DEE1),
    text: rgb(0x1B2024),
    muted: rgb(0x5A646C),
    accent: rgb(0xF4A63C),
    on_accent: rgb(0x1D1405),
    good: rgb(0x1E7A4C),
    bad: rgb(0xB83A2C),
};

pub fn palette(ctx: &egui::Context) -> Palette {
    match ctx.theme() {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

pub fn set_look(ctx: &egui::Context, look: Look) {
    let (theme, title) = match look {
        Look::Auto => (ThemePreference::System, SystemTheme::SystemDefault),
        Look::Light => (ThemePreference::Light, SystemTheme::Light),
        Look::Dark => (ThemePreference::Dark, SystemTheme::Dark),
    };
    ctx.set_theme(theme);
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(title));
}

/// Полужирный шрифт для заголовков.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut bold = fonts.families[&FontFamily::Proportional].clone();
    // На Windows берём системный Segoe UI, чтобы окно выглядело родным.
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    if let Ok(data) = std::fs::read(format!(r"{windows}\Fonts\segoeui.ttf")) {
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(data).into());
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "segoe".into());
        bold.insert(0, "segoe".into());
    }
    if let Ok(data) = std::fs::read(format!(r"{windows}\Fonts\seguisb.ttf")) {
        fonts.font_data.insert("segoe-semibold".into(), egui::FontData::from_owned(data).into());
        bold.insert(0, "segoe-semibold".into());
    }
    fonts.families.insert(FontFamily::Name("strong".into()), bold);
    ctx.set_fonts(fonts);

    for (theme, p) in [(Theme::Dark, DARK), (Theme::Light, LIGHT)] {
        ctx.style_mut_of(theme, |s| {
            s.text_styles = [
                (TextStyle::Small, FontId::proportional(12.5)),
                (TextStyle::Body, FontId::proportional(14.5)),
                (TextStyle::Button, FontId::proportional(14.5)),
                (TextStyle::Heading, strong(24.0)),
                (TextStyle::Monospace, FontId::monospace(13.0)),
            ]
            .into();
            s.spacing.button_padding = egui::vec2(14.0, 7.0);
            s.spacing.item_spacing = egui::vec2(8.0, 8.0);
            s.spacing.interact_size.y = 32.0;
            s.interaction.selectable_labels = false;
            let v = &mut s.visuals;
            v.panel_fill = p.ground;
            v.window_fill = p.card;
            v.window_stroke = Stroke::new(1.0_f32, p.line);
            v.window_corner_radius = 12.into();
            v.extreme_bg_color = p.card;
            v.override_text_color = Some(p.text);
            v.hyperlink_color = p.text;
            v.selection.bg_fill = p.accent.gamma_multiply(0.35);
            v.selection.stroke = Stroke::new(1.5_f32, p.accent);
            let radius = 7.into();
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = radius;
                w.weak_bg_fill = p.raised;
                w.bg_fill = p.raised;
                w.bg_stroke = Stroke::NONE;
                w.fg_stroke = Stroke::new(1.0_f32, p.text);
                w.expansion = 0.0;
            }
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.muted);
            v.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
        });
    }
}
