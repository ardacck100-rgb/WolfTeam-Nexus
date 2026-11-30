//! Personal goals ("100 kills", "K/D 2.00", ...).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// What a goal measures.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum GoalKind {
    TotalKills,
    KillDeathRatio,
    HeadshotPercent,
    WinRate,
    MatchesPlayed,
}

impl GoalKind {
    pub const ALL: [Self; 5] = [
        Self::TotalKills,
        Self::KillDeathRatio,
        Self::HeadshotPercent,
        Self::WinRate,
        Self::MatchesPlayed,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TotalKills => "total_kills",
            Self::KillDeathRatio => "kd",
            Self::HeadshotPercent => "headshot_pct",
            Self::WinRate => "win_rate",
            Self::MatchesPlayed => "matches",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == value)
    }

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::TotalKills => "goal.kind.total_kills",
            Self::KillDeathRatio => "goal.kind.kd",
            Self::HeadshotPercent => "goal.kind.headshot_pct",
            Self::WinRate => "goal.kind.win_rate",
            Self::MatchesPlayed => "goal.kind.matches",
        }
    }

    /// Percent-based goals are entered and displayed as 0–100.
    pub const fn is_percent(self) -> bool {
        matches!(self, Self::HeadshotPercent | Self::WinRate)
    }

    /// The goal presets suggested by the product specification.
    pub const PRESETS: [(Self, f64); 6] = [
        (Self::TotalKills, 100.0),
        (Self::TotalKills, 1000.0),
        (Self::KillDeathRatio, 2.0),
        (Self::KillDeathRatio, 3.0),
        (Self::HeadshotPercent, 50.0),
        (Self::WinRate, 70.0),
    ];
}

/// A persisted goal.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Goal {
    #[serde(default)]
    pub id: i64,
    pub kind: GoalKind,
    pub target: f64,
    pub created_at: DateTime<Utc>,
}
