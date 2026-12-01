//! The "add match" form model and its validation.

use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};

use crate::models::{MatchOutcome, NewMatch};
use crate::utils::validation::{self, ValidationError};

/// Upper bound for per-match counters; anything larger is a typo.
pub const MAX_COUNTER: u32 = 999;

/// Raw form input (strings as typed by the user).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchForm {
    pub date: String,
    pub kills: String,
    pub deaths: String,
    pub assists: String,
    pub headshots: String,
    pub duration: String,
    pub outcome: MatchOutcome,
    pub weapon: String,
    pub map: String,
    pub mode: String,
    pub notes: String,
}

impl Default for MatchForm {
    fn default() -> Self {
        Self {
            date: String::new(),
            kills: String::new(),
            deaths: String::new(),
            assists: String::new(),
            headshots: String::new(),
            duration: String::new(),
            outcome: MatchOutcome::Win,
            weapon: String::new(),
            map: String::new(),
            mode: String::new(),
            notes: String::new(),
        }
    }
}

/// Form fields, for attaching errors to inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    Date,
    Kills,
    Deaths,
    Assists,
    Headshots,
    Duration,
    Weapon,
    Map,
    Mode,
    Notes,
}

pub type FieldErrors = Vec<(Field, ValidationError)>;

impl MatchForm {
    /// Clears per-match values but keeps weapon / map / mode, which usually
    /// repeat between consecutive entries.
    pub fn reset_keep_context(&mut self) {
        *self = Self {
            weapon: std::mem::take(&mut self.weapon),
            map: std::mem::take(&mut self.map),
            mode: std::mem::take(&mut self.mode),
            date: std::mem::take(&mut self.date),
            ..Self::default()
        };
    }

    /// Validates the form. `now` is used when no date is given.
    pub fn validate(&self, now: DateTime<Utc>) -> Result<NewMatch, FieldErrors> {
        let mut errors = FieldErrors::new();
        let mut take = |field, r: Result<u32, ValidationError>| {
            r.unwrap_or_else(|e| {
                errors.push((field, e));
                0
            })
        };
        let kills = take(
            Field::Kills,
            validation::parse_count(&self.kills, MAX_COUNTER),
        );
        let deaths = take(
            Field::Deaths,
            validation::parse_count(&self.deaths, MAX_COUNTER),
        );
        let assists = take(
            Field::Assists,
            validation::parse_count(&self.assists, MAX_COUNTER),
        );
        let headshots = take(
            Field::Headshots,
            validation::parse_count(&self.headshots, MAX_COUNTER),
        );
        let duration_secs = take(Field::Duration, validation::parse_duration(&self.duration));

        if headshots > kills {
            errors.push((
                Field::Headshots,
                ValidationError("validation.headshots_gt_kills"),
            ));
        }

        let mut text = |field, input: &str, max| {
            validation::clean_text(input, max).unwrap_or_else(|e| {
                errors.push((field, e));
                String::new()
            })
        };
        let weapon = text(Field::Weapon, &self.weapon, validation::MAX_SHORT_TEXT);
        let map = text(Field::Map, &self.map, validation::MAX_SHORT_TEXT);
        let mode = text(Field::Mode, &self.mode, validation::MAX_SHORT_TEXT);
        let notes = text(Field::Notes, &self.notes, 500);

        let played_at = match parse_date(&self.date, now) {
            Ok(ts) => ts,
            Err(e) => {
                errors.push((Field::Date, e));
                now
            }
        };

        if errors.is_empty() {
            Ok(NewMatch {
                played_at,
                kills,
                deaths,
                assists,
                headshots,
                duration_secs,
                outcome: self.outcome,
                weapon,
                map,
                mode,
                notes,
            })
        } else {
            Err(errors)
        }
    }
}

/// Parses `dd.mm.yyyy` (local date, keeping the current time of day) or
/// returns `now` for empty input. Future dates are rejected.
fn parse_date(input: &str, now: DateTime<Utc>) -> Result<DateTime<Utc>, ValidationError> {
    let s = input.trim();
    if s.is_empty() {
        return Ok(now);
    }
    let date = NaiveDate::parse_from_str(s, "%d.%m.%Y")
        .map_err(|_| ValidationError("validation.invalid_date"))?;
    let time = now.with_timezone(&Local).time();
    let local = Local
        .from_local_datetime(&date.and_time(time))
        .earliest()
        .ok_or(ValidationError("validation.invalid_date"))?;
    let ts = local.with_timezone(&Utc);
    if ts > now {
        return Err(ValidationError("validation.future_date"));
    }
    Ok(ts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> MatchForm {
        MatchForm {
            kills: "20".into(),
            deaths: "8".into(),
            assists: "3".into(),
            headshots: "9".into(),
            duration: "12:00".into(),
            weapon: " AK-47 ".into(),
            map: "Liman".into(),
            mode: "TDM".into(),
            ..MatchForm::default()
        }
    }

    #[test]
    fn valid_form_produces_match() {
        let now = Utc::now();
        let m = valid().validate(now).unwrap();
        assert_eq!(m.kills, 20);
        assert_eq!(m.duration_secs, 720);
        assert_eq!(m.weapon, "AK-47");
        assert_eq!(m.played_at, now);
    }

    #[test]
    fn errors_are_collected_per_field() {
        let form = MatchForm {
            kills: "x".into(),
            headshots: "5".into(),
            date: "31.02.2026".into(),
            ..MatchForm::default()
        };
        let errs = form.validate(Utc::now()).unwrap_err();
        let fields: Vec<_> = errs.iter().map(|(f, _)| *f).collect();
        assert!(fields.contains(&Field::Kills));
        assert!(fields.contains(&Field::Headshots), "headshots > kills (0)");
        assert!(fields.contains(&Field::Date));
    }

    #[test]
    fn future_dates_are_rejected() {
        let form = MatchForm {
            date: "01.01.2999".into(),
            ..valid()
        };
        assert!(form.validate(Utc::now()).is_err());
    }

    #[test]
    fn reset_keeps_context() {
        let mut f = valid();
        f.reset_keep_context();
        assert_eq!(f.map, "Liman");
        assert_eq!(f.kills.len(), 0);
    }
}
