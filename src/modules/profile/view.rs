//! Profile page UI.

use std::path::Path;

use egui::{Color32, RichText, Ui, vec2};

use super::badges;
use crate::app::AppContext;
use crate::app::task::{Pending, take_result};
use crate::i18n::t;
use crate::models::{AimSessionRecord, MatchRecord, Profile};
use crate::modules::stats::calc;
use crate::theme::Palette;
use crate::ui::widgets;
use crate::utils::validation::{self, MAX_LONG_TEXT, MAX_SHORT_TEXT};

type Loaded = (Profile, Vec<MatchRecord>, Vec<AimSessionRecord>);

#[derive(Default)]
pub struct ProfilePage {
    profile: Profile,
    draft: Profile,
    earned: Vec<&'static str>,
    loaded_rev: Option<(u64, u64, u64)>,
    task: Option<Pending<anyhow::Result<Loaded>>>,
    saving: Option<Pending<anyhow::Result<()>>>,
    error: Option<&'static str>,
}

impl ProfilePage {
    fn sync(&mut self, ctx: &mut AppContext) {
        let rev = (
            ctx.revisions.profile,
            ctx.revisions.matches,
            ctx.revisions.aim,
        );
        if self.loaded_rev != Some(rev) && self.task.is_none() {
            self.loaded_rev = Some(rev);
            let db = ctx.db.clone();
            self.task = Some(ctx.spawner.spawn(async move {
                Ok((
                    db.profile().load().await?,
                    db.matches().list_all().await?,
                    db.aim().list_all().await?,
                ))
            }));
        }
        match take_result(&mut self.task) {
            Some(Ok((profile, matches, aim))) => {
                let refs: Vec<&MatchRecord> = matches.iter().collect();
                self.earned = badges::earned(&calc::summarize(&refs), &aim);
                // Keep unsaved edits when only stats changed.
                if self.draft == self.profile {
                    self.draft = profile.clone();
                }
                self.profile = profile;
            }
            Some(Err(e)) => {
                tracing::error!("profile load failed: {e:#}");
                ctx.toasts.error(t("error.load_failed"));
            }
            None => {}
        }
        match take_result(&mut self.saving) {
            Some(Ok(())) => {
                ctx.revisions.profile += 1;
                ctx.toasts.success(t("profile.saved"));
            }
            Some(Err(e)) => {
                tracing::error!("profile save failed: {e:#}");
                ctx.toasts.error(t("error.save_failed"));
            }
            None => {}
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        self.sync(ctx);
        let p = ctx.palette;
        widgets::page_header(ui, &p, t("nav.profile"), t("profile.subtitle"));
        egui::ScrollArea::vertical()
            .id_salt("profile")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.preview(ui, ctx);
                ui.add_space(6.0);
                self.badges(ui, &p);
                ui.add_space(6.0);
                self.editor(ui, ctx);
            });
    }

    fn preview(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        let p = ctx.palette;
        let cover = ctx
            .images
            .get(ui.ctx(), &ctx.spawner, Path::new(&self.profile.cover_path));
        let avatar = ctx
            .images
            .get(ui.ctx(), &ctx.spawner, Path::new(&self.profile.avatar_path));
        let catalog = ctx.catalog.clone();
        widgets::card(ui, &p, |ui| {
            ui.set_min_width(ui.available_width());
            // Cover
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 110.0), egui::Sense::hover());
            if let Some(tex) = &cover {
                egui::Image::new(tex)
                    .corner_radius(8)
                    .maintain_aspect_ratio(false)
                    .paint_at(ui, rect);
            } else {
                let painter = ui.painter();
                painter.rect_filled(rect, 8.0, p.surface_alt);
                painter.rect_filled(
                    egui::Rect::from_min_size(rect.min, vec2(rect.width(), 3.0)),
                    0.0,
                    p.accent,
                );
            }
            ui.horizontal(|ui| {
                let size = 72.0;
                if let Some(tex) = &avatar {
                    ui.add(
                        egui::Image::new(tex)
                            .fit_to_exact_size(vec2(size, size))
                            .corner_radius(36),
                    );
                } else {
                    let (r, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(r.center(), size / 2.0, p.accent_soft);
                    let initial = self
                        .profile
                        .nickname
                        .chars()
                        .next()
                        .map_or("🐺".to_owned(), |c| c.to_uppercase().to_string());
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        initial,
                        egui::FontId::proportional(30.0),
                        p.accent,
                    );
                }
                ui.vertical(|ui| {
                    let name = if self.profile.nickname.is_empty() {
                        t("profile.no_nickname")
                    } else {
                        &self.profile.nickname
                    };
                    ui.label(RichText::new(name).size(22.0).strong().color(p.text));
                    ui.horizontal_wrapped(|ui| {
                        if !self.profile.server.is_empty() {
                            widgets::badge(
                                ui,
                                &format!("🌐 {}", self.profile.server),
                                p.text,
                                p.surface_hover,
                            );
                        }
                        if let Some(w) = catalog.weapon(&self.profile.favorite_weapon) {
                            widgets::badge(ui, &format!("🔫 {}", w.name), p.text, p.surface_hover);
                        }
                        if let Some(w) = catalog
                            .wolves
                            .iter()
                            .find(|w| w.id == self.profile.favorite_wolf)
                        {
                            widgets::badge(ui, &format!("🐺 {}", w.name), p.text, p.surface_hover);
                        }
                    });
                    if !self.profile.bio.is_empty() {
                        ui.label(RichText::new(&self.profile.bio).color(p.text_weak));
                    }
                });
            });
        });
    }

    fn badges(&self, ui: &mut Ui, p: &Palette) {
        widgets::titled_card(ui, p, "🏅", t("profile.badges"), |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                for b in badges::ALL {
                    let has = self.earned.contains(&b.id);
                    let (fg, bg) = if has {
                        (Color32::WHITE, p.accent)
                    } else {
                        (p.text_weak, p.surface_hover)
                    };
                    widgets::badge(ui, &format!("{} {}", b.icon, t(b.name_key)), fg, bg)
                        .on_hover_text(t(b.desc_key));
                }
            });
            ui.label(
                RichText::new(format!("{} / {}", self.earned.len(), badges::ALL.len()))
                    .small()
                    .color(p.text_weak),
            );
        });
    }

    fn editor(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        let p = ctx.palette;
        let catalog = ctx.catalog.clone();
        let mut save = false;
        widgets::titled_card(ui, &p, "✏", t("profile.edit"), |ui| {
            ui.set_min_width(ui.available_width());
            let d = &mut self.draft;
            egui::Grid::new("profile_form")
                .num_columns(2)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label(t("profile.nickname"));
                    ui.add(egui::TextEdit::singleline(&mut d.nickname).char_limit(MAX_SHORT_TEXT));
                    ui.end_row();
                    ui.label(t("profile.server"));
                    ui.add(egui::TextEdit::singleline(&mut d.server).char_limit(MAX_SHORT_TEXT));
                    ui.end_row();

                    ui.label(t("profile.favorite_weapon"));
                    let current = catalog
                        .weapon(&d.favorite_weapon)
                        .map_or("—", |w| w.name.as_str());
                    egui::ComboBox::from_id_salt("fav_weapon")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.favorite_weapon, String::new(), "—");
                            for w in &catalog.weapons {
                                ui.selectable_value(&mut d.favorite_weapon, w.id.clone(), &w.name);
                            }
                        });
                    ui.end_row();

                    ui.label(t("profile.favorite_wolf"));
                    let current = catalog
                        .wolves
                        .iter()
                        .find(|w| w.id == d.favorite_wolf)
                        .map_or("—", |w| w.name.as_str());
                    egui::ComboBox::from_id_salt("fav_wolf")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.favorite_wolf, String::new(), "—");
                            for w in &catalog.wolves {
                                ui.selectable_value(&mut d.favorite_wolf, w.id.clone(), &w.name);
                            }
                        });
                    ui.end_row();

                    ui.label(t("profile.bio"));
                    ui.add(
                        egui::TextEdit::multiline(&mut d.bio)
                            .desired_rows(3)
                            .char_limit(1000),
                    );
                    ui.end_row();
                    ui.label(t("profile.avatar"));
                    ui.add(
                        egui::TextEdit::singleline(&mut d.avatar_path)
                            .hint_text(t("profile.image_hint")),
                    );
                    ui.end_row();
                    ui.label(t("profile.cover"));
                    ui.add(
                        egui::TextEdit::singleline(&mut d.cover_path)
                            .hint_text(t("profile.image_hint")),
                    );
                    ui.end_row();
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let dirty = self.draft != self.profile;
                if ui
                    .add_enabled_ui(dirty && self.saving.is_none(), |ui| {
                        widgets::primary_button(ui, &p, &format!("💾 {}", t("common.save")))
                    })
                    .inner
                    .clicked()
                {
                    save = true;
                }
                if ui
                    .add_enabled(dirty, egui::Button::new(t("common.cancel")))
                    .clicked()
                {
                    self.draft = self.profile.clone();
                    self.error = None;
                }
                if let Some(e) = self.error {
                    ui.label(RichText::new(t(e)).color(p.danger));
                }
            });
        });
        if save {
            match validate(&self.draft) {
                Ok(clean) => {
                    self.error = None;
                    ctx.images.invalidate(Path::new(&clean.avatar_path));
                    ctx.images.invalidate(Path::new(&clean.cover_path));
                    let repo = ctx.db.profile();
                    let to_save = clean.clone();
                    self.draft = clean;
                    self.saving = Some(
                        ctx.spawner
                            .spawn(async move { Ok(repo.save(&to_save).await?) }),
                    );
                }
                Err(e) => self.error = Some(e.0),
            }
        }
    }
}

/// Validates and normalises a profile before saving.
pub fn validate(p: &Profile) -> Result<Profile, validation::ValidationError> {
    let image = |s: &str| -> Result<String, validation::ValidationError> {
        let s = validation::clean_text(s, 1024)?;
        if !s.is_empty() && !Path::new(&s).is_file() {
            return Err(validation::ValidationError("validation.file_not_found"));
        }
        Ok(s)
    };
    Ok(Profile {
        nickname: validation::clean_text(&p.nickname, MAX_SHORT_TEXT)?,
        server: validation::clean_text(&p.server, MAX_SHORT_TEXT)?,
        favorite_weapon: p.favorite_weapon.clone(),
        favorite_wolf: p.favorite_wolf.clone(),
        bio: validation::clean_text(&p.bio, MAX_LONG_TEXT)?,
        avatar_path: image(&p.avatar_path)?,
        cover_path: image(&p.cover_path)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_image_is_rejected() {
        let p = Profile {
            avatar_path: "/nope/avatar.png".into(),
            ..Profile::default()
        };
        assert_eq!(validate(&p).unwrap_err().0, "validation.file_not_found");
        let ok = Profile {
            nickname: "  Kurt  ".into(),
            ..Profile::default()
        };
        assert_eq!(validate(&ok).unwrap().nickname, "Kurt");
    }
}
