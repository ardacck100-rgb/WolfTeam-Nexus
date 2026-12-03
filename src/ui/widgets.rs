//! Styled widgets shared by all pages.

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Response, RichText, Sense, Stroke, Ui,
    Vec2,
};

use crate::theme::{Palette, RADIUS};

/// A rounded surface with an animated hover border.
pub fn card<R>(ui: &mut Ui, palette: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.next_auto_id();
    let hovered_last = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let t = ui.ctx().animate_bool_with_time(id, hovered_last, 0.15);
    let border = lerp_color(palette.border, palette.accent.gamma_multiply(0.7), t);
    let inner = Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::same(14))
        // A non-justified layout: inside justified parents (e.g. `columns`)
        // egui would otherwise stretch wrapped text to both edges.
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.with_layout(Layout::top_down(Align::Min), add).inner
        });
    let hovered = inner.response.contains_pointer();
    if hovered != hovered_last {
        ui.ctx().data_mut(|d| d.insert_temp(id, hovered));
    }
    inner.inner
}

/// Card with a title row.
pub fn titled_card<R>(
    ui: &mut Ui,
    palette: &Palette,
    icon: &str,
    title: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    card(ui, palette, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(icon).color(palette.accent).size(16.0));
            ui.label(RichText::new(title).strong().size(15.0).color(palette.text));
        });
        ui.add_space(4.0);
        add(ui)
    })
}

/// Page header: big title + optional subtitle.
pub fn page_header(ui: &mut Ui, palette: &Palette, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).heading().strong().color(palette.text));
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).color(palette.text_weak));
    }
    ui.add_space(8.0);
}

/// Small section caption.
pub fn section_title(ui: &mut Ui, palette: &Palette, text: &str) {
    ui.add_space(6.0);
    ui.label(
        RichText::new(text.to_uppercase())
            .small()
            .strong()
            .color(palette.text_weak),
    );
}

/// A large number with a caption.
pub fn stat_tile(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    value: &str,
    accent: Option<Color32>,
) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).small().color(palette.text_weak));
        ui.label(
            RichText::new(value)
                .size(24.0)
                .strong()
                .color(accent.unwrap_or(palette.text)),
        );
    });
}

/// Pill shaped label.
pub fn badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| ui.label(RichText::new(text).small().color(fg)))
        .response
}

/// A horizontal 0–100 rating bar with a numeric label.
pub fn rating_bar(ui: &mut Ui, palette: &Palette, label: &str, value: f32, max: f32, invert: bool) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [92.0, 18.0],
            egui::Label::new(RichText::new(label).color(palette.text_weak)),
        );
        let width = (ui.available_width() - 44.0).max(40.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 8.0), Sense::hover());
        let frac = if max > 0.0 {
            (value / max).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, palette.surface_alt);
        let mut fill = rect;
        fill.set_width(rect.width() * frac);
        let color = if invert && frac > 0.66 {
            palette.danger
        } else {
            palette.accent
        };
        painter.rect_filled(fill, 4.0, color);
        ui.label(
            RichText::new(format!("{value:.0}"))
                .color(palette.text)
                .monospace(),
        );
    });
}

/// Centered placeholder used when a list is empty.
pub fn empty_state(ui: &mut Ui, palette: &Palette, icon: &str, text: &str) {
    ui.add_space(16.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(icon).size(32.0).color(palette.text_weak));
        ui.label(RichText::new(text).color(palette.text_weak));
    });
    ui.add_space(16.0);
}

/// Primary (accent filled) button.
pub fn primary_button(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(palette.accent)
            .corner_radius(CornerRadius::same(RADIUS / 2 + 2)),
    )
}

/// Destructive (red outline) button.
pub fn danger_button(ui: &mut Ui, palette: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(palette.danger))
            .stroke(Stroke::new(1.0, palette.danger))
            .fill(Color32::TRANSPARENT),
    )
}

/// Sidebar navigation entry with animated hover / selection highlight.
pub fn nav_item(
    ui: &mut Ui,
    palette: &Palette,
    icon: &str,
    label: &str,
    selected: bool,
    animate: bool,
) -> Response {
    let size = Vec2::new(ui.available_width(), 38.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let mut truncated = false;
    let anim_time = if animate { 0.12 } else { 0.0 };
    let hover_t =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), anim_time);
    let sel_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("sel"), selected, anim_time * 1.5);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let bg = lerp_color(
            Color32::TRANSPARENT,
            palette.surface_hover,
            hover_t.max(sel_t),
        );
        painter.rect_filled(rect, CornerRadius::same(8), bg);
        if sel_t > 0.0 {
            let bar_h = rect.height() * 0.55 * sel_t;
            let bar = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 2.0, rect.center().y),
                Vec2::new(3.0, bar_h),
            );
            painter.rect_filled(bar, 2.0, palette.accent);
        }
        let text_color = lerp_color(palette.text_weak, palette.text, hover_t.max(sel_t));
        let icon_color = lerp_color(palette.text_weak, palette.accent, sel_t);
        let x = rect.left() + 14.0 + 2.0 * hover_t;
        painter.text(
            egui::pos2(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            icon,
            egui::FontId::proportional(16.0),
            icon_color,
        );
        // Long labels are cut with an ellipsis instead of overflowing into
        // neighbouring panels; the full text is shown as a tooltip.
        let max_width = (rect.right() - (x + 28.0)).max(10.0);
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_owned(),
            egui::FontId::proportional(14.5),
            text_color,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
        let galley = painter.layout_job(job);
        truncated = galley.elided;
        let pos = egui::pos2(x + 28.0, rect.center().y - galley.size().y / 2.0);
        painter.galley(pos, galley, text_color);
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if truncated {
        response.on_hover_text(label)
    } else {
        response
    }
}

/// A selectable chip (filter toggle).
pub fn chip(ui: &mut Ui, palette: &Palette, text: &str, selected: bool) -> Response {
    let (fg, bg, stroke) = if selected {
        (Color32::WHITE, palette.accent, palette.accent)
    } else {
        (palette.text_weak, palette.surface, palette.border)
    };
    ui.add(
        egui::Button::new(RichText::new(text).color(fg).small())
            .fill(bg)
            .stroke(Stroke::new(1.0, stroke))
            .corner_radius(CornerRadius::same(255)),
    )
}

/// Progress bar with the percentage on the right.
pub fn progress(ui: &mut Ui, palette: &Palette, fraction: f32) {
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        let width = (ui.available_width() - 52.0).max(40.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 10.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 5.0, palette.surface_alt);
        let mut fill = rect;
        fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
        painter.rect_filled(fill, 5.0, palette.accent);
        ui.label(
            RichText::new(crate::utils::format::percent_int(f64::from(
                fraction.clamp(0.0, 1.0),
            )))
            .color(palette.text)
            .monospace(),
        );
    });
}

/// Linear interpolation between two colours (premultiplied).
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

/// Bullet list of strings.
pub fn bullet_list(ui: &mut Ui, palette: &Palette, items: &[String], bullet_color: Color32) {
    for item in items {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("•").color(bullet_color));
            ui.label(RichText::new(item).color(palette.text));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lerp_endpoints() {
        let a = Color32::from_rgb(0, 0, 0);
        let b = Color32::from_rgb(200, 100, 50);
        assert_eq!(lerp_color(a, b, 0.0), a);
        assert_eq!(lerp_color(a, b, 1.0), b);
        assert_eq!(lerp_color(a, b, 0.5), Color32::from_rgb(100, 50, 25));
    }
}
