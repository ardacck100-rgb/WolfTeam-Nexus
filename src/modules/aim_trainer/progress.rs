//! Aim trainer history analysis: personal records and progress curves.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Local, NaiveDate, Utc};

use crate::models::{AimModeKind, AimSessionRecord};

/// Highest score for `mode`.
pub fn personal_record(
    sessions: &[AimSessionRecord],
    mode: AimModeKind,
) -> Option<&AimSessionRecord> {
    sessions.iter().filter(|s| s.mode == mode).max_by(|a, b| {
        a.score
            .cmp(&b.score)
            .then_with(|| b.played_at.cmp(&a.played_at))
    })
}

/// Best `n` sessions of a mode, highest score first.
pub fn top_scores(
    sessions: &[AimSessionRecord],
    mode: AimModeKind,
    n: usize,
) -> Vec<&AimSessionRecord> {
    let mut v: Vec<_> = sessions.iter().filter(|s| s.mode == mode).collect();
    v.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.played_at.cmp(&a.played_at))
    });
    v.truncate(n);
    v
}

/// Average score per local day for the last `days` days (only days with
/// data). Returns `(date, average score, sessions)`.
pub fn daily_average(
    sessions: &[AimSessionRecord],
    mode: AimModeKind,
    days: i64,
    now: DateTime<Utc>,
) -> Vec<(NaiveDate, f64, usize)> {
    let cutoff = now - Duration::days(days);
    let mut map: BTreeMap<NaiveDate, (u64, usize)> = BTreeMap::new();
    for s in sessions
        .iter()
        .filter(|s| s.mode == mode && s.played_at >= cutoff)
    {
        let e = map
            .entry(s.played_at.with_timezone(&Local).date_naive())
            .or_default();
        e.0 += u64::from(s.score);
        e.1 += 1;
    }
    map.into_iter()
        .map(|(d, (sum, n))| (d, sum as f64 / n as f64, n))
        .collect()
}

/// `true` when `score` beats every previous session of the mode.
pub fn is_new_record(previous: &[AimSessionRecord], mode: AimModeKind, score: u32) -> bool {
    personal_record(previous, mode).is_none_or(|r| score > r.score)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(mode: AimModeKind, score: u32, days_ago: i64) -> AimSessionRecord {
        AimSessionRecord {
            id: 0,
            played_at: Utc::now() - Duration::days(days_ago),
            mode,
            score,
            hits: 1,
            misses: 0,
            accuracy: 1.0,
            avg_reaction_ms: 300.0,
            best_combo: 1,
            duration_secs: 10.0,
        }
    }

    #[test]
    fn records_and_tops() {
        let data = vec![
            s(AimModeKind::Flick, 100, 1),
            s(AimModeKind::Flick, 300, 2),
            s(AimModeKind::Flick, 200, 40),
            s(AimModeKind::Speed, 999, 0),
        ];
        assert_eq!(
            personal_record(&data, AimModeKind::Flick).unwrap().score,
            300
        );
        assert!(personal_record(&data, AimModeKind::Tracking).is_none());
        let top: Vec<u32> = top_scores(&data, AimModeKind::Flick, 2)
            .iter()
            .map(|s| s.score)
            .collect();
        assert_eq!(top, [300, 200]);
        assert!(is_new_record(&data, AimModeKind::Flick, 301));
        assert!(!is_new_record(&data, AimModeKind::Flick, 300));
        assert!(is_new_record(&data, AimModeKind::Tracking, 1));
    }

    #[test]
    fn daily_average_respects_window() {
        let data = vec![
            s(AimModeKind::Flick, 100, 1),
            s(AimModeKind::Flick, 300, 1),
            s(AimModeKind::Flick, 200, 40),
        ];
        let pts = daily_average(&data, AimModeKind::Flick, 7, Utc::now());
        assert_eq!(pts.len(), 1);
        assert!((pts[0].1 - 200.0).abs() < f64::EPSILON);
        assert_eq!(pts[0].2, 2);
        assert_eq!(
            daily_average(&data, AimModeKind::Flick, 60, Utc::now()).len(),
            2
        );
    }
}
