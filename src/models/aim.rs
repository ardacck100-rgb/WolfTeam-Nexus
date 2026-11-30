//! Aim trainer session results.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Aim trainer game modes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AimModeKind {
    Reaction,
    Flick,
    Tracking,
    Precision,
    Speed,
    Endless,
    Custom,
}

impl AimModeKind {
    pub const ALL: [Self; 7] = [
        Self::Reaction,
        Self::Flick,
        Self::Tracking,
        Self::Precision,
        Self::Speed,
        Self::Endless,
        Self::Custom,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reaction => "reaction",
            Self::Flick => "flick",
            Self::Tracking => "tracking",
            Self::Precision => "precision",
            Self::Speed => "speed",
            Self::Endless => "endless",
            Self::Custom => "custom",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.as_str() == value)
    }

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Reaction => "aim.mode.reaction",
            Self::Flick => "aim.mode.flick",
            Self::Tracking => "aim.mode.tracking",
            Self::Precision => "aim.mode.precision",
            Self::Speed => "aim.mode.speed",
            Self::Endless => "aim.mode.endless",
            Self::Custom => "aim.mode.custom",
        }
    }

    pub const fn description_key(self) -> &'static str {
        match self {
            Self::Reaction => "aim.mode.reaction.desc",
            Self::Flick => "aim.mode.flick.desc",
            Self::Tracking => "aim.mode.tracking.desc",
            Self::Precision => "aim.mode.precision.desc",
            Self::Speed => "aim.mode.speed.desc",
            Self::Endless => "aim.mode.endless.desc",
            Self::Custom => "aim.mode.custom.desc",
        }
    }
}

/// A finished, persisted aim trainer session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AimSessionRecord {
    #[serde(default)]
    pub id: i64,
    pub played_at: DateTime<Utc>,
    pub mode: AimModeKind,
    pub score: u32,
    pub hits: u32,
    pub misses: u32,
    /// 0.0–1.0
    pub accuracy: f64,
    /// Average reaction / time-to-hit in milliseconds (0 when not applicable).
    pub avg_reaction_ms: f64,
    pub best_combo: u32,
    pub duration_secs: f64,
}
