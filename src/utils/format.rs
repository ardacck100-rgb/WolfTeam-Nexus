//! Human friendly formatting helpers.

use chrono::{DateTime, Local, Utc};

/// Formats a ratio with two decimals (`1.75`).
pub fn ratio(value: f64) -> String {
    format!("{value:.2}")
}

/// Formats a 0.0–1.0 fraction as a percentage (`42.5%`).
pub fn percent(fraction: f64) -> String {
    let value = fraction * 100.0;
    match crate::i18n::language() {
        crate::i18n::Language::Turkish => format!("%{value:.1}"),
        crate::i18n::Language::English => format!("{value:.1}%"),
    }
}

/// Formats a 0.0–1.0 fraction as a whole percentage (`%42` / `42%`).
pub fn percent_int(fraction: f64) -> String {
    let value = (fraction * 100.0).round();
    match crate::i18n::language() {
        crate::i18n::Language::Turkish => format!("%{value:.0}"),
        crate::i18n::Language::English => format!("{value:.0}%"),
    }
}

/// Formats seconds as `1sa 05dk` / `12:05`.
pub fn duration(total_secs: u64) -> String {
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Formats a UTC timestamp in the user's local time zone.
pub fn local_datetime(ts: DateTime<Utc>) -> String {
    ts.with_timezone(&Local)
        .format("%d.%m.%Y %H:%M")
        .to_string()
}

/// Formats a UTC timestamp as a local date.
pub fn local_date(ts: DateTime<Utc>) -> String {
    ts.with_timezone(&Local).format("%d.%m.%Y").to_string()
}

/// Shortens `text` to at most `max` characters, appending an ellipsis.
pub fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(duration(65), "1:05");
        assert_eq!(duration(3_725), "1:02:05");
    }

    #[test]
    fn truncation_is_char_aware() {
        assert_eq!(truncate("şğüçöı", 4), "şğü…");
        assert_eq!(truncate("abc", 4), "abc");
    }

    #[test]
    fn numbers() {
        assert_eq!(ratio(1.0 / 3.0), "0.33");
        assert_eq!(percent(0.425), "%42.5");
    }
}
