//! Achievement badges derived from the player's own data.

use crate::models::{AimModeKind, AimSessionRecord};
use crate::modules::stats::calc::StatsSummary;

/// A badge definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Badge {
    pub id: &'static str,
    pub icon: &'static str,
    pub name_key: &'static str,
    pub desc_key: &'static str,
}

/// Every badge, in display order.
pub const ALL: [Badge; 8] = [
    Badge {
        id: "first_match",
        icon: "🎮",
        name_key: "badge.first_match",
        desc_key: "badge.first_match.desc",
    },
    Badge {
        id: "centurion",
        icon: "💯",
        name_key: "badge.centurion",
        desc_key: "badge.centurion.desc",
    },
    Badge {
        id: "veteran",
        icon: "🎖",
        name_key: "badge.veteran",
        desc_key: "badge.veteran.desc",
    },
    Badge {
        id: "sharpshooter",
        icon: "🎯",
        name_key: "badge.sharpshooter",
        desc_key: "badge.sharpshooter.desc",
    },
    Badge {
        id: "untouchable",
        icon: "🛡",
        name_key: "badge.untouchable",
        desc_key: "badge.untouchable.desc",
    },
    Badge {
        id: "winner",
        icon: "🏆",
        name_key: "badge.winner",
        desc_key: "badge.winner.desc",
    },
    Badge {
        id: "reflex",
        icon: "⚡",
        name_key: "badge.reflex",
        desc_key: "badge.reflex.desc",
    },
    Badge {
        id: "aim_addict",
        icon: "🔥",
        name_key: "badge.aim_addict",
        desc_key: "badge.aim_addict.desc",
    },
];

/// Ids of the badges earned with the given data.
pub fn earned(stats: &StatsSummary, aim: &[AimSessionRecord]) -> Vec<&'static str> {
    let best_reaction = aim
        .iter()
        .filter(|s| s.mode == AimModeKind::Reaction && s.hits > 0)
        .map(|s| s.avg_reaction_ms)
        .fold(f64::INFINITY, f64::min);
    let checks = [
        ("first_match", stats.matches >= 1),
        ("centurion", stats.kills >= 100),
        ("veteran", stats.matches >= 50),
        (
            "sharpshooter",
            stats.kills >= 50 && stats.headshot_rate >= 0.5,
        ),
        ("untouchable", stats.matches >= 10 && stats.kd >= 2.0),
        ("winner", stats.matches >= 10 && stats.win_rate >= 0.7),
        ("reflex", best_reaction < 250.0),
        ("aim_addict", aim.len() >= 25),
    ];
    checks
        .into_iter()
        .filter(|(_, ok)| *ok)
        .map(|(id, _)| id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn badges_follow_thresholds() {
        let mut s = StatsSummary::default();
        assert_eq!(earned(&s, &[]).len(), 0);
        s.matches = 12;
        s.kills = 120;
        s.kd = 2.5;
        s.headshot_rate = 0.55;
        s.win_rate = 0.5;
        let ids = earned(&s, &[]);
        assert_eq!(
            ids,
            ["first_match", "centurion", "sharpshooter", "untouchable"]
        );

        let fast = AimSessionRecord {
            id: 0,
            played_at: Utc::now(),
            mode: AimModeKind::Reaction,
            score: 900,
            hits: 5,
            misses: 0,
            accuracy: 1.0,
            avg_reaction_ms: 220.0,
            best_combo: 5,
            duration_secs: 10.0,
        };
        assert!(earned(&StatsSummary::default(), &[fast]).contains(&"reflex"));
    }

    #[test]
    fn badge_ids_are_unique() {
        let mut ids: Vec<_> = ALL.iter().map(|b| b.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len());
    }
}
