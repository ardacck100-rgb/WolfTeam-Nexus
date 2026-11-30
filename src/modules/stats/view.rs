//! Stats page UI.

use chrono::Utc;
use egui::{RichText, ScrollArea, Ui};

use super::calc::{self, Bucket, Period, StatsSummary};
use super::form::{Field, FieldErrors, MatchForm};
use crate::app::AppContext;
use crate::app::task::{Pending, take_result};
use crate::i18n::{t, tf};
use crate::models::{Goal, GoalKind, MatchOutcome, MatchRecord};
use crate::theme::Palette;
use crate::ui::{charts, widgets};
use crate::utils::{format, validation};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Overview,
    AddMatch,
    History,
    Goals,
}

impl Tab {
    const ALL: [Self; 4] = [Self::Overview, Self::AddMatch, Self::History, Self::Goals];
    const fn i18n_key(self) -> &'static str {
        match self {
            Self::Overview => "stats.tab.overview",
            Self::AddMatch => "stats.tab.add",
            Self::History => "stats.tab.history",
            Self::Goals => "stats.tab.goals",
        }
    }
}

const PAGE_SIZE: usize = 15;

type Loaded = (Vec<MatchRecord>, Vec<Goal>);

/// State of the stats page.
#[derive(Default)]
pub struct StatsPage {
    tab: Tab,
    period: Period,
    bucket: Bucket,
    matches: Vec<MatchRecord>,
    goals: Vec<Goal>,
    loaded_rev: Option<(u64, u64)>,
    load_task: Option<Pending<anyhow::Result<Loaded>>>,
    form: MatchForm,
    form_errors: FieldErrors,
    saving: Option<Pending<anyhow::Result<i64>>>,
    page: usize,
    confirm_delete: Option<i64>,
    goal_kind: Option<GoalKind>,
    goal_target: String,
    goal_error: Option<&'static str>,
    /// In-flight writes (deletes, goal inserts). Data is reloaded once each
    /// completes, so the UI never reads a stale snapshot.
    writes: Vec<Pending<anyhow::Result<()>>>,
}

impl StatsPage {
    /// Opens the "add match" tab directly (dashboard quick action).
    pub fn open_add_match(&mut self) {
        self.tab = Tab::AddMatch;
    }

    fn sync(&mut self, ctx: &mut AppContext) {
        let mut finished = false;
        self.writes.retain_mut(|w| match w.poll() {
            crate::app::task::Poll::Waiting => true,
            crate::app::task::Poll::Ready(result) => {
                if let Err(e) = result {
                    tracing::error!("stats write failed: {e:#}");
                    ctx.toasts.error(t("error.save_failed"));
                }
                finished = true;
                false
            }
            crate::app::task::Poll::Lost => {
                finished = true;
                false
            }
        });
        if finished {
            ctx.revisions.matches += 1;
            ctx.revisions.goals += 1;
        }
        let rev = (ctx.revisions.matches, ctx.revisions.goals);
        if self.loaded_rev != Some(rev) && self.load_task.is_none() {
            self.loaded_rev = Some(rev);
            let db = ctx.db.clone();
            self.load_task = Some(ctx.spawner.spawn(async move {
                Ok((db.matches().list_all().await?, db.goals().list_all().await?))
            }));
        }
        match take_result(&mut self.load_task) {
            Some(Ok((matches, goals))) => {
                self.matches = matches;
                self.goals = goals;
                let pages = self.matches.len().div_ceil(PAGE_SIZE).max(1);
                self.page = self.page.min(pages - 1);
            }
            Some(Err(e)) => {
                tracing::error!("loading stats failed: {e:#}");
                ctx.toasts.error(t("error.load_failed"));
            }
            None => {}
        }
        match take_result(&mut self.saving) {
            Some(Ok(_)) => {
                ctx.revisions.matches += 1;
                ctx.toasts.success(t("stats.match_saved"));
                self.form.reset_keep_context();
            }
            Some(Err(e)) => {
                tracing::error!("saving match failed: {e:#}");
                ctx.toasts.error(t("error.save_failed"));
            }
            None => {}
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        self.sync(ctx);
        let p = ctx.palette;
        widgets::page_header(ui, &p, t("nav.stats"), t("stats.subtitle"));
        ui.horizontal_wrapped(|ui| {
            for tab in Tab::ALL {
                if widgets::chip(ui, &p, t(tab.i18n_key()), self.tab == tab).clicked() {
                    self.tab = tab;
                }
            }
        });
        ui.add_space(6.0);
        ScrollArea::vertical()
            .id_salt("stats_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| match self.tab {
                Tab::Overview => self.overview(ui, &p),
                Tab::AddMatch => self.add_match(ui, ctx),
                Tab::History => self.history(ui, ctx),
                Tab::Goals => self.goals_tab(ui, ctx),
            });
    }

    fn overview(&mut self, ui: &mut Ui, p: &Palette) {
        ui.horizontal_wrapped(|ui| {
            for period in Period::ALL {
                if widgets::chip(ui, p, t(period.i18n_key()), self.period == period).clicked() {
                    self.period = period;
                }
            }
        });
        let filtered = calc::in_period(&self.matches, self.period, Utc::now());
        if filtered.is_empty() {
            widgets::card(ui, p, |ui| {
                ui.set_min_width(ui.available_width());
                widgets::empty_state(ui, p, "📊", t("stats.empty"));
                ui.vertical_centered(|ui| {
                    if widgets::primary_button(ui, p, t("stats.add_first")).clicked() {
                        self.tab = Tab::AddMatch;
                    }
                });
            });
            return;
        }
        let s = calc::summarize(&filtered);
        summary_tiles(ui, p, &s);
        ui.add_space(6.0);

        // Timeline
        widgets::titled_card(ui, p, "📈", t("stats.progress"), |ui| {
            ui.horizontal(|ui| {
                for b in Bucket::ALL {
                    if widgets::chip(ui, p, t(b.i18n_key()), self.bucket == b).clicked() {
                        self.bucket = b;
                    }
                }
            });
            let points = calc::timeline(filtered.iter().copied(), self.bucket, 30);
            let labels: Vec<String> = points.iter().map(|pt| pt.label.clone()).collect();
            charts::line_chart(
                ui,
                p,
                "stats_timeline",
                200.0,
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
                        name: t("stats.headshot_rate_x10"),
                        points: points
                            .iter()
                            .enumerate()
                            .map(|(i, pt)| [i as f64, pt.headshot_rate() * 10.0])
                            .collect(),
                    },
                ],
                &labels,
            );
        });
        ui.add_space(6.0);

        ui.columns(2, |cols| {
            widgets::titled_card(&mut cols[0], p, "🗺", t("stats.kills_by_map"), |ui| {
                let groups = calc::group_by(filtered.iter().copied(), |m| &m.data.map);
                let values: Vec<(String, f64)> = groups
                    .iter()
                    .take(8)
                    .map(|g| (g.name.clone(), g.kills as f64))
                    .collect();
                if values.is_empty() {
                    ui.label(RichText::new(t("common.no_data")).color(p.text_weak));
                } else {
                    charts::bar_chart(ui, p, "kills_by_map", 180.0, t("stats.kills"), &values);
                }
            });
            widgets::titled_card(&mut cols[1], p, "🕸", t("stats.performance"), |ui| {
                let axes: Vec<(String, f32)> = calc::radar_axes(&s)
                    .iter()
                    .map(|(k, v)| (t(k).to_owned(), *v))
                    .collect();
                ui.vertical_centered(|ui| charts::radar_chart(ui, p, &axes, 200.0));
            });
        });
        ui.columns(2, |cols| {
            widgets::titled_card(&mut cols[0], p, "🏆", t("stats.outcomes"), |ui| {
                let slices = vec![
                    (t("outcome.win").to_owned(), s.wins as f64),
                    (t("outcome.lose").to_owned(), s.losses as f64),
                    (t("outcome.draw").to_owned(), s.draws as f64),
                ];
                charts::pie_chart(ui, p, &slices, 120.0);
            });
            widgets::titled_card(&mut cols[1], p, "🎮", t("stats.modes"), |ui| {
                let groups = calc::group_by(filtered.iter().copied(), |m| &m.data.mode);
                let slices: Vec<(String, f64)> = groups
                    .iter()
                    .take(6)
                    .map(|g| (g.name.clone(), g.matches as f64))
                    .collect();
                if slices.is_empty() {
                    ui.label(RichText::new(t("common.no_data")).color(p.text_weak));
                } else {
                    charts::pie_chart(ui, p, &slices, 120.0);
                }
            });
        });
    }

    fn add_match(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        let p = ctx.palette;
        let catalog = ctx.catalog.clone();
        let errors = &self.form_errors;
        let err = |f: Field| errors.iter().find(|(ef, _)| *ef == f).map(|(_, e)| t(e.0));
        let form = &mut self.form;
        let busy = self.saving.is_some();
        let (mut save, mut clear) = (false, false);
        widgets::card(ui, &p, |ui| {
            ui.set_min_width(ui.available_width());
            egui::Grid::new("match_form")
                .num_columns(2)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    let field =
                        |ui: &mut Ui, label: &str, value: &mut String, hint: &str, f: Field| {
                            ui.label(RichText::new(label).color(p.text_weak));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(value)
                                        .hint_text(hint)
                                        .desired_width(160.0),
                                );
                                if let Some(e) = err(f) {
                                    ui.label(RichText::new(e).color(p.danger).small());
                                }
                            });
                            ui.end_row();
                        };
                    field(ui, t("stats.kills"), &mut form.kills, "0", Field::Kills);
                    field(ui, t("stats.deaths"), &mut form.deaths, "0", Field::Deaths);
                    field(
                        ui,
                        t("stats.assists"),
                        &mut form.assists,
                        "0",
                        Field::Assists,
                    );
                    field(
                        ui,
                        t("stats.headshots"),
                        &mut form.headshots,
                        "0",
                        Field::Headshots,
                    );
                    field(
                        ui,
                        t("stats.duration"),
                        &mut form.duration,
                        "12:30",
                        Field::Duration,
                    );
                    field(
                        ui,
                        t("stats.date"),
                        &mut form.date,
                        t("stats.date_hint"),
                        Field::Date,
                    );

                    ui.label(RichText::new(t("stats.outcome")).color(p.text_weak));
                    ui.horizontal(|ui| {
                        for o in MatchOutcome::ALL {
                            if widgets::chip(ui, &p, t(o.i18n_key()), form.outcome == o).clicked() {
                                form.outcome = o;
                            }
                        }
                    });
                    ui.end_row();

                    let weapons: Vec<&str> =
                        catalog.weapons.iter().map(|w| w.name.as_str()).collect();
                    let maps: Vec<&str> = catalog.maps.iter().map(|m| m.name.as_str()).collect();
                    let modes: Vec<&str> = catalog.modes.iter().map(|m| m.name.as_str()).collect();
                    suggest_field(
                        ui,
                        &p,
                        t("stats.weapon"),
                        &mut form.weapon,
                        &weapons,
                        "sug_weapon",
                        err(Field::Weapon),
                    );
                    suggest_field(
                        ui,
                        &p,
                        t("stats.map"),
                        &mut form.map,
                        &maps,
                        "sug_map",
                        err(Field::Map),
                    );
                    suggest_field(
                        ui,
                        &p,
                        t("stats.mode"),
                        &mut form.mode,
                        &modes,
                        "sug_mode",
                        err(Field::Mode),
                    );

                    ui.label(RichText::new(t("stats.notes")).color(p.text_weak));
                    ui.add(
                        egui::TextEdit::multiline(&mut form.notes)
                            .desired_rows(2)
                            .desired_width(320.0),
                    );
                    ui.end_row();
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                save = ui
                    .add_enabled_ui(!busy, |ui| {
                        widgets::primary_button(ui, &p, &format!("💾 {}", t("common.save")))
                    })
                    .inner
                    .clicked();
                if busy {
                    ui.spinner();
                }
                clear = ui.button(t("common.clear")).clicked();
            });
            ui.label(
                RichText::new(t("stats.form_hint"))
                    .small()
                    .color(p.text_weak),
            );
        });
        if save {
            match self.form.validate(Utc::now()) {
                Ok(new_match) => {
                    self.form_errors.clear();
                    let repo = ctx.db.matches();
                    self.saving = Some(
                        ctx.spawner
                            .spawn(async move { Ok(repo.insert(&new_match).await?) }),
                    );
                }
                Err(errs) => self.form_errors = errs,
            }
        }
        if clear {
            self.form = MatchForm::default();
            self.form_errors.clear();
        }
    }

    fn history(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        let p = ctx.palette;
        if self.matches.is_empty() {
            widgets::empty_state(ui, &p, "📋", t("stats.empty"));
            return;
        }
        let pages = self.matches.len().div_ceil(PAGE_SIZE).max(1);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.page > 0, egui::Button::new("◀"))
                .clicked()
            {
                self.page -= 1;
            }
            ui.label(tf("common.page_of", format!("{} / {pages}", self.page + 1)));
            if ui
                .add_enabled(self.page + 1 < pages, egui::Button::new("▶"))
                .clicked()
            {
                self.page += 1;
            }
            ui.label(
                RichText::new(tf("stats.total_matches", self.matches.len())).color(p.text_weak),
            );
        });
        let mut delete: Option<i64> = None;
        widgets::card(ui, &p, |ui| {
            ui.set_min_width(ui.available_width());
            egui::Grid::new("history_grid")
                .num_columns(9)
                .striped(true)
                .spacing([14.0, 6.0])
                .show(ui, |ui| {
                    for h in [
                        "stats.date",
                        "stats.outcome",
                        "K",
                        "D",
                        "A",
                        "HS",
                        "stats.map",
                        "stats.mode",
                        "",
                    ] {
                        let text = if h.contains('.') { t(h) } else { h };
                        ui.label(RichText::new(text).small().strong().color(p.text_weak));
                    }
                    ui.end_row();
                    for m in self
                        .matches
                        .iter()
                        .skip(self.page * PAGE_SIZE)
                        .take(PAGE_SIZE)
                    {
                        let d = &m.data;
                        ui.label(format::local_datetime(d.played_at));
                        let color = match d.outcome {
                            MatchOutcome::Win => p.accent,
                            MatchOutcome::Lose => p.danger,
                            MatchOutcome::Draw => p.text_weak,
                        };
                        ui.label(RichText::new(t(d.outcome.i18n_key())).color(color));
                        ui.label(d.kills.to_string());
                        ui.label(d.deaths.to_string());
                        ui.label(d.assists.to_string());
                        ui.label(d.headshots.to_string());
                        ui.label(format::truncate(&d.map, 18));
                        ui.label(format::truncate(&d.mode, 18));
                        if self.confirm_delete == Some(m.id) {
                            ui.horizontal(|ui| {
                                if widgets::danger_button(ui, &p, t("common.confirm")).clicked() {
                                    delete = Some(m.id);
                                }
                                if ui.button(t("common.cancel")).clicked() {
                                    self.confirm_delete = None;
                                }
                            });
                        } else if ui.button("🗑").on_hover_text(t("common.delete")).clicked() {
                            self.confirm_delete = Some(m.id);
                        }
                        ui.end_row();
                    }
                });
        });
        if let Some(id) = delete {
            self.confirm_delete = None;
            self.matches.retain(|m| m.id != id);
            let repo = ctx.db.matches();
            self.writes.push(ctx.spawner.spawn(async move {
                repo.delete(id).await?;
                Ok(())
            }));
            ctx.toasts.info(t("stats.match_deleted"));
        }
    }

    fn goals_tab(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        let p = ctx.palette;
        let refs: Vec<&MatchRecord> = self.matches.iter().collect();
        let summary = calc::summarize(&refs);

        widgets::titled_card(ui, &p, "➕", t("goals.add"), |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(t("goals.presets")).small().color(p.text_weak));
            ui.horizontal_wrapped(|ui| {
                for (kind, target) in GoalKind::PRESETS {
                    let exists = self
                        .goals
                        .iter()
                        .any(|g| g.kind == kind && (g.target - target).abs() < 1e-9);
                    let label = goal_label(kind, target);
                    if ui.add_enabled(!exists, egui::Button::new(label)).clicked() {
                        self.writes.push(add_goal(ctx, kind, target));
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("goal_kind")
                    .selected_text(
                        self.goal_kind
                            .map_or(t("goals.pick_kind"), |k| t(k.i18n_key())),
                    )
                    .show_ui(ui, |ui| {
                        for k in GoalKind::ALL {
                            ui.selectable_value(&mut self.goal_kind, Some(k), t(k.i18n_key()));
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut self.goal_target)
                        .hint_text(t("goals.target"))
                        .desired_width(90.0),
                );
                if ui.button(t("common.add")).clicked() {
                    match (
                        self.goal_kind,
                        validation::parse_positive_decimal(&self.goal_target, 1_000_000.0),
                    ) {
                        (None, _) => self.goal_error = Some("goals.pick_kind"),
                        (Some(k), Ok(v)) if k.is_percent() && v > 100.0 => {
                            self.goal_error = Some("validation.too_large");
                        }
                        (Some(k), Ok(v)) => {
                            self.writes.push(add_goal(ctx, k, v));
                            self.goal_target.clear();
                            self.goal_error = None;
                        }
                        (_, Err(e)) => self.goal_error = Some(e.0),
                    }
                }
                if let Some(e) = self.goal_error {
                    ui.label(RichText::new(t(e)).color(p.danger).small());
                }
            });
        });
        ui.add_space(6.0);

        if self.goals.is_empty() {
            widgets::empty_state(ui, &p, "🎯", t("goals.empty"));
            return;
        }
        let mut remove = None;
        for g in &self.goals {
            widgets::card(ui, &p, |ui| {
                ui.set_min_width(ui.available_width());
                let progress = calc::goal_progress(g, &summary);
                let current = calc::goal_current(g.kind, &summary);
                ui.horizontal(|ui| {
                    let icon = if progress >= 1.0 { "🏆" } else { "🎯" };
                    ui.label(RichText::new(icon).size(18.0));
                    ui.label(
                        RichText::new(goal_label(g.kind, g.target))
                            .strong()
                            .color(p.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("✖")
                            .on_hover_text(t("common.delete"))
                            .clicked()
                        {
                            remove = Some(g.id);
                        }
                        let cur = if g.kind == GoalKind::KillDeathRatio {
                            format::ratio(current)
                        } else {
                            format!("{current:.0}")
                        };
                        ui.label(RichText::new(tf("goals.current", cur)).color(p.text_weak));
                    });
                });
                widgets::progress(ui, &p, progress as f32);
            });
            ui.add_space(4.0);
        }
        if let Some(id) = remove {
            self.goals.retain(|g| g.id != id);
            let repo = ctx.db.goals();
            self.writes
                .push(ctx.spawner.spawn(async move { Ok(repo.delete(id).await?) }));
        }
    }
}

fn add_goal(ctx: &mut AppContext, kind: GoalKind, target: f64) -> Pending<anyhow::Result<()>> {
    let repo = ctx.db.goals();
    ctx.toasts.success(t("goals.added"));
    ctx.spawner
        .spawn(async move { Ok(repo.insert(kind, target, Utc::now()).await?) })
}

/// Human label for a goal, e.g. "K/D 2.00" or "1000 Kill".
pub fn goal_label(kind: GoalKind, target: f64) -> String {
    match kind {
        GoalKind::KillDeathRatio => format!("{} {}", t(kind.i18n_key()), format::ratio(target)),
        k if k.is_percent() => format!(
            "{} {}",
            t(k.i18n_key()),
            format::percent_int(target / 100.0)
        ),
        k => format!("{target:.0} {}", t(k.i18n_key())),
    }
}

fn summary_tiles(ui: &mut Ui, p: &Palette, s: &StatsSummary) {
    widgets::card(ui, p, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(32.0, 12.0);
            widgets::stat_tile(ui, p, t("stats.kd"), &format::ratio(s.kd), Some(p.accent));
            widgets::stat_tile(
                ui,
                p,
                t("stats.headshot_rate"),
                &format::percent(s.headshot_rate),
                None,
            );
            widgets::stat_tile(
                ui,
                p,
                t("stats.win_rate"),
                &format::percent(s.win_rate),
                None,
            );
            widgets::stat_tile(
                ui,
                p,
                t("stats.avg_kills"),
                &format!("{:.1}", s.avg_kills),
                None,
            );
            widgets::stat_tile(
                ui,
                p,
                t("stats.avg_deaths"),
                &format!("{:.1}", s.avg_deaths),
                Some(p.danger),
            );
            widgets::stat_tile(ui, p, t("stats.matches"), &s.matches.to_string(), None);
            widgets::stat_tile(
                ui,
                p,
                t("stats.play_time"),
                &format::duration(s.total_secs),
                None,
            );
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 32.0;
            let dash = || "—".to_owned();
            widgets::stat_tile(
                ui,
                p,
                t("stats.top_weapon"),
                &s.most_used_weapon
                    .as_ref()
                    .map_or_else(dash, |(n, c)| format!("{n} ({c})")),
                None,
            );
            widgets::stat_tile(
                ui,
                p,
                t("stats.best_map"),
                &s.best_map
                    .as_ref()
                    .map_or_else(dash, |(n, kd)| format!("{n} ({})", format::ratio(*kd))),
                None,
            );
            widgets::stat_tile(
                ui,
                p,
                t("stats.best_mode"),
                &s.best_mode
                    .as_ref()
                    .map_or_else(dash, |(n, wr)| format!("{n} ({})", format::percent(*wr))),
                None,
            );
        });
    });
}

/// Text field with a dropdown of catalog suggestions (free text allowed).
fn suggest_field(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    value: &mut String,
    options: &[&str],
    id: &str,
    error: Option<&str>,
) {
    ui.label(RichText::new(label).color(p.text_weak));
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(value).desired_width(160.0));
        egui::ComboBox::from_id_salt(id)
            .selected_text("")
            .width(24.0)
            .show_ui(ui, |ui| {
                for o in options {
                    if ui.selectable_label(value == o, *o).clicked() {
                        (*o).clone_into(value);
                    }
                }
            });
        if let Some(e) = error {
            ui.label(RichText::new(e).color(p.danger).small());
        }
    });
    ui.end_row();
}
