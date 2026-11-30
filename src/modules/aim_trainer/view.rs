//! Aim trainer UI: mode selection, the arena and results.

use chrono::Utc;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, vec2};

use super::engine::{AimSession, ClickOutcome, ModeConfig, Phase, ReactionState};
use super::progress;
use crate::app::AppContext;
use crate::app::task::{Pending, take_result};
use crate::i18n::{t, tf};
use crate::models::{AimModeKind, AimSessionRecord};
use crate::theme::Palette;
use crate::ui::{charts, widgets};
use crate::utils::format;

/// Short-lived visual feedback at a click position.
#[derive(Debug, Clone, Copy)]
struct Effect {
    pos: Pos2,
    born: f64,
    hit: bool,
}

enum Screen {
    Menu,
    Playing {
        session: Box<AimSession>,
        effects: Vec<Effect>,
    },
    Results {
        record: AimSessionRecord,
        new_record: bool,
    },
}

/// State of the aim trainer page.
pub struct AimTrainerPage {
    screen: Screen,
    selected: AimModeKind,
    custom: ModeConfig,
    chart_days: i64,
    sessions: Vec<AimSessionRecord>,
    loaded_rev: Option<u64>,
    load_task: Option<Pending<anyhow::Result<Vec<AimSessionRecord>>>>,
    save_task: Option<Pending<anyhow::Result<i64>>>,
}

impl Default for AimTrainerPage {
    fn default() -> Self {
        Self {
            screen: Screen::Menu,
            selected: AimModeKind::Flick,
            custom: ModeConfig::preset(AimModeKind::Custom),
            chart_days: 7,
            sessions: Vec::new(),
            loaded_rev: None,
            load_task: None,
            save_task: None,
        }
    }
}

impl AimTrainerPage {
    /// `true` while a drill is running (the shell hides chrome / disables
    /// page transitions to keep input latency minimal).
    pub fn is_playing(&self) -> bool {
        matches!(self.screen, Screen::Playing { .. })
    }

    fn sync(&mut self, ctx: &mut AppContext) {
        if self.loaded_rev != Some(ctx.revisions.aim) && self.load_task.is_none() {
            self.loaded_rev = Some(ctx.revisions.aim);
            let repo = ctx.db.aim();
            self.load_task = Some(ctx.spawner.spawn(async move { Ok(repo.list_all().await?) }));
        }
        match take_result(&mut self.load_task) {
            Some(Ok(s)) => self.sessions = s,
            Some(Err(e)) => {
                tracing::error!("loading aim sessions failed: {e:#}");
                ctx.toasts.error(t("error.load_failed"));
            }
            None => {}
        }
        match take_result(&mut self.save_task) {
            Some(Ok(_)) => ctx.revisions.aim += 1,
            Some(Err(e)) => {
                tracing::error!("saving aim session failed: {e:#}");
                ctx.toasts.error(t("error.save_failed"));
            }
            None => {}
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        self.sync(ctx);
        let p = ctx.palette;
        let mut next: Option<Screen> = None;
        let custom = self.custom;
        match &mut self.screen {
            Screen::Menu => {
                if let Some(config) = self.menu(ui, &p) {
                    let now = ui.input(|i| i.time);
                    let seed = Utc::now().timestamp_micros() as u64;
                    let arena = ui.available_size();
                    next = Some(Screen::Playing {
                        session: Box::new(AimSession::new(config, seed, now, arena)),
                        effects: Vec::new(),
                    });
                }
            }
            Screen::Playing { session, effects } => {
                let abort = play(ui, &p, session, effects);
                let now = ui.input(|i| i.time);
                if abort {
                    next = Some(Screen::Menu);
                } else if session.is_finished() {
                    let record = session.to_record(now, Utc::now());
                    let new_record =
                        progress::is_new_record(&self.sessions, record.mode, record.score)
                            && record.score > 0;
                    if session.hits > 0 {
                        let repo = ctx.db.aim();
                        let to_save = record.clone();
                        self.save_task = Some(
                            ctx.spawner
                                .spawn(async move { Ok(repo.insert(&to_save).await?) }),
                        );
                        if new_record {
                            ctx.toasts.success(t("aim.new_record"));
                        }
                    }
                    next = Some(Screen::Results { record, new_record });
                }
            }
            Screen::Results { record, new_record } => {
                if let Some(again) = results(ui, &p, record, *new_record) {
                    next = Some(if again {
                        let now = ui.input(|i| i.time);
                        let config = config_for(record.mode, custom);
                        Screen::Playing {
                            session: Box::new(AimSession::new(
                                config,
                                Utc::now().timestamp_micros() as u64,
                                now,
                                ui.available_size(),
                            )),
                            effects: Vec::new(),
                        }
                    } else {
                        Screen::Menu
                    });
                }
            }
        }
        if let Some(screen) = next {
            self.screen = screen;
        }
    }

    fn config_for(&self, mode: AimModeKind) -> ModeConfig {
        config_for(mode, self.custom)
    }

    /// Mode picker. Returns a config when the user starts a drill.
    fn menu(&mut self, ui: &mut Ui, p: &Palette) -> Option<ModeConfig> {
        let mut start = None;
        widgets::page_header(ui, p, t("nav.aim_trainer"), t("aim.subtitle"));
        egui::ScrollArea::vertical()
            .id_salt("aim_menu")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width();
                let cols = ((width / 240.0).floor() as usize).clamp(1, 4);
                egui::Grid::new("aim_modes")
                    .num_columns(cols)
                    .spacing([10.0, 10.0])
                    .show(ui, |ui| {
                        for (i, mode) in AimModeKind::ALL.into_iter().enumerate() {
                            let card_w = (width - 10.0 * (cols as f32 - 1.0)) / cols as f32 - 30.0;
                            let selected = self.selected == mode;
                            let pr =
                                progress::personal_record(&self.sessions, mode).map(|r| r.score);
                            let resp = mode_card(ui, p, mode, selected, pr, card_w);
                            if resp.clicked() {
                                self.selected = mode;
                            }
                            if resp.double_clicked() {
                                start = Some(self.config_for(mode));
                            }
                            if (i + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
                ui.add_space(8.0);

                if self.selected == AimModeKind::Custom {
                    widgets::titled_card(ui, p, "🛠", t("aim.custom_settings"), |ui| {
                        ui.set_min_width(ui.available_width());
                        custom_settings(ui, &mut self.custom);
                    });
                    ui.add_space(6.0);
                }

                ui.horizontal(|ui| {
                    if widgets::primary_button(
                        ui,
                        p,
                        &format!("▶ {}", tf("aim.start", t(self.selected.i18n_key()))),
                    )
                    .clicked()
                    {
                        start = Some(self.config_for(self.selected));
                    }
                    ui.label(
                        RichText::new(t("aim.controls_hint"))
                            .small()
                            .color(p.text_weak),
                    );
                });
                ui.add_space(8.0);

                ui.columns(2, |cols| {
                    widgets::titled_card(&mut cols[0], p, "📈", t("aim.progress"), |ui| {
                        ui.horizontal(|ui| {
                            if widgets::chip(ui, p, t("period.week"), self.chart_days == 7)
                                .clicked()
                            {
                                self.chart_days = 7;
                            }
                            if widgets::chip(ui, p, t("period.month"), self.chart_days == 30)
                                .clicked()
                            {
                                self.chart_days = 30;
                            }
                        });
                        let pts = progress::daily_average(
                            &self.sessions,
                            self.selected,
                            self.chart_days,
                            Utc::now(),
                        );
                        if pts.is_empty() {
                            ui.label(RichText::new(t("aim.no_sessions")).color(p.text_weak));
                        } else {
                            let labels: Vec<String> = pts
                                .iter()
                                .map(|(d, _, _)| d.format("%d.%m").to_string())
                                .collect();
                            charts::line_chart(
                                ui,
                                p,
                                "aim_progress",
                                170.0,
                                vec![charts::Series {
                                    name: t("aim.avg_score"),
                                    points: pts
                                        .iter()
                                        .enumerate()
                                        .map(|(i, (_, v, _))| [i as f64, *v])
                                        .collect(),
                                }],
                                &labels,
                            );
                        }
                    });
                    widgets::titled_card(&mut cols[1], p, "🏆", t("aim.best_scores"), |ui| {
                        let top = progress::top_scores(&self.sessions, self.selected, 5);
                        if top.is_empty() {
                            ui.label(RichText::new(t("aim.no_sessions")).color(p.text_weak));
                        }
                        egui::Grid::new("aim_top")
                            .num_columns(4)
                            .striped(true)
                            .show(ui, |ui| {
                                for (i, s) in top.iter().enumerate() {
                                    ui.label(
                                        RichText::new(format!("#{}", i + 1))
                                            .color(p.accent)
                                            .strong(),
                                    );
                                    ui.label(RichText::new(s.score.to_string()).strong());
                                    ui.label(format::percent(s.accuracy));
                                    ui.label(
                                        RichText::new(format::local_date(s.played_at))
                                            .color(p.text_weak),
                                    );
                                    ui.end_row();
                                }
                            });
                    });
                });
            });
        start
    }
}

fn config_for(mode: AimModeKind, custom: ModeConfig) -> ModeConfig {
    if mode == AimModeKind::Custom {
        custom
    } else {
        ModeConfig::preset(mode)
    }
}

fn mode_card(
    ui: &mut Ui,
    p: &Palette,
    mode: AimModeKind,
    selected: bool,
    record: Option<u32>,
    width: f32,
) -> egui::Response {
    let icon = match mode {
        AimModeKind::Reaction => "⚡",
        AimModeKind::Flick => "↗",
        AimModeKind::Tracking => "〰",
        AimModeKind::Precision => "🔍",
        AimModeKind::Speed => "⏱",
        AimModeKind::Endless => "∞",
        AimModeKind::Custom => "🛠",
    };
    let size = vec2(width.max(150.0), 104.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let lifted = rect.translate(vec2(0.0, -2.0 * hover));
        painter.rect_filled(
            lifted,
            10.0,
            widgets::lerp_color(p.surface, p.surface_hover, hover),
        );
        let stroke = if selected {
            Stroke::new(1.5, p.accent)
        } else {
            Stroke::new(
                1.0,
                widgets::lerp_color(p.border, p.accent.gamma_multiply(0.6), hover),
            )
        };
        painter.rect_stroke(lifted, 10.0, stroke, egui::StrokeKind::Inside);
        painter.text(
            lifted.left_top() + vec2(14.0, 14.0),
            Align2::LEFT_TOP,
            icon,
            FontId::proportional(22.0),
            p.accent,
        );
        painter.text(
            lifted.left_top() + vec2(46.0, 16.0),
            Align2::LEFT_TOP,
            t(mode.i18n_key()),
            FontId::proportional(15.0),
            p.text,
        );
        let galley = painter.layout(
            t(mode.description_key()).to_owned(),
            FontId::proportional(11.5),
            p.text_weak,
            lifted.width() - 28.0,
        );
        painter.galley(lifted.left_top() + vec2(14.0, 46.0), galley, p.text_weak);
        let pr = record.map_or_else(|| "—".to_owned(), |s| s.to_string());
        painter.text(
            lifted.right_top() + vec2(-12.0, 16.0),
            Align2::RIGHT_TOP,
            format!("PR {pr}"),
            FontId::monospace(11.0),
            if record.is_some() {
                p.accent
            } else {
                p.text_weak
            },
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn custom_settings(ui: &mut Ui, cfg: &mut ModeConfig) {
    egui::Grid::new("custom_cfg")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label(t("aim.cfg.radius"));
            let mut radius_pct = cfg.radius * 100.0;
            ui.add(egui::Slider::new(&mut radius_pct, 1.0..=10.0).suffix(" %"));
            cfg.radius = radius_pct / 100.0;
            ui.end_row();

            ui.label(t("aim.cfg.duration"));
            let mut d = cfg.duration.unwrap_or(45.0);
            ui.add(egui::Slider::new(&mut d, 10.0..=180.0).suffix(" s"));
            cfg.duration = Some(d);
            ui.end_row();

            ui.label(t("aim.cfg.lifetime"));
            let mut has_life = cfg.lifetime.is_some();
            ui.horizontal(|ui| {
                ui.checkbox(&mut has_life, "");
                let mut l = cfg.lifetime.unwrap_or(2.0);
                ui.add_enabled(has_life, egui::Slider::new(&mut l, 0.4..=6.0).suffix(" s"));
                cfg.lifetime = has_life.then_some(l);
            });
            ui.end_row();

            ui.label(t("aim.cfg.simultaneous"));
            ui.add(egui::Slider::new(&mut cfg.simultaneous, 1..=6));
            ui.end_row();

            ui.label(t("aim.cfg.speed"));
            ui.add(egui::Slider::new(&mut cfg.speed, 0.0..=1.0));
            ui.end_row();

            ui.label(t("aim.cfg.shrink"));
            let mut shrink = cfg.min_radius.is_some();
            ui.checkbox(&mut shrink, "");
            cfg.min_radius = shrink.then_some(cfg.radius * 0.4);
            ui.end_row();
        });
    *cfg = cfg.sanitized();
}

/// Runs one frame of a drill. Returns `true` when the user aborts.
fn play(ui: &mut Ui, p: &Palette, session: &mut AimSession, effects: &mut Vec<Effect>) -> bool {
    let now = ui.input(|i| i.time);
    let mut abort = ui.input(|i| i.key_pressed(egui::Key::Escape));

    // HUD
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t(session.config.kind.i18n_key()))
                .strong()
                .size(16.0)
                .color(p.text),
        );
        ui.separator();
        hud(ui, p, t("aim.score"), &session.score.to_string());
        hud(ui, p, t("aim.combo"), &format!("x{}", session.combo));
        hud(
            ui,
            p,
            t("aim.accuracy"),
            &format::percent(session.accuracy()),
        );
        if let Some(rem) = session.remaining(now) {
            hud(ui, p, t("aim.time"), &format!("{rem:.1}s"));
        }
        if let Some(goal) = session.config.hit_goal {
            hud(
                ui,
                p,
                t("aim.targets_left"),
                &goal.saturating_sub(session.hits).to_string(),
            );
        }
        if let Some(lives) = session.lives_left {
            hud(ui, p, t("aim.lives"), &"❤".repeat(lives as usize));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(format!("✖ {} (Esc)", t("aim.abort"))).clicked() {
                abort = true;
            }
        });
    });

    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
    let painter = ui.painter_at(rect);
    session.set_arena(rect.size());

    let hover = ui.input(|i| i.pointer.hover_pos());
    let to_arena = |pos: Pos2| (pos - rect.min).to_pos2();
    let cursor = hover.filter(|pos| rect.contains(*pos)).map(to_arena);

    // Use "pressed" rather than "clicked" for lower perceived latency.
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    if pressed && let Some(pos) = hover.filter(|pos| rect.contains(*pos)) {
        let outcome = session.click(now, to_arena(pos));
        match outcome {
            ClickOutcome::Hit { .. } => effects.push(Effect {
                pos,
                born: now,
                hit: true,
            }),
            ClickOutcome::Miss | ClickOutcome::FalseStart => effects.push(Effect {
                pos,
                born: now,
                hit: false,
            }),
            ClickOutcome::Ignored => {}
        }
    }
    session.update(now, cursor);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }

    // Arena background
    painter.rect_filled(rect, 10.0, p.surface_alt);
    painter.rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );

    match session.phase() {
        Phase::Countdown { ends_at } => {
            let n = (ends_at - now).ceil().max(1.0) as u32;
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                n.to_string(),
                FontId::proportional(96.0),
                p.accent,
            );
            painter.text(
                rect.center() + vec2(0.0, 70.0),
                Align2::CENTER_CENTER,
                t(session.config.kind.description_key()),
                FontId::proportional(14.0),
                p.text_weak,
            );
        }
        Phase::Running if session.config.kind == AimModeKind::Reaction => {
            draw_reaction(&painter, p, rect, session.reaction_state());
        }
        Phase::Running | Phase::Finished => {
            for target in session.targets() {
                draw_target(&painter, p, rect.min + target.pos.to_vec2(), target.radius);
            }
        }
    }

    // Click feedback
    effects.retain(|e| now - e.born < 0.35);
    for e in effects.iter() {
        let k = ((now - e.born) / 0.35) as f32;
        let color = if e.hit { p.accent } else { p.danger };
        painter.circle_stroke(
            e.pos,
            6.0 + 18.0 * k,
            Stroke::new(2.0, color.gamma_multiply(1.0 - k)),
        );
    }

    ui.ctx().request_repaint();
    abort
}

fn hud(ui: &mut Ui, p: &Palette, label: &str, value: &str) {
    ui.label(RichText::new(label).small().color(p.text_weak));
    ui.label(RichText::new(value).strong().monospace().color(p.text));
    ui.add_space(6.0);
}

fn draw_target(painter: &egui::Painter, p: &Palette, center: Pos2, radius: f32) {
    painter.circle_filled(center, radius, p.accent);
    painter.circle_filled(center, radius * 0.68, Color32::WHITE);
    painter.circle_filled(center, radius * 0.38, p.danger);
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(1.0, Color32::from_black_alpha(90)),
    );
}

fn draw_reaction(painter: &egui::Painter, p: &Palette, rect: Rect, state: ReactionState) {
    let (fill, text, sub) = match state {
        ReactionState::Waiting { .. } => (
            p.surface,
            t("aim.reaction.wait"),
            t("aim.reaction.wait_sub"),
        ),
        ReactionState::Go { .. } => (p.accent, t("aim.reaction.go"), ""),
        ReactionState::FalseStart { .. } => (
            p.danger.gamma_multiply(0.6),
            t("aim.reaction.early"),
            t("aim.reaction.early_sub"),
        ),
    };
    painter.rect_filled(rect.shrink(1.0), 10.0, fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(48.0),
        Color32::WHITE,
    );
    if !sub.is_empty() {
        painter.text(
            rect.center() + vec2(0.0, 48.0),
            Align2::CENTER_CENTER,
            sub,
            FontId::proportional(15.0),
            p.text_weak,
        );
    }
}

/// Results screen. Returns `Some(true)` to replay, `Some(false)` for menu.
fn results(ui: &mut Ui, p: &Palette, r: &AimSessionRecord, new_record: bool) -> Option<bool> {
    let mut choice = None;
    ui.add_space(24.0);
    ui.vertical_centered(|ui| {
        ui.set_max_width(560.0);
        widgets::card(ui, p, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(t(r.mode.i18n_key())).color(p.text_weak));
                ui.label(
                    RichText::new(r.score.to_string())
                        .size(56.0)
                        .strong()
                        .color(p.accent),
                );
                if new_record {
                    widgets::badge(
                        ui,
                        &format!("🏆 {}", t("aim.new_record")),
                        Color32::WHITE,
                        p.accent,
                    );
                }
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 26.0;
                widgets::stat_tile(ui, p, t("aim.hits"), &r.hits.to_string(), None);
                widgets::stat_tile(
                    ui,
                    p,
                    t("aim.misses"),
                    &r.misses.to_string(),
                    Some(p.danger),
                );
                widgets::stat_tile(ui, p, t("aim.accuracy"), &format::percent(r.accuracy), None);
                if r.avg_reaction_ms > 0.0 {
                    widgets::stat_tile(
                        ui,
                        p,
                        t("aim.avg_reaction"),
                        &format!("{:.0} ms", r.avg_reaction_ms),
                        None,
                    );
                }
                widgets::stat_tile(
                    ui,
                    p,
                    t("aim.best_combo"),
                    &format!("x{}", r.best_combo),
                    None,
                );
                widgets::stat_tile(
                    ui,
                    p,
                    t("aim.duration"),
                    &format!("{:.1}s", r.duration_secs),
                    None,
                );
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, p, &format!("⟳ {}", t("aim.play_again"))).clicked()
                {
                    choice = Some(true);
                }
                if ui.button(t("aim.back_to_menu")).clicked() {
                    choice = Some(false);
                }
            });
        });
    });
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        choice = Some(true);
    }
    choice
}
