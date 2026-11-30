//! Application shell: window layout, navigation and page orchestration.

pub mod context;
pub mod route;
pub mod task;
pub mod toast;

use std::sync::Arc;

use egui::{Frame, Margin, RichText, Ui};

pub use context::AppContext;
pub use route::Route;

use crate::config::{AppConfig, AppPaths};
use crate::database::Database;
use crate::i18n::{self, t};
use crate::models::Catalog;
use crate::modules::{
    aim_trainer::AimTrainerPage, companion::CompanionPage, dashboard::DashboardAction,
    dashboard::DashboardPage, profile::ProfilePage, search::GlobalSearch, settings::SettingsPage,
    social::SocialPage, stats::StatsPage,
};
use crate::network::HttpClient;
use crate::theme::Palette;
use crate::ui::anim::Transition;
use crate::ui::widgets;

/// Everything assembled by `main` before the window opens.
pub struct Bootstrap {
    pub runtime: tokio::runtime::Handle,
    pub db: Database,
    pub ephemeral_db: bool,
    pub http: HttpClient,
    pub catalog: Catalog,
    pub catalog_warnings: Vec<String>,
    pub paths: AppPaths,
    pub config: AppConfig,
    /// Message shown once at start-up (e.g. config was corrupt).
    pub startup_notice: Option<String>,
    /// Page to open first (`--page`), defaults to the dashboard.
    pub start_route: Option<Route>,
}

/// The eframe application.
pub struct NexusApp {
    ctx: AppContext,
    route: Route,
    transition: Transition,
    search: GlobalSearch,
    dashboard: DashboardPage,
    companion: CompanionPage,
    aim: AimTrainerPage,
    social: SocialPage,
    stats: StatsPage,
    profile: ProfilePage,
    settings: SettingsPage,
}

impl NexusApp {
    pub fn new(cc: &eframe::CreationContext<'_>, boot: Bootstrap) -> Self {
        i18n::set_language(boot.config.language);
        let palette = Palette::new(boot.config.theme, boot.config.accent);
        crate::theme::apply(&cc.egui_ctx, &palette);
        cc.egui_ctx.set_zoom_factor(boot.config.ui_scale);

        let mut ctx = AppContext {
            spawner: task::Spawner::new(boot.runtime, cc.egui_ctx.clone()),
            db: boot.db,
            http: boot.http,
            catalog: Arc::new(boot.catalog),
            paths: boot.paths,
            config: boot.config,
            palette,
            toasts: toast::Toasts::default(),
            images: crate::ui::image_cache::ImageCache::default(),
            news: crate::modules::companion::news::NewsFeed::default(),
            revisions: context::Revisions::default(),
            navigate_to: None,
            ephemeral_db: boot.ephemeral_db,
            catalog_warnings: boot.catalog_warnings,
        };
        if ctx.ephemeral_db {
            ctx.toasts.error(t("error.db_fallback"));
        }
        if let Some(notice) = boot.startup_notice {
            ctx.toasts.error(notice);
        }
        Self {
            ctx,
            route: boot.start_route.unwrap_or_default(),
            transition: Transition::new(0.0, 0.28),
            search: GlobalSearch::default(),
            dashboard: DashboardPage::default(),
            companion: CompanionPage::default(),
            aim: AimTrainerPage::default(),
            social: SocialPage::default(),
            stats: StatsPage::default(),
            profile: ProfilePage::default(),
            settings: SettingsPage::default(),
        }
    }

    fn go(&mut self, route: Route, now: f64) {
        if route != self.route {
            self.route = route;
            self.transition.restart(now);
        }
    }

    fn handle_shortcuts(&mut self, ui: &Ui) {
        if self.aim.is_playing() {
            return;
        }
        let pressed = ui.input_mut(|i| {
            let keys = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
            ];
            keys.iter()
                .position(|k| i.consume_key(egui::Modifiers::COMMAND, *k))
        });
        if let Some(route) = pressed.and_then(|n| Route::from_shortcut(n + 1)) {
            let now = ui.input(|i| i.time);
            self.go(route, now);
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let p = self.ctx.palette;
        let animate = self.ctx.config.animations;
        egui::Panel::left("sidebar")
            .exact_size(216.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(p.surface_alt)
                    .inner_margin(Margin::symmetric(12, 16))
                    .stroke(egui::Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("🐺").size(26.0));
                    ui.vertical(|ui| {
                        ui.label(RichText::new("WolfTeam").strong().size(16.0).color(p.text));
                        ui.label(RichText::new("NEXUS").strong().size(12.0).color(p.accent));
                    });
                });
                ui.add_space(18.0);
                let now = ui.input(|i| i.time);
                let mut target = None;
                for (i, route) in Route::ALL.into_iter().enumerate() {
                    if route == Route::Profile {
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                    }
                    let resp = widgets::nav_item(
                        ui,
                        &p,
                        route.icon(),
                        t(route.i18n_key()),
                        self.route == route,
                        animate,
                    )
                    .on_hover_text(format!("Ctrl+{}", i + 1));
                    if resp.clicked() {
                        target = Some(route);
                    }
                }
                if let Some(r) = target {
                    self.go(r, now);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(
                        RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .small()
                            .color(p.text_weak),
                    );
                    if self.ctx.news.is_loading() {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(t("news.loading")).small().color(p.text_weak));
                        });
                    }
                });
            });
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        let p = self.ctx.palette;
        egui::Panel::top("top_bar")
            .exact_size(52.0)
            .frame(
                Frame::new()
                    .fill(p.background)
                    .inner_margin(Margin::symmetric(20, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}  {}",
                            self.route.icon(),
                            t(self.route.i18n_key())
                        ))
                        .color(p.text_weak),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.search.ui(ui, &mut self.ctx);
                    });
                });
            });
    }
}

impl eframe::App for NexusApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Background results that are not owned by a page.
        if self.ctx.news.poll() {
            self.ctx.revisions.news += 1;
        }
        self.handle_shortcuts(ui);

        let playing = self.aim.is_playing() && self.route == Route::AimTrainer;
        if !playing {
            self.sidebar(ui);
            self.top_bar(ui);
        }

        let p = self.ctx.palette;
        let animate = self.ctx.config.animations && !playing;
        let route = self.route;
        egui::CentralPanel::default_margins()
            .frame(
                Frame::new()
                    .fill(p.background)
                    .inner_margin(Margin::symmetric(20, 12)),
            )
            .show(ui, |ui| {
                self.transition.apply(ui, animate);
                match route {
                    Route::Dashboard => {
                        if let Some(DashboardAction::AddMatch) =
                            self.dashboard.ui(ui, &mut self.ctx)
                        {
                            self.stats.open_add_match();
                            self.ctx.navigate(Route::Stats, None);
                        }
                    }
                    Route::Companion => self.companion.ui(ui, &mut self.ctx),
                    Route::AimTrainer => self.aim.ui(ui, &mut self.ctx),
                    Route::Social => self.social.ui(ui, &mut self.ctx),
                    Route::Stats => self.stats.ui(ui, &mut self.ctx),
                    Route::Profile => self.profile.ui(ui, &mut self.ctx),
                    Route::Settings => self.settings.ui(ui, &mut self.ctx),
                }
            });

        if let Some((route, focus)) = self.ctx.navigate_to.take() {
            if let Some(focus) = &focus {
                self.companion.focus(focus);
                self.social.focus(focus);
            }
            let now = ui.input(|i| i.time);
            self.go(route, now);
        }

        let animate_toasts = self.ctx.config.animations;
        self.ctx.toasts.show(ui.ctx(), &p, animate_toasts);
    }
}
