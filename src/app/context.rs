//! The composition root: every dependency a page may need, in one place.
//!
//! Pages receive `&mut AppContext` and never construct infrastructure
//! themselves. Swapping an implementation (e.g. a different HTTP client or a
//! test database) therefore only touches [`AppContext::new`].

use std::sync::Arc;

use super::route::Route;
use super::task::Spawner;
use super::toast::Toasts;
use crate::config::{AppConfig, AppPaths};
use crate::database::Database;
use crate::models::Catalog;
use crate::network::HttpClient;
use crate::theme::Palette;
use crate::ui::image_cache::ImageCache;

/// Monotonic counters bumped whenever a data set changes. Pages cache the
/// revision they loaded and reload when it moves — a tiny, explicit
/// alternative to an event bus.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Revisions {
    pub matches: u64,
    pub aim: u64,
    pub goals: u64,
    pub profile: u64,
    pub guides: u64,
    pub favorites: u64,
    pub news: u64,
}

impl Revisions {
    /// Marks everything as changed (after an import).
    pub fn bump_all(&mut self) {
        self.matches += 1;
        self.aim += 1;
        self.goals += 1;
        self.profile += 1;
        self.guides += 1;
        self.favorites += 1;
        self.news += 1;
    }
}

/// Something in the catalog a page can be asked to focus on (from search or
/// a dashboard link).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focus {
    Weapon(String),
    Map(String),
    Wolf(String),
    Character(String),
    Mode(String),
    GameGuide(String),
    Events,
    PatchNotes,
    News,
    Guide(i64),
}

/// Shared application state and services.
pub struct AppContext {
    pub spawner: Spawner,
    pub db: Database,
    pub http: HttpClient,
    pub catalog: Arc<Catalog>,
    pub paths: AppPaths,
    pub config: AppConfig,
    pub palette: Palette,
    pub toasts: Toasts,
    pub images: ImageCache,
    pub news: crate::modules::companion::news::NewsFeed,
    pub revisions: Revisions,
    /// Set by pages to request navigation; consumed by the shell.
    pub navigate_to: Option<(Route, Option<Focus>)>,
    /// `true` when the database could not be opened and an in-memory
    /// fallback is in use.
    pub ephemeral_db: bool,
    /// Catalog loading warnings, shown once in the companion.
    pub catalog_warnings: Vec<String>,
}

impl AppContext {
    /// Requests navigation to `route`, optionally focusing an item.
    pub fn navigate(&mut self, route: Route, focus: Option<Focus>) {
        self.navigate_to = Some((route, focus));
    }

    /// Persists the config, reporting failures as a toast.
    pub fn save_config(&mut self) {
        if let Err(e) = self.config.save(&self.paths.config_file) {
            tracing::error!("saving config failed: {e}");
            self.toasts.error(crate::i18n::t("settings.save_failed"));
        }
    }
}
