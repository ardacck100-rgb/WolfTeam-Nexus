//! Top-level navigation targets.

/// A page in the main navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Route {
    #[default]
    Dashboard,
    Companion,
    AimTrainer,
    Social,
    Stats,
    Profile,
    Settings,
}

impl Route {
    /// Navigation order.
    pub const ALL: [Self; 7] = [
        Self::Dashboard,
        Self::Companion,
        Self::AimTrainer,
        Self::Social,
        Self::Stats,
        Self::Profile,
        Self::Settings,
    ];

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Dashboard => "nav.dashboard",
            Self::Companion => "nav.companion",
            Self::AimTrainer => "nav.aim_trainer",
            Self::Social => "nav.social",
            Self::Stats => "nav.stats",
            Self::Profile => "nav.profile",
            Self::Settings => "nav.settings",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Dashboard => "🏠",
            Self::Companion => "📖",
            Self::AimTrainer => "🎯",
            Self::Social => "💬",
            Self::Stats => "📊",
            Self::Profile => "👤",
            Self::Settings => "⚙",
        }
    }

    /// Stable command-line name (`--page <name>`).
    pub const fn cli_name(self) -> &'static str {
        match self {
            Self::Dashboard => "dashboard",
            Self::Companion => "companion",
            Self::AimTrainer => "aim",
            Self::Social => "social",
            Self::Stats => "stats",
            Self::Profile => "profile",
            Self::Settings => "settings",
        }
    }

    /// Parses a [`Self::cli_name`].
    pub fn from_cli(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|r| r.cli_name().eq_ignore_ascii_case(name))
    }

    /// Keyboard shortcut index (Ctrl+1 … Ctrl+7).
    pub fn from_shortcut(n: usize) -> Option<Self> {
        Self::ALL.get(n.checked_sub(1)?).copied()
    }
}
