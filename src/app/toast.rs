//! Transient in-app notifications.

use egui::{Align2, Color32, Frame, Margin, RichText, Stroke};

use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
struct Toast {
    text: String,
    kind: ToastKind,
    /// Seconds since app start when the toast was created; `None` until the
    /// first frame it is shown (so toasts pushed off-thread get full time).
    born: Option<f64>,
}

/// A small queue of notifications rendered bottom-right.
#[derive(Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
}

impl Toasts {
    const LIFETIME: f64 = 4.0;
    const FADE: f64 = 0.3;
    const MAX: usize = 4;

    pub fn push(&mut self, kind: ToastKind, text: impl Into<String>) {
        let text = text.into();
        tracing::debug!(?kind, %text, "toast");
        self.items.push(Toast {
            text,
            kind,
            born: None,
        });
        if self.items.len() > Self::MAX {
            self.items.remove(0);
        }
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.push(ToastKind::Info, text);
    }

    pub fn success(&mut self, text: impl Into<String>) {
        self.push(ToastKind::Success, text);
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.push(ToastKind::Error, text);
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Draws the toasts and expires old ones.
    pub fn show(&mut self, ctx: &egui::Context, palette: &Palette, animate: bool) {
        let now = ctx.input(|i| i.time);
        for t in &mut self.items {
            t.born.get_or_insert(now);
        }
        self.items
            .retain(|t| now - t.born.unwrap_or(now) < Self::LIFETIME);
        if self.items.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::unique("nexus_toasts"))
            .anchor(Align2::RIGHT_BOTTOM, [-16.0, -16.0])
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width(340.0);
                for toast in &self.items {
                    let age = now - toast.born.unwrap_or(now);
                    let alpha = if animate {
                        let fade_in = (age / Self::FADE).min(1.0);
                        let fade_out = ((Self::LIFETIME - age) / Self::FADE).min(1.0);
                        fade_in.min(fade_out).max(0.0) as f32
                    } else {
                        1.0
                    };
                    let accent: Color32 = match toast.kind {
                        ToastKind::Info => palette.text_weak,
                        ToastKind::Success => palette.accent,
                        ToastKind::Error => palette.danger,
                    };
                    let icon = match toast.kind {
                        ToastKind::Info => "ℹ",
                        ToastKind::Success => "✔",
                        ToastKind::Error => "⚠",
                    };
                    ui.scope(|ui| {
                        ui.set_opacity(alpha);
                        Frame::new()
                            .fill(palette.surface)
                            .stroke(Stroke::new(1.0, accent))
                            .corner_radius(8)
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(icon).color(accent).strong());
                                    ui.label(RichText::new(&toast.text).color(palette.text));
                                });
                            });
                    });
                }
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
}
