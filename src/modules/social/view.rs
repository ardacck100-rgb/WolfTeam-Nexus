//! Social page UI (offline guide library + roadmap).

use chrono::Utc;
use egui::{RichText, Ui};

use crate::app::AppContext;
use crate::app::context::Focus;
use crate::app::task::{Pending, take_result};
use crate::i18n::{t, tf};
use crate::models::{Guide, GuideKind};
use crate::modules::companion::filter::matches_query;
use crate::ui::widgets;
use crate::utils::{format, validation};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Draft {
    kind: GuideKind,
    title: String,
    body: String,
    link: String,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            kind: GuideKind::Guide,
            title: String::new(),
            body: String::new(),
            link: String::new(),
        }
    }
}

impl Draft {
    fn validate(&self) -> Result<Guide, validation::ValidationError> {
        let link = validation::optional_url(&self.link)?;
        if self.kind == GuideKind::VideoLink && link.is_none() {
            return Err(validation::ValidationError("validation.invalid_url"));
        }
        Ok(Guide {
            id: 0,
            kind: self.kind,
            title: validation::required_text(&self.title, 120)?,
            body: validation::clean_text(&self.body, validation::MAX_LONG_TEXT)?,
            link,
            saved: false,
            created_at: Utc::now(),
        })
    }
}

#[derive(Default)]
pub struct SocialPage {
    guides: Vec<Guide>,
    loaded_rev: Option<u64>,
    task: Option<Pending<anyhow::Result<Vec<Guide>>>>,
    writes: Vec<Pending<anyhow::Result<()>>>,
    draft: Draft,
    error: Option<&'static str>,
    filter: String,
    saved_only: bool,
    expanded: Option<i64>,
}

impl SocialPage {
    pub fn focus(&mut self, focus: &Focus) {
        if let Focus::Guide(id) = focus {
            self.expanded = Some(*id);
            self.filter.clear();
            self.saved_only = false;
        }
    }

    fn sync(&mut self, ctx: &mut AppContext) {
        let mut changed = false;
        self.writes.retain_mut(|w| match w.poll() {
            crate::app::task::Poll::Waiting => true,
            crate::app::task::Poll::Ready(r) => {
                if let Err(e) = r {
                    tracing::error!("guide write failed: {e:#}");
                    ctx.toasts.error(t("error.save_failed"));
                }
                changed = true;
                false
            }
            crate::app::task::Poll::Lost => {
                changed = true;
                false
            }
        });
        if changed {
            ctx.revisions.guides += 1;
        }
        if self.loaded_rev != Some(ctx.revisions.guides) && self.task.is_none() {
            self.loaded_rev = Some(ctx.revisions.guides);
            let repo = ctx.db.guides();
            self.task = Some(ctx.spawner.spawn(async move { Ok(repo.list_all().await?) }));
        }
        match take_result(&mut self.task) {
            Some(Ok(g)) => self.guides = g,
            Some(Err(e)) => {
                tracing::error!("loading guides failed: {e:#}");
                ctx.toasts.error(t("error.load_failed"));
            }
            None => {}
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        self.sync(ctx);
        let p = ctx.palette;
        widgets::page_header(ui, &p, t("nav.social"), t("social.subtitle"));
        egui::ScrollArea::vertical()
            .id_salt("social")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                widgets::card(ui, &p, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        widgets::badge(
                            ui,
                            t("social.offline_badge"),
                            egui::Color32::WHITE,
                            p.danger,
                        );
                        ui.label(RichText::new(t("social.offline_explain")).color(p.text_weak));
                    });
                });
                ui.add_space(6.0);

                ui.columns(2, |cols| {
                    self.composer(&mut cols[0], ctx);
                    roadmap(&mut cols[1], ctx);
                });
                ui.add_space(6.0);
                self.library(ui, ctx);
            });
    }

    fn composer(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        let p = ctx.palette;
        let mut submit = false;
        widgets::titled_card(ui, &p, "✏", t("social.new_post"), |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                for k in GuideKind::ALL {
                    if widgets::chip(ui, &p, t(k.i18n_key()), self.draft.kind == k).clicked() {
                        self.draft.kind = k;
                    }
                }
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.draft.title)
                    .hint_text(t("social.title_hint"))
                    .desired_width(f32::INFINITY),
            );
            ui.add(
                egui::TextEdit::multiline(&mut self.draft.body)
                    .hint_text(t("social.body_hint"))
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.draft.link)
                    .hint_text(t("social.link_hint"))
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, &p, &format!("💾 {}", t("social.save_local")))
                    .clicked()
                {
                    submit = true;
                }
                if let Some(e) = self.error {
                    ui.label(RichText::new(t(e)).color(p.danger));
                }
            });
        });
        if submit {
            match self.draft.validate() {
                Ok(guide) => {
                    self.error = None;
                    self.draft = Draft {
                        kind: self.draft.kind,
                        ..Draft::default()
                    };
                    let repo = ctx.db.guides();
                    self.writes.push(ctx.spawner.spawn(async move {
                        repo.insert(&guide).await?;
                        Ok(())
                    }));
                    ctx.toasts.success(t("social.saved"));
                }
                Err(e) => self.error = Some(e.0),
            }
        }
    }

    fn library(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        let p = ctx.palette;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t("social.library"))
                    .strong()
                    .size(16.0)
                    .color(p.text),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text(t("common.search"))
                    .desired_width(200.0),
            );
            ui.toggle_value(
                &mut self.saved_only,
                format!("🔖 {}", t("social.saved_only")),
            );
        });
        let visible: Vec<&Guide> = self
            .guides
            .iter()
            .filter(|g| !self.saved_only || g.saved)
            .filter(|g| {
                self.filter.trim().is_empty() || matches_query(&[&g.title, &g.body], &self.filter)
            })
            .collect();
        if visible.is_empty() {
            widgets::empty_state(ui, &p, "📚", t("social.library_empty"));
            return;
        }
        let mut toggle_saved: Option<(i64, bool)> = None;
        let mut delete: Option<i64> = None;
        for g in visible {
            widgets::card(ui, &p, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    widgets::badge(ui, t(g.kind.i18n_key()), p.accent, p.accent_soft);
                    let title = ui.add(
                        egui::Label::new(RichText::new(&g.title).strong().color(p.text))
                            .sense(egui::Sense::click()),
                    );
                    if title.clicked() {
                        self.expanded = if self.expanded == Some(g.id) {
                            None
                        } else {
                            Some(g.id)
                        };
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("🗑")
                            .on_hover_text(t("common.delete"))
                            .clicked()
                        {
                            delete = Some(g.id);
                        }
                        let icon = if g.saved { "🔖" } else { "📑" };
                        if ui
                            .small_button(icon)
                            .on_hover_text(t("social.toggle_saved"))
                            .clicked()
                        {
                            toggle_saved = Some((g.id, !g.saved));
                        }
                        ui.label(
                            RichText::new(format::local_date(g.created_at))
                                .small()
                                .color(p.text_weak),
                        );
                    });
                });
                let expanded = self.expanded == Some(g.id);
                let body = if expanded {
                    g.body.clone()
                } else {
                    format::truncate(&g.body, 180)
                };
                if !body.is_empty() {
                    ui.label(RichText::new(body).color(p.text_weak));
                }
                if let Some(link) = &g.link {
                    ui.hyperlink_to(format::truncate(link, 60), link);
                }
            });
            ui.add_space(4.0);
        }
        if let Some((id, saved)) = toggle_saved {
            if let Some(g) = self.guides.iter_mut().find(|g| g.id == id) {
                g.saved = saved;
            }
            let repo = ctx.db.guides();
            self.writes.push(
                ctx.spawner
                    .spawn(async move { Ok(repo.set_saved(id, saved).await?) }),
            );
        }
        if let Some(id) = delete {
            self.guides.retain(|g| g.id != id);
            let repo = ctx.db.guides();
            self.writes
                .push(ctx.spawner.spawn(async move { Ok(repo.delete(id).await?) }));
            ctx.toasts.info(t("social.deleted"));
        }
    }
}

fn roadmap(ui: &mut Ui, ctx: &AppContext) {
    let p = ctx.palette;
    widgets::titled_card(ui, &p, "🗺", t("social.roadmap"), |ui| {
        ui.set_min_width(ui.available_width());
        for (icon, key) in [
            ("👥", "social.feature.friends"),
            ("💬", "social.feature.chat"),
            ("●", "social.feature.presence"),
            ("🛡", "social.feature.clans"),
            ("🏆", "social.feature.tournaments"),
            ("❤", "social.feature.interactions"),
        ] {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon).color(p.accent));
                ui.label(RichText::new(t(key)).color(p.text));
            });
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(tf("social.roadmap_note", env!("CARGO_PKG_VERSION")))
                .small()
                .color(p.text_weak),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_validation() {
        let mut d = Draft::default();
        assert_eq!(d.validate().unwrap_err().0, "validation.required");
        d.title = "Sniper rehberi".into();
        assert!(d.validate().is_ok());
        d.kind = GuideKind::VideoLink;
        assert_eq!(d.validate().unwrap_err().0, "validation.invalid_url");
        d.link = "https://example.com/v".into();
        assert_eq!(
            d.validate().unwrap().link.as_deref(),
            Some("https://example.com/v")
        );
        d.link = "javascript:alert(1)".into();
        assert!(d.validate().is_err());
    }
}
