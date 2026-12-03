//! Dashboard UI.

use chrono::Utc;
use egui::{RichText, ScrollArea, Ui};

use crate::app::context::Focus;
use crate::app::task::{Pending, take_result};
use crate::app::{AppContext, Route};
use crate::i18n::{t, tf};
use crate::models::{AimSessionRecord, MatchOutcome, MatchRecord};
use crate::modules::companion::view::news_card;
use crate::modules::stats::calc::{self, Bucket, Period};
use crate::theme::Palette;
use crate::ui::{charts, widgets};
use crate::utils::format;

type Loaded = (Vec<MatchRecord>, Option<AimSessionRecord>, String);

/// Actions the dashboard asks the shell to perform on other pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardAction {
    AddMatch,
}

#[derive(Default)]
pub struct DashboardPage {
    matches: Vec<MatchRecord>,
    last_aim: Option<AimSessionRecord>,
    nickname: String,
    loaded_rev: Option<(u64, u64, u64)>,
    task: Option<Pending<anyhow::Result<Loaded>>>,
}

impl DashboardPage {
    fn sync(&mut self, ctx: &mut AppContext) {
        let rev = (
            ctx.revisions.matches,
            ctx.revisions.aim,
            ctx.revisions.profile,
        );
        if self.loaded_rev != Some(rev) && self.task.is_none() {
            self.loaded_rev = Some(rev);
            let db = ctx.db.clone();
            self.task = Some(ctx.spawner.spawn(async move {
                Ok((
                    db.matches().list_all().await?,
                    db.aim().latest().await?,
                    db.profile().load().await?.nickname,
                ))
            }));
        }
        match take_result(&mut self.task) {
            Some(Ok((m, a, n))) => {
                self.matches = m;
                self.last_aim = a;
                self.nickname = n;
            }
            Some(Err(e)) => {
                tracing::error!("dashboard load failed: {e:#}");
                ctx.toasts.error(t("error.load_failed"));
            }
            None => {}
        }
        ctx.news
            .ensure_started(&ctx.spawner, &ctx.db, &ctx.http, &ctx.config.news);
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &mut AppContext) -> Option<DashboardAction> {
        self.sync(ctx);
        let p = ctx.palette;
        let mut action = None;
        let greeting = if self.nickname.is_empty() {
            t("dashboard.welcome").to_owned()
        } else {
            tf("dashboard.welcome_name", &self.nickname)
        };
        widgets::page_header(ui, &p, &greeting, t("dashboard.subtitle"));

        ScrollArea::vertical()
            .id_salt("dashboard")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Quick actions
                ui.horizontal(|ui| {
                    if widgets::primary_button(ui, &p, &format!("➕ {}", t("dashboard.add_match")))
                        .clicked()
                    {
                        action = Some(DashboardAction::AddMatch);
                    }
                    if ui.button(format!("🎯 {}", t("dashboard.train"))).clicked() {
                        ctx.navigate(Route::AimTrainer, None);
                    }
                    if ui
                        .button(format!("📖 {}", t("dashboard.browse_weapons")))
                        .clicked()
                    {
                        ctx.navigate(Route::Companion, None);
                    }
                });
                ui.add_space(6.0);

                self.key_numbers(ui, &p);
                ui.add_space(6.0);
                tip_of_the_day(ui, ctx);
                ui.add_space(6.0);

                let wide = ui.available_width() > 820.0;
                if wide {
                    ui.columns(2, |cols| {
                        self.weekly_card(&mut cols[0], &p);
                        news_preview(&mut cols[1], ctx);
                    });
                    ui.columns(3, |cols| {
                        events_card(&mut cols[0], ctx);
                        patch_card(&mut cols[1], ctx);
                        friends_card(&mut cols[2], ctx);
                    });
                } else {
                    self.weekly_card(ui, &p);
                    news_preview(ui, ctx);
                    events_card(ui, ctx);
                    patch_card(ui, ctx);
                    friends_card(ui, ctx);
                }
            });
        action
    }

    fn key_numbers(&self, ui: &mut Ui, p: &Palette) {
        let all: Vec<&MatchRecord> = self.matches.iter().collect();
        let s = calc::summarize(&all);
        widgets::card(ui, p, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(40.0, 10.0);
                let has = s.matches > 0;
                widgets::stat_tile(
                    ui,
                    p,
                    t("stats.kd"),
                    &if has {
                        format::ratio(s.kd)
                    } else {
                        "—".into()
                    },
                    Some(p.accent),
                );
                widgets::stat_tile(
                    ui,
                    p,
                    t("stats.headshot_rate"),
                    &if has {
                        format::percent(s.headshot_rate)
                    } else {
                        "—".into()
                    },
                    None,
                );
                widgets::stat_tile(
                    ui,
                    p,
                    t("stats.win_rate"),
                    &if has {
                        format::percent(s.win_rate)
                    } else {
                        "—".into()
                    },
                    None,
                );
                let aim = self.last_aim.as_ref().map_or_else(
                    || "—".to_owned(),
                    |a| format!("{} · {}", a.score, t(a.mode.i18n_key())),
                );
                widgets::stat_tile(ui, p, t("dashboard.last_aim"), &aim, None);
                let last = self.matches.first().map_or_else(
                    || "—".to_owned(),
                    |m| {
                        let d = &m.data;
                        let o = match d.outcome {
                            MatchOutcome::Win => "W",
                            MatchOutcome::Lose => "L",
                            MatchOutcome::Draw => "D",
                        };
                        format!("{o} · {}/{}/{}", d.kills, d.deaths, d.assists)
                    },
                );
                widgets::stat_tile(ui, p, t("dashboard.last_match"), &last, None);
            });
        });
    }

    fn weekly_card(&self, ui: &mut Ui, p: &Palette) {
        widgets::titled_card(ui, p, "📈", t("dashboard.weekly"), |ui| {
            ui.set_min_width(ui.available_width());
            let week = calc::in_period(&self.matches, Period::Week, Utc::now());
            if week.is_empty() {
                ui.label(RichText::new(t("dashboard.weekly_empty")).color(p.text_weak));
                return;
            }
            let points = calc::timeline(week.iter().copied(), Bucket::Day, 7);
            let labels: Vec<String> = points.iter().map(|pt| pt.label.clone()).collect();
            charts::line_chart(
                ui,
                p,
                "dash_weekly",
                160.0,
                vec![
                    charts::Series {
                        name: t("stats.kd"),
                        points: points
                            .iter()
                            .enumerate()
                            .map(|(i, pt)| [i as f64, pt.kd()])
                            .collect(),
                    },
                    charts::Series {
                        name: t("stats.matches"),
                        points: points
                            .iter()
                            .enumerate()
                            .map(|(i, pt)| [i as f64, pt.matches as f64])
                            .collect(),
                    },
                ],
                &labels,
            );
            let s = calc::summarize(&week);
            ui.label(
                RichText::new(tf(
                    "dashboard.weekly_summary",
                    format!("{} · K/D {}", s.matches, format::ratio(s.kd)),
                ))
                .small()
                .color(p.text_weak),
            );
        });
    }
}

fn tip_of_the_day(ui: &mut Ui, ctx: &mut AppContext) {
    let p = ctx.palette;
    let catalog = ctx.catalog.clone();
    let today = chrono::Local::now().date_naive();
    let Some((guide, tip)) = catalog.tip_of_the_day(today) else {
        return;
    };
    let mut open = false;
    widgets::card(ui, &p, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("💡").size(18.0));
            ui.label(
                RichText::new(t("dashboard.tip_of_the_day"))
                    .strong()
                    .color(p.accent),
            );
            ui.label(RichText::new(tip).color(p.text));
        });
        if ui.link(tf("dashboard.tip_from", &guide.title)).clicked() {
            open = true;
        }
    });
    if open {
        ctx.navigate(Route::Companion, Some(Focus::GameGuide(guide.id.clone())));
    }
}

fn news_preview(ui: &mut Ui, ctx: &mut AppContext) {
    let p = ctx.palette;
    let mut open_all = false;
    widgets::titled_card(ui, &p, "📰", t("dashboard.news"), |ui| {
        ui.set_min_width(ui.available_width());
        if ctx.news.items.is_empty() {
            if ctx.news.is_loading() {
                ui.spinner();
            } else {
                ui.label(RichText::new(t("news.empty")).color(p.text_weak));
            }
        }
        for item in ctx.news.items.iter().take(3) {
            news_card(ui, &p, item, false);
        }
        if ui.link(t("dashboard.all_news")).clicked() {
            open_all = true;
        }
    });
    if open_all {
        ctx.navigate(Route::Companion, Some(Focus::News));
    }
}

fn events_card(ui: &mut Ui, ctx: &mut AppContext) {
    let p = ctx.palette;
    let today = chrono::Local::now().date_naive();
    let catalog = ctx.catalog.clone();
    let mut open = false;
    widgets::titled_card(ui, &p, "📅", t("dashboard.events"), |ui| {
        ui.set_min_width(ui.available_width());
        let events = catalog.current_and_upcoming_events(today);
        if events.is_empty() {
            ui.label(RichText::new(t("events.none")).color(p.text_weak));
        }
        for e in events.iter().take(3) {
            ui.horizontal_wrapped(|ui| {
                let status = if e.is_active(today) {
                    t("events.active").to_owned()
                } else {
                    tf("events.in_days", (e.starts_on - today).num_days())
                };
                ui.label(RichText::new(&e.title).color(p.text));
                ui.label(RichText::new(status).small().color(p.accent));
            });
        }
        if ui.link(t("common.see_all")).clicked() {
            open = true;
        }
    });
    if open {
        ctx.navigate(Route::Companion, Some(Focus::Events));
    }
}

fn patch_card(ui: &mut Ui, ctx: &mut AppContext) {
    let p = ctx.palette;
    let catalog = ctx.catalog.clone();
    let mut open = false;
    widgets::titled_card(ui, &p, "📝", t("dashboard.latest_update"), |ui| {
        ui.set_min_width(ui.available_width());
        match catalog.latest_patch() {
            Some(n) => {
                ui.label(
                    RichText::new(format!("{} — {}", n.version, n.date.format("%d.%m.%Y")))
                        .strong()
                        .color(p.text),
                );
                for h in n.highlights.iter().take(3) {
                    ui.label(RichText::new(format!("• {h}")).color(p.text_weak));
                }
            }
            None => {
                ui.label(RichText::new(t("common.no_data")).color(p.text_weak));
            }
        }
        if ui.link(t("common.see_all")).clicked() {
            open = true;
        }
    });
    if open {
        ctx.navigate(Route::Companion, Some(Focus::PatchNotes));
    }
}

fn friends_card(ui: &mut Ui, ctx: &mut AppContext) {
    let p = ctx.palette;
    let mut open = false;
    widgets::titled_card(ui, &p, "👥", t("dashboard.friends"), |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new(t("social.offline_short")).color(p.text_weak));
        if ui.link(t("dashboard.open_social")).clicked() {
            open = true;
        }
    });
    if open {
        ctx.navigate(Route::Social, None);
    }
}
