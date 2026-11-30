//! Visual identity: palettes, egui style and spacing.
//!
//! The palette follows the product brief: black / dark grey surfaces, orange
//! and red accents, white text, no RGB overload. All colours used by custom
//! widgets come from [`Palette`] so themes stay consistent.

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Visuals, epaint::Shadow,
};
use serde::{Deserialize, Serialize};

/// Available base themes.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ThemeKind {
    /// Default: dark grey surfaces.
    #[default]
    Dark,
    /// Pure black (OLED friendly).
    Midnight,
    /// Light surfaces for bright rooms.
    Light,
}

impl ThemeKind {
    pub const ALL: [Self; 3] = [Self::Dark, Self::Midnight, Self::Light];

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Dark => "theme.dark",
            Self::Midnight => "theme.midnight",
            Self::Light => "theme.light",
        }
    }
}

/// Accent colour.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    #[default]
    Orange,
    Red,
}

impl Accent {
    pub const ALL: [Self; 2] = [Self::Orange, Self::Red];

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Orange => "theme.accent.orange",
            Self::Red => "theme.accent.red",
        }
    }

    const fn color(self) -> Color32 {
        match self {
            Self::Orange => Color32::from_rgb(0xFF, 0x7A, 0x1A),
            Self::Red => Color32::from_rgb(0xE5, 0x39, 0x35),
        }
    }
}

/// Semantic colours used by custom widgets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub background: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_weak: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    /// Secondary accent (red) — used for losses, deaths, destructive actions.
    pub danger: Color32,
    /// Colour for positive results (orange family to stay on-brand).
    pub positive: Color32,
    /// Chart series colours.
    pub series: [Color32; 6],
}

impl Palette {
    /// Builds the palette for a theme / accent combination.
    pub fn new(kind: ThemeKind, accent: Accent) -> Self {
        let accent_color = accent.color();
        let danger = Color32::from_rgb(0xE5, 0x39, 0x35);
        let orange = Color32::from_rgb(0xFF, 0x7A, 0x1A);
        let series = [
            accent_color,
            Color32::from_rgb(0xF5, 0xF5, 0xF5),
            if accent == Accent::Red {
                orange
            } else {
                danger
            },
            Color32::from_rgb(0xFF, 0xB3, 0x47),
            Color32::from_rgb(0x9E, 0x9E, 0x9E),
            Color32::from_rgb(0xB7, 0x1C, 0x1C),
        ];
        match kind {
            ThemeKind::Dark => Self {
                dark: true,
                background: Color32::from_rgb(0x0F, 0x0F, 0x11),
                surface: Color32::from_rgb(0x18, 0x18, 0x1B),
                surface_hover: Color32::from_rgb(0x22, 0x22, 0x26),
                surface_alt: Color32::from_rgb(0x13, 0x13, 0x15),
                border: Color32::from_rgb(0x2A, 0x2A, 0x2F),
                text: Color32::from_rgb(0xF2, 0xF2, 0xF2),
                text_weak: Color32::from_rgb(0x9A, 0x9A, 0xA2),
                accent: accent_color,
                accent_soft: accent_color.gamma_multiply(0.18),
                danger,
                positive: orange,
                series,
            },
            ThemeKind::Midnight => Self {
                dark: true,
                background: Color32::BLACK,
                surface: Color32::from_rgb(0x0C, 0x0C, 0x0D),
                surface_hover: Color32::from_rgb(0x17, 0x17, 0x19),
                surface_alt: Color32::from_rgb(0x06, 0x06, 0x07),
                border: Color32::from_rgb(0x1E, 0x1E, 0x21),
                text: Color32::WHITE,
                text_weak: Color32::from_rgb(0x8C, 0x8C, 0x94),
                accent: accent_color,
                accent_soft: accent_color.gamma_multiply(0.16),
                danger,
                positive: orange,
                series,
            },
            ThemeKind::Light => Self {
                dark: false,
                background: Color32::from_rgb(0xF3, 0xF3, 0xF5),
                surface: Color32::WHITE,
                surface_hover: Color32::from_rgb(0xEE, 0xEE, 0xF1),
                surface_alt: Color32::from_rgb(0xE8, 0xE8, 0xEC),
                border: Color32::from_rgb(0xD9, 0xD9, 0xDF),
                text: Color32::from_rgb(0x16, 0x16, 0x18),
                text_weak: Color32::from_rgb(0x5F, 0x5F, 0x68),
                accent: accent_color,
                accent_soft: accent_color.gamma_multiply(0.20),
                danger,
                positive: Color32::from_rgb(0xD9, 0x5E, 0x00),
                series: [
                    accent_color,
                    Color32::from_rgb(0x30, 0x30, 0x34),
                    series[2],
                    Color32::from_rgb(0xE0, 0x8A, 0x00),
                    Color32::from_rgb(0x80, 0x80, 0x88),
                    Color32::from_rgb(0xB7, 0x1C, 0x1C),
                ],
            },
        }
    }
}

/// Corner radius used for cards and buttons.
pub const RADIUS: u8 = 10;

/// Applies the palette to every egui style.
pub fn apply(ctx: &egui::Context, palette: &Palette) {
    let mut visuals = if palette.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let radius = CornerRadius::same(RADIUS);
    let small_radius = CornerRadius::same(RADIUS / 2 + 2);

    visuals.panel_fill = palette.background;
    visuals.window_fill = palette.surface;
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.window_corner_radius = radius;
    visuals.menu_corner_radius = small_radius;
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if palette.dark { 140 } else { 40 }),
    };
    visuals.popup_shadow = visuals.window_shadow;
    visuals.extreme_bg_color = palette.surface_alt;
    visuals.faint_bg_color = palette.surface_alt;
    visuals.code_bg_color = palette.surface_alt;
    visuals.hyperlink_color = palette.accent;
    visuals.warn_fg_color = palette.accent;
    visuals.error_fg_color = palette.danger;
    visuals.selection.bg_fill = palette.accent.gamma_multiply(0.45);
    visuals.selection.stroke = Stroke::new(1.0, palette.text);
    visuals.slider_trailing_fill = true;
    visuals.striped = false;

    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = palette.surface;
    w.noninteractive.weak_bg_fill = palette.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    w.noninteractive.corner_radius = small_radius;

    w.inactive.bg_fill = palette.surface_hover;
    w.inactive.weak_bg_fill = palette.surface_hover;
    w.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    w.inactive.fg_stroke = Stroke::new(1.0, palette.text);
    w.inactive.corner_radius = small_radius;

    w.hovered.bg_fill = palette.surface_hover;
    w.hovered.weak_bg_fill = palette.surface_hover;
    w.hovered.bg_stroke = Stroke::new(1.0, palette.accent);
    w.hovered.fg_stroke = Stroke::new(1.5, palette.text);
    w.hovered.corner_radius = small_radius;
    w.hovered.expansion = 1.0;

    w.active.bg_fill = palette.accent;
    w.active.weak_bg_fill = palette.accent;
    w.active.bg_stroke = Stroke::new(1.0, palette.accent);
    w.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    w.active.corner_radius = small_radius;

    w.open = w.hovered;

    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.window_margin = Margin::same(14);
        style.spacing.interact_size.y = 28.0;
        style.animation_time = 0.15;
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(11.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            ),
            (
                TextStyle::Button,
                FontId::new(14.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Heading,
                FontId::new(22.0, FontFamily::Proportional),
            ),
        ]
        .into();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_contrasts_with_background() {
        for kind in ThemeKind::ALL {
            let p = Palette::new(kind, Accent::Orange);
            let lum = |c: Color32| f32::from(c.r()) + f32::from(c.g()) + f32::from(c.b());
            assert!((lum(p.text) - lum(p.background)).abs() > 400.0, "{kind:?}");
        }
    }
}
