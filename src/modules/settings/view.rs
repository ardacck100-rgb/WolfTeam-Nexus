//! Settings page UI.

use std::path::PathBuf;

use chrono::Local;
use egui::{RichText, Ui};

use crate::app::AppContext;
use crate::app::task::{Pending, take_result};
use crate::config::AppConfig;
use crate::database::backup::{self, ImportReport};
use crate::i18n::{self, Language, t, tf};
use crate::theme::{Accent, Palette, ThemeKind};
use crate::ui::widgets;
use crate::utils::validation;

enum Job {
    ExportSqlite(PathBuf),
    ExportJson(PathBuf),
    Import(ImportReport),
    ClearCache(u64),
}

#[derive(Default)]
pub struct SettingsPage {
    new_feed: String,
    feed_error: Option<&'static str>,
    import_path: String,
    job: Option<Pending<anyhow::Result<Job>>>,
    last_export: Option<PathBuf>,
}

impl SettingsPage {
    fn poll(&mut self, ctx: &mut AppContext) {
        match take_result(&mut self.job) {
            Some(Ok(Job::ExportSqlite(path) | Job::ExportJson(path))) => {
                ctx.toasts.success(tf("settings.exported", path.display()));
                self.last_export = Some(path);
            }
            Some(Ok(Job::Import(report))) => {
                ctx.revisions.bump_all();
                ctx.toasts.success(tf("settings.imported", report.total()));
            }
            Some(Ok(Job::ClearCache(n))) => {
                let images = ctx.images.clear();
                ctx.news.reset();
                ctx.revisions.news += 1;
                ctx.toasts
                    .success(tf("settings.cache_cleared", n + images as u64));
            }
            Some(Err(e)) => {
                tracing::error!("settings job failed: {e:#}");
                ctx.toasts
                    .error(tf("settings.job_failed", format!("{e:#}")));
            }
            None => {}
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        self.poll(ctx);
        let p = ctx.palette;
        widgets::page_header(ui, &p, t("nav.settings"), t("settings.subtitle"));
        egui::ScrollArea::vertical()
            .id_salt("settings")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(760.0);
                appearance(ui, ctx);
                ui.add_space(6.0);
                self.news(ui, ctx);
                ui.add_space(6.0);
                self.data(ui, ctx, &p);
                ui.add_space(6.0);
                about(ui, ctx);
            });
    }

    fn news(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        let p = ctx.palette;
        let mut changed = false;
        widgets::titled_card(ui, &p, "📰", t("settings.news"), |ui| {
            ui.set_min_width(ui.available_width());
            let mut remove = None;
            for (i, feed) in ctx.config.news.feeds.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui
                        .small_button("✖")
                        .on_hover_text(t("common.delete"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                    ui.label(RichText::new(feed).monospace().small().color(p.text));
                });
            }
            if let Some(i) = remove {
                ctx.config.news.feeds.remove(i);
                changed = true;
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_feed)
                        .hint_text("https://…/rss")
                        .desired_width(360.0),
                );
                if ui.button(t("common.add")).clicked() {
                    let url = self.new_feed.trim().to_owned();
                    if !validation::is_http_url(&url) {
                        self.feed_error = Some("validation.invalid_url");
                    } else if ctx.config.news.feeds.contains(&url) {
                        self.feed_error = Some("settings.feed_exists");
                    } else if ctx.config.news.feeds.len() >= 20 {
                        self.feed_error = Some("validation.too_large");
                    } else {
                        ctx.config.news.feeds.push(url);
                        self.new_feed.clear();
                        self.feed_error = None;
                        changed = true;
                    }
                }
                if let Some(e) = self.feed_error {
                    ui.label(RichText::new(t(e)).color(p.danger).small());
                }
            });
            ui.horizontal(|ui| {
                ui.label(t("settings.refresh_interval"));
                changed |= ui
                    .add(
                        egui::Slider::new(&mut ctx.config.news.refresh_minutes, 5..=720)
                            .suffix(t("settings.minutes_suffix")),
                    )
                    .changed();
            });
        });
        if changed {
            ctx.save_config();
        }
    }

    fn data(&mut self, ui: &mut Ui, ctx: &mut AppContext, p: &Palette) {
        let busy = self.job.is_some();
        let mut start: Option<Pending<anyhow::Result<Job>>> = None;
        widgets::titled_card(ui, p, "💾", t("settings.data"), |ui| {
            ui.set_min_width(ui.available_width());
            if ctx.ephemeral_db {
                ui.label(RichText::new(t("settings.ephemeral_db")).color(p.danger));
            }
            ui.label(
                RichText::new(t("settings.backup_hint"))
                    .small()
                    .color(p.text_weak),
            );
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    let stamp = Local::now().format("%Y%m%d-%H%M%S");
                    if ui
                        .button(format!("🗄 {}", t("settings.export_sqlite")))
                        .clicked()
                    {
                        let path = ctx.paths.export_dir().join(format!("nexus-{stamp}.db"));
                        let db = ctx.db.clone();
                        start = Some(ctx.spawner.spawn(async move {
                            db.export_sqlite(&path).await?;
                            Ok(Job::ExportSqlite(path))
                        }));
                    }
                    if ui
                        .button(format!("📄 {}", t("settings.export_json")))
                        .clicked()
                    {
                        let path = ctx.paths.export_dir().join(format!("nexus-{stamp}.json"));
                        let db = ctx.db.clone();
                        start = Some(ctx.spawner.spawn(async move {
                            backup::export_json(&db, &path).await?;
                            Ok(Job::ExportJson(path))
                        }));
                    }
                });
                if busy {
                    ui.spinner();
                }
            });
            if let Some(path) = &self.last_export {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(path.display().to_string())
                            .monospace()
                            .small()
                            .color(p.text_weak),
                    );
                    if ui
                        .small_button("📋")
                        .on_hover_text(t("common.copy"))
                        .clicked()
                    {
                        ui.ctx().copy_text(path.display().to_string());
                    }
                });
            }
            ui.separator();
            ui.label(t("settings.import"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.import_path)
                        .hint_text(t("settings.import_hint"))
                        .desired_width(360.0),
                );
                let path = PathBuf::from(self.import_path.trim());
                let valid = path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                    && path.is_file();
                if ui
                    .add_enabled(
                        valid && !busy,
                        egui::Button::new(t("settings.import_button")),
                    )
                    .clicked()
                {
                    let db = ctx.db.clone();
                    start = Some(ctx.spawner.spawn(async move {
                        Ok(Job::Import(backup::import_json(&db, &path).await?))
                    }));
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(format!("🗑 {}", t("settings.clear_cache"))),
                    )
                    .clicked()
                {
                    let repo = ctx.db.news();
                    start = Some(
                        ctx.spawner
                            .spawn(async move { Ok(Job::ClearCache(repo.clear().await?)) }),
                    );
                }
                ui.label(
                    RichText::new(t("settings.clear_cache_hint"))
                        .small()
                        .color(p.text_weak),
                );
            });
        });
        if start.is_some() {
            self.job = start;
        }
    }
}

fn appearance(ui: &mut Ui, ctx: &mut AppContext) {
    let p = ctx.palette;
    let before = ctx.config.clone();
    let mut scale_committed = false;
    widgets::titled_card(ui, &p, "🎨", t("settings.appearance"), |ui| {
        ui.set_min_width(ui.available_width());
        let cfg = &mut ctx.config;
        egui::Grid::new("appearance")
            .num_columns(2)
            .spacing([16.0, 10.0])
            .show(ui, |ui| {
                ui.label(t("settings.theme"));
                ui.horizontal(|ui| {
                    for k in ThemeKind::ALL {
                        if widgets::chip(ui, &p, t(k.i18n_key()), cfg.theme == k).clicked() {
                            cfg.theme = k;
                        }
                    }
                });
                ui.end_row();
                ui.label(t("settings.accent"));
                ui.horizontal(|ui| {
                    for a in Accent::ALL {
                        if widgets::chip(ui, &p, t(a.i18n_key()), cfg.accent == a).clicked() {
                            cfg.accent = a;
                        }
                    }
                });
                ui.end_row();
                ui.label(t("settings.language"));
                ui.horizontal(|ui| {
                    for l in Language::ALL {
                        if widgets::chip(ui, &p, l.native_name(), cfg.language == l).clicked() {
                            cfg.language = l;
                        }
                    }
                });
                ui.end_row();
                ui.label(t("settings.ui_scale"));
                let resp = ui.add(
                    egui::Slider::new(&mut cfg.ui_scale, AppConfig::SCALE_RANGE)
                        .step_by(0.05)
                        .suffix("×"),
                );
                // Apply the zoom only once the slider is released, otherwise the
                // slider moves under the cursor while dragging.
                scale_committed = resp.drag_stopped() || (resp.changed() && !resp.dragged());
                ui.end_row();
                ui.label(t("settings.animations"));
                ui.checkbox(&mut cfg.animations, t("settings.animations_hint"));
                ui.end_row();
            });
    });
    if scale_committed {
        ui.ctx().set_zoom_factor(ctx.config.ui_scale);
        ctx.save_config();
    }
    let only_scale_changed = AppConfig {
        ui_scale: before.ui_scale,
        ..ctx.config.clone()
    } == before;
    if !only_scale_changed {
        i18n::set_language(ctx.config.language);
        ctx.palette = Palette::new(ctx.config.theme, ctx.config.accent);
        crate::theme::apply(ui.ctx(), &ctx.palette);
        ctx.save_config();
    }
}

fn about(ui: &mut Ui, ctx: &AppContext) {
    let p = ctx.palette;
    widgets::titled_card(ui, &p, "ℹ", t("settings.about"), |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new(format!("WolfTeam Nexus v{}", env!("CARGO_PKG_VERSION")))
                .strong()
                .color(p.text),
        );
        ui.label(RichText::new(t("settings.about_text")).color(p.text_weak));
        egui::Grid::new("paths")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for (label, path) in [
                    (
                        t("settings.path.config"),
                        ctx.paths.config_file.display().to_string(),
                    ),
                    (
                        t("settings.path.data"),
                        ctx.paths.data_dir.display().to_string(),
                    ),
                    (
                        t("settings.path.catalog"),
                        ctx.paths.catalog_override_dir().display().to_string(),
                    ),
                ] {
                    ui.label(RichText::new(label).small().color(p.text_weak));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&path).monospace().small());
                        if ui
                            .small_button("📋")
                            .on_hover_text(t("common.copy"))
                            .clicked()
                        {
                            ui.ctx().copy_text(path.clone());
                        }
                    });
                    ui.end_row();
                }
            });
        ui.label(
            RichText::new(t("settings.shortcuts"))
                .small()
                .color(p.text_weak),
        );
    });
}
