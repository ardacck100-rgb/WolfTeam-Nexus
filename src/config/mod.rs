//! Application configuration (`config.toml`) and filesystem locations.
//!
//! Configuration is deliberately forgiving: a missing or corrupt file never
//! prevents start-up. Unknown keys are ignored and missing keys fall back to
//! their defaults, so old config files keep working after upgrades.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::theme::{Accent, ThemeKind};

/// Errors raised while reading or writing configuration.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("config I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid config file: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("could not serialise config: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("no home directory could be determined for this user")]
    NoHomeDir,
}

/// User-tunable settings persisted in `config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeKind,
    pub accent: Accent,
    pub language: Language,
    /// UI zoom factor (0.75–1.75).
    pub ui_scale: f32,
    /// Page transitions and hover animations.
    pub animations: bool,
    pub news: NewsConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            accent: Accent::Orange,
            language: Language::Turkish,
            ui_scale: 1.0,
            animations: true,
            news: NewsConfig::default(),
        }
    }
}

/// News fetching settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct NewsConfig {
    /// RSS / Atom feed URLs.
    pub feeds: Vec<String>,
    /// Minimum minutes between automatic refreshes.
    pub refresh_minutes: u32,
}

impl Default for NewsConfig {
    fn default() -> Self {
        Self {
            feeds: vec![
                "https://news.google.com/rss/search?q=WolfTeam&hl=tr&gl=TR&ceid=TR:tr".to_owned(),
            ],
            refresh_minutes: 30,
        }
    }
}

impl AppConfig {
    /// Lower and upper bound of [`AppConfig::ui_scale`].
    pub const SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.75..=1.75;

    /// Clamps values that may have been hand-edited into invalid ranges.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.ui_scale = self
            .ui_scale
            .clamp(*Self::SCALE_RANGE.start(), *Self::SCALE_RANGE.end());
        if !self.ui_scale.is_finite() {
            self.ui_scale = 1.0;
        }
        self.news.refresh_minutes = self.news.refresh_minutes.clamp(5, 24 * 60);
        self.news
            .feeds
            .retain(|f| crate::utils::validation::is_http_url(f));
        self
    }

    /// Loads the config at `path`, falling back to defaults when the file does
    /// not exist. A corrupt file is reported as an error so the caller can
    /// decide whether to warn the user.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(toml::from_str::<Self>(&text)?.sanitized()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(ConfigError::Io {
                path: path.to_owned(),
                source,
            }),
        }
    }

    /// Atomically writes the config to `path` (write to temp file + rename).
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        let text = toml::to_string_pretty(self)?;
        let io_err = |source| ConfigError::Io {
            path: path.to_owned(),
            source,
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io_err)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text).map_err(io_err)?;
        std::fs::rename(&tmp, path).map_err(io_err)
    }
}

/// Platform specific directories used by the application.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_file: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl AppPaths {
    /// Resolves the standard per-user locations
    /// (e.g. `~/.config/wolfteam-nexus` on Linux, `%APPDATA%` on Windows).
    ///
    /// The `WOLFTEAM_NEXUS_HOME` environment variable overrides everything,
    /// which is handy for portable installs and for testing.
    pub fn resolve() -> Result<Self, ConfigError> {
        if let Some(home) = std::env::var_os("WOLFTEAM_NEXUS_HOME") {
            return Ok(Self::portable(Path::new(&home)));
        }
        let dirs = directories::ProjectDirs::from("io.github", "WolfTeam Nexus", "wolfteam-nexus")
            .ok_or(ConfigError::NoHomeDir)?;
        Ok(Self {
            config_file: dirs.config_dir().join("config.toml"),
            data_dir: dirs.data_dir().to_owned(),
            cache_dir: dirs.cache_dir().to_owned(),
        })
    }

    /// All paths below a single root directory.
    pub fn portable(root: &Path) -> Self {
        Self {
            config_file: root.join("config.toml"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
        }
    }

    /// The `SQLite` database file.
    pub fn database_file(&self) -> PathBuf {
        self.data_dir.join("nexus.db")
    }

    /// Directory where community catalog overrides can be dropped.
    pub fn catalog_override_dir(&self) -> PathBuf {
        self.data_dir.join("catalog")
    }

    /// Default directory for exports and backups.
    pub fn export_dir(&self) -> PathBuf {
        self.data_dir.join("exports")
    }

    /// Creates every directory that the application writes into.
    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::create_dir_all(&self.cache_dir)?;
        if let Some(parent) = self.config_file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_through_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("config.toml");
        let cfg = AppConfig {
            ui_scale: 1.25,
            language: Language::English,
            ..AppConfig::default()
        };
        cfg.save(&path).unwrap();
        assert_eq!(AppConfig::load(&path).unwrap(), cfg);
    }

    #[test]
    fn missing_file_yields_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = AppConfig::load(&dir.path().join("nope.toml")).unwrap();
        assert_eq!(cfg, AppConfig::default());
    }

    #[test]
    fn partial_and_out_of_range_values_are_repaired() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            "ui_scale = 9.0\n[news]\nfeeds = [\"javascript:alert(1)\", \"https://ok.example/rss\"]\n",
        )
        .unwrap();
        let cfg = AppConfig::load(&path).unwrap();
        assert!((cfg.ui_scale - 1.75).abs() < f32::EPSILON);
        assert_eq!(cfg.news.feeds, vec!["https://ok.example/rss".to_owned()]);
        assert_eq!(cfg.theme, ThemeKind::Dark);
    }

    #[test]
    fn corrupt_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "ui_scale = [").unwrap();
        assert!(matches!(AppConfig::load(&path), Err(ConfigError::Parse(_))));
    }
}
