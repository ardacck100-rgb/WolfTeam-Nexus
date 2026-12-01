//! Pure statistics calculations over match records.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Utc};

use crate::models::{Goal, GoalKind, MatchOutcome, MatchRecord};

/// Minimum matches on a map/mode before it can be called "best".
pub const MIN_SAMPLE: usize = 3;

/// Aggregated statistics over a set of matches.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StatsSummary {
    pub matches: usize,
    pub kills: u64,
    pub deaths: u64,
    pub assists: u64,
    pub headshots: u64,
    pub wins: usize,
    pub losses: usize,
    pub draws: usize,
    pub total_secs: u64,
    /// Kill / death ratio (deaths floored at 1).
    pub kd: f64,
    /// Headshots / kills, 0–1.
    pub headshot_rate: f64,
    pub avg_kills: f64,
    pub avg_deaths: f64,
    pub avg_assists: f64,
    /// Wins / matches, 0–1.
    pub win_rate: f64,
    pub most_used_weapon: Option<(String, usize)>,
    /// Best map by K/D.
    pub best_map: Option<(String, f64)>,
    /// Best mode by win rate.
    pub best_mode: Option<(String, f64)>,
}

/// Per-group (map, mode, weapon) statistics.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupStat {
    pub name: String,
    pub matches: usize,
    pub kills: u64,
    pub deaths: u64,
    pub wins: usize,
}

impl GroupStat {
    pub fn kd(&self) -> f64 {
        ratio(self.kills, self.deaths)
    }

    pub fn win_rate(&self) -> f64 {
        fraction(self.wins as u64, self.matches as u64)
    }
}

fn ratio(kills: u64, deaths: u64) -> f64 {
    kills as f64 / deaths.max(1) as f64
}

fn fraction(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64
    }
}

/// Groups matches by a string key (empty keys are ignored), sorted by
/// match count descending then name.
pub fn group_by<'a>(
    matches: impl IntoIterator<Item = &'a MatchRecord>,
    key: impl Fn(&MatchRecord) -> &str,
) -> Vec<GroupStat> {
    let mut groups: HashMap<String, GroupStat> = HashMap::new();
    for m in matches {
        let k = key(m).trim();
        if k.is_empty() {
            continue;
        }
        let g = groups.entry(k.to_owned()).or_insert_with(|| GroupStat {
            name: k.to_owned(),
            matches: 0,
            kills: 0,
            deaths: 0,
            wins: 0,
        });
        g.matches += 1;
        g.kills += u64::from(m.data.kills);
        g.deaths += u64::from(m.data.deaths);
        g.wins += usize::from(m.data.outcome == MatchOutcome::Win);
    }
    let mut out: Vec<_> = groups.into_values().collect();
    out.sort_by(|a, b| b.matches.cmp(&a.matches).then_with(|| a.name.cmp(&b.name)));
    out
}

/// Picks the group with the highest `metric` among groups with at least
/// [`MIN_SAMPLE`] matches, falling back to all groups when none qualify.
fn best_by(groups: &[GroupStat], metric: impl Fn(&GroupStat) -> f64) -> Option<(String, f64)> {
    let qualified: Vec<&GroupStat> = groups.iter().filter(|g| g.matches >= MIN_SAMPLE).collect();
    let pool: Vec<&GroupStat> = if qualified.is_empty() {
        groups.iter().collect()
    } else {
        qualified
    };
    pool.into_iter()
        .max_by(|a, b| {
            metric(a)
                .total_cmp(&metric(b))
                .then_with(|| b.name.cmp(&a.name))
        })
        .map(|g| (g.name.clone(), metric(g)))
}

/// Computes the summary for `matches`.
pub fn summarize(matches: &[&MatchRecord]) -> StatsSummary {
    let mut s = StatsSummary {
        matches: matches.len(),
        ..StatsSummary::default()
    };
    for m in matches {
        let d = &m.data;
        s.kills += u64::from(d.kills);
        s.deaths += u64::from(d.deaths);
        s.assists += u64::from(d.assists);
        s.headshots += u64::from(d.headshots.min(d.kills));
        s.total_secs += u64::from(d.duration_secs);
        match d.outcome {
            MatchOutcome::Win => s.wins += 1,
            MatchOutcome::Lose => s.losses += 1,
            MatchOutcome::Draw => s.draws += 1,
        }
    }
    let n = s.matches as f64;
    s.kd = ratio(s.kills, s.deaths);
    s.headshot_rate = fraction(s.headshots, s.kills);
    if s.matches > 0 {
        s.avg_kills = s.kills as f64 / n;
        s.avg_deaths = s.deaths as f64 / n;
        s.avg_assists = s.assists as f64 / n;
    }
    s.win_rate = fraction(s.wins as u64, s.matches as u64);

    let weapons = group_by(matches.iter().copied(), |m| &m.data.weapon);
    s.most_used_weapon = weapons.first().map(|g| (g.name.clone(), g.matches));
    s.best_map = best_by(
        &group_by(matches.iter().copied(), |m| &m.data.map),
        GroupStat::kd,
    );
    s.best_mode = best_by(
        &group_by(matches.iter().copied(), |m| &m.data.mode),
        GroupStat::win_rate,
    );
    s
}

/// Time window filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Period {
    Today,
    Week,
    Month,
    #[default]
    All,
}

impl Period {
    pub const ALL: [Self; 4] = [Self::Today, Self::Week, Self::Month, Self::All];

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Today => "period.today",
            Self::Week => "period.week",
            Self::Month => "period.month",
            Self::All => "period.all",
        }
    }

    /// Whether `ts` falls into the period ending at `now`.
    pub fn contains(self, ts: DateTime<Utc>, now: DateTime<Utc>) -> bool {
        match self {
            Self::Today => {
                ts.with_timezone(&Local).date_naive() == now.with_timezone(&Local).date_naive()
            }
            Self::Week => now - ts < Duration::days(7),
            Self::Month => now - ts < Duration::days(30),
            Self::All => true,
        }
    }
}

/// Matches inside `period`.
pub fn in_period(matches: &[MatchRecord], period: Period, now: DateTime<Utc>) -> Vec<&MatchRecord> {
    matches
        .iter()
        .filter(|m| period.contains(m.data.played_at, now))
        .collect()
}

/// Granularity of the timeline chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bucket {
    #[default]
    Day,
    Week,
    Month,
}

impl Bucket {
    pub const ALL: [Self; 3] = [Self::Day, Self::Week, Self::Month];

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Day => "bucket.day",
            Self::Week => "bucket.week",
            Self::Month => "bucket.month",
        }
    }

    /// The first day of the bucket containing `date`.
    pub fn start_of(self, date: NaiveDate) -> NaiveDate {
        match self {
            Self::Day => date,
            Self::Week => date - Duration::days(i64::from(date.weekday().num_days_from_monday())),
            Self::Month => date.with_day(1).unwrap_or(date),
        }
    }

    fn label(self, start: NaiveDate) -> String {
        match self {
            Self::Day | Self::Week => start.format("%d.%m").to_string(),
            Self::Month => start.format("%m.%Y").to_string(),
        }
    }
}

/// One point of the timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelinePoint {
    pub start: NaiveDate,
    pub label: String,
    pub matches: usize,
    pub kills: u64,
    pub deaths: u64,
    pub headshots: u64,
    pub wins: usize,
}

impl TimelinePoint {
    pub fn kd(&self) -> f64 {
        ratio(self.kills, self.deaths)
    }

    pub fn headshot_rate(&self) -> f64 {
        fraction(self.headshots, self.kills)
    }
}

/// Aggregates matches into chronological buckets (local time). Only the last
/// `max_points` buckets that contain data are returned.
pub fn timeline<'a>(
    matches: impl IntoIterator<Item = &'a MatchRecord>,
    bucket: Bucket,
    max_points: usize,
) -> Vec<TimelinePoint> {
    let mut map: BTreeMap<NaiveDate, TimelinePoint> = BTreeMap::new();
    for m in matches {
        let date = m.data.played_at.with_timezone(&Local).date_naive();
        let start = bucket.start_of(date);
        let p = map.entry(start).or_insert_with(|| TimelinePoint {
            start,
            label: bucket.label(start),
            matches: 0,
            kills: 0,
            deaths: 0,
            headshots: 0,
            wins: 0,
        });
        p.matches += 1;
        p.kills += u64::from(m.data.kills);
        p.deaths += u64::from(m.data.deaths);
        p.headshots += u64::from(m.data.headshots.min(m.data.kills));
        p.wins += usize::from(m.data.outcome == MatchOutcome::Win);
    }
    let points: Vec<_> = map.into_values().collect();
    let skip = points.len().saturating_sub(max_points);
    points.into_iter().skip(skip).collect()
}

/// Current value of the metric a goal tracks (percent goals as 0–100).
pub fn goal_current(kind: GoalKind, s: &StatsSummary) -> f64 {
    match kind {
        GoalKind::TotalKills => s.kills as f64,
        GoalKind::KillDeathRatio => {
            if s.matches == 0 {
                0.0
            } else {
                s.kd
            }
        }
        GoalKind::HeadshotPercent => s.headshot_rate * 100.0,
        GoalKind::WinRate => s.win_rate * 100.0,
        GoalKind::MatchesPlayed => s.matches as f64,
    }
}

/// Completion fraction of a goal (0–1).
pub fn goal_progress(goal: &Goal, s: &StatsSummary) -> f64 {
    if goal.target <= 0.0 {
        return 1.0;
    }
    (goal_current(goal.kind, s) / goal.target).clamp(0.0, 1.0)
}

/// Normalised values for the performance radar chart. Each axis is scaled
/// against a "strong player" reference so 1.0 means excellent.
pub fn radar_axes(s: &StatsSummary) -> [(&'static str, f32); 5] {
    let norm = |v: f64, reference: f64| (v / reference).clamp(0.0, 1.0) as f32;
    [
        ("stats.radar.kd", norm(s.kd, 3.0)),
        ("stats.radar.headshot", norm(s.headshot_rate, 0.6)),
        ("stats.radar.win_rate", norm(s.win_rate, 0.8)),
        ("stats.radar.kills", norm(s.avg_kills, 30.0)),
        ("stats.radar.teamplay", norm(s.avg_assists, 10.0)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::NewMatch;
    use chrono::TimeZone;

    #[allow(clippy::too_many_arguments)]
    fn m(
        id: i64,
        day: u32,
        kills: u32,
        deaths: u32,
        hs: u32,
        outcome: MatchOutcome,
        map: &str,
        mode: &str,
        weapon: &str,
    ) -> MatchRecord {
        MatchRecord {
            id,
            data: NewMatch {
                played_at: Utc.with_ymd_and_hms(2026, 11, day, 12, 0, 0).unwrap(),
                kills,
                deaths,
                assists: 2,
                headshots: hs,
                duration_secs: 600,
                outcome,
                weapon: weapon.into(),
                map: map.into(),
                mode: mode.into(),
                notes: String::new(),
            },
        }
    }

    fn sample() -> Vec<MatchRecord> {
        use MatchOutcome::*;
        vec![
            m(1, 2, 20, 10, 10, Win, "harbor", "tdm", "ak"),
            m(2, 3, 10, 10, 2, Lose, "harbor", "tdm", "ak"),
            m(3, 3, 30, 5, 15, Win, "harbor", "tdm", "awm"),
            m(4, 10, 5, 15, 1, Lose, "temple", "bomb", "ak"),
            m(5, 11, 50, 0, 40, Draw, "desert", "bomb", "mp5"),
        ]
    }

    #[test]
    fn summary_values() {
        let data = sample();
        let refs: Vec<_> = data.iter().collect();
        let s = summarize(&refs);
        assert_eq!(s.matches, 5);
        assert_eq!(s.kills, 115);
        assert_eq!(s.deaths, 40);
        assert!((s.kd - 115.0 / 40.0).abs() < 1e-9);
        assert!((s.headshot_rate - 68.0 / 115.0).abs() < 1e-9);
        assert!((s.win_rate - 0.4).abs() < 1e-9);
        assert_eq!(s.total_secs, 3000);
        assert_eq!(s.most_used_weapon, Some(("ak".into(), 3)));
        // Only harbor has MIN_SAMPLE matches, so it wins despite desert's K/D.
        assert_eq!(s.best_map.as_ref().map(|(n, _)| n.as_str()), Some("harbor"));
        // No mode has 3+ matches except tdm (3) → tdm.
        assert_eq!(s.best_mode.as_ref().map(|(n, _)| n.as_str()), Some("tdm"));
    }

    #[test]
    fn empty_summary_is_zeroed() {
        let s = summarize(&[]);
        assert_eq!(s.matches, 0);
        assert!(s.kd.abs() < f64::EPSILON);
        assert!(s.best_map.is_none());
        assert!(goal_current(GoalKind::KillDeathRatio, &s).abs() < f64::EPSILON);
    }

    #[test]
    fn headshots_never_exceed_kills() {
        let data = [m(1, 1, 2, 1, 9, MatchOutcome::Win, "", "", "")];
        let refs: Vec<_> = data.iter().collect();
        assert!((summarize(&refs).headshot_rate - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn timeline_buckets() {
        let data = sample();
        let days = timeline(&data, Bucket::Day, 100);
        assert_eq!(days.len(), 4);
        assert_eq!(days[1].matches, 2);
        let weeks = timeline(&data, Bucket::Week, 100);
        assert!(weeks.len() >= 2);
        assert_eq!(weeks.iter().map(|w| w.matches).sum::<usize>(), 5);
        let months = timeline(&data, Bucket::Month, 100);
        assert_eq!(months.len(), 1);
        assert_eq!(timeline(&data, Bucket::Day, 2).len(), 2);
    }

    #[test]
    fn week_starts_on_monday() {
        let thu = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        assert_eq!(
            Bucket::Week.start_of(thu),
            NaiveDate::from_ymd_opt(2026, 11, 23).unwrap()
        );
        assert_eq!(Bucket::Month.start_of(thu).day(), 1);
    }

    #[test]
    fn periods() {
        let now = Utc.with_ymd_and_hms(2026, 11, 12, 12, 0, 0).unwrap();
        let data = sample();
        assert_eq!(in_period(&data, Period::Week, now).len(), 2);
        assert_eq!(in_period(&data, Period::All, now).len(), 5);
    }

    #[test]
    fn goal_progress_is_clamped() {
        let data = sample();
        let refs: Vec<_> = data.iter().collect();
        let s = summarize(&refs);
        let goal = |kind, target| Goal {
            id: 0,
            kind,
            target,
            created_at: Utc::now(),
        };
        assert!((goal_progress(&goal(GoalKind::TotalKills, 100.0), &s) - 1.0).abs() < f64::EPSILON);
        assert!((goal_progress(&goal(GoalKind::TotalKills, 230.0), &s) - 0.5).abs() < 1e-9);
        assert!((goal_progress(&goal(GoalKind::WinRate, 80.0), &s) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn group_by_ignores_empty_keys() {
        let data = [m(1, 1, 1, 1, 0, MatchOutcome::Win, "  ", "", "")];
        assert_eq!(group_by(&data, |m| &m.data.map).len(), 0);
    }
}
