//! Input validation.
//!
//! Every value typed by the user passes through one of these functions before
//! it reaches the database or the network. Validators return translation keys
//! as errors so the UI can show localised messages.

/// A validation failure carrying an i18n key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ValidationError(pub &'static str);

/// Maximum length of short free-text fields (nicknames, weapon names, ...).
pub const MAX_SHORT_TEXT: usize = 64;
/// Maximum length of long free-text fields (bio, notes, guide bodies).
pub const MAX_LONG_TEXT: usize = 8_000;

/// Parses a non-negative integer field bounded by `max`.
pub fn parse_count(input: &str, max: u32) -> Result<u32, ValidationError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    let value: u32 = trimmed
        .parse()
        .map_err(|_| ValidationError("validation.not_a_number"))?;
    if value > max {
        return Err(ValidationError("validation.too_large"));
    }
    Ok(value)
}

/// Parses a positive decimal number bounded by `max` (accepts `,` as decimal
/// separator, as is common in Turkish locales).
pub fn parse_positive_decimal(input: &str, max: f64) -> Result<f64, ValidationError> {
    let value: f64 = input
        .trim()
        .replace(',', ".")
        .parse()
        .map_err(|_| ValidationError("validation.not_a_number"))?;
    if !value.is_finite() || value <= 0.0 {
        return Err(ValidationError("validation.must_be_positive"));
    }
    if value > max {
        return Err(ValidationError("validation.too_large"));
    }
    Ok(value)
}

/// Trims a short text and enforces a maximum length (in characters).
/// Control characters are stripped.
pub fn clean_text(input: &str, max_chars: usize) -> Result<String, ValidationError> {
    let cleaned: String = input
        .trim()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect();
    if cleaned.chars().count() > max_chars {
        return Err(ValidationError("validation.too_long"));
    }
    Ok(cleaned)
}

/// Like [`clean_text`] but rejects empty input.
pub fn required_text(input: &str, max_chars: usize) -> Result<String, ValidationError> {
    let cleaned = clean_text(input, max_chars)?;
    if cleaned.is_empty() {
        return Err(ValidationError("validation.required"));
    }
    Ok(cleaned)
}

/// Only `http(s)://` URLs with a host are accepted for links and feeds; this
/// rules out `javascript:`, `file:` and similar schemes.
pub fn is_http_url(input: &str) -> bool {
    let s = input.trim();
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"));
    match rest {
        Some(rest) => {
            let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
            !host.is_empty() && !s.chars().any(char::is_whitespace) && s.len() <= 2048
        }
        None => false,
    }
}

/// Validates an optional URL field: empty is fine, otherwise it must be an
/// `http(s)` URL.
pub fn optional_url(input: &str) -> Result<Option<String>, ValidationError> {
    let s = input.trim();
    if s.is_empty() {
        Ok(None)
    } else if is_http_url(s) {
        Ok(Some(s.to_owned()))
    } else {
        Err(ValidationError("validation.invalid_url"))
    }
}

/// Parses a duration typed as `mm:ss`, `m` (minutes) or plain seconds with an
/// `s` suffix. Returns seconds.
pub fn parse_duration(input: &str) -> Result<u32, ValidationError> {
    const MAX: u32 = 4 * 60 * 60;
    let s = input.trim();
    if s.is_empty() {
        return Ok(0);
    }
    let invalid = ValidationError("validation.invalid_duration");
    let secs = if let Some((m, sec)) = s.split_once(':') {
        let m: u32 = m.trim().parse().map_err(|_| invalid)?;
        let sec: u32 = sec.trim().parse().map_err(|_| invalid)?;
        if sec >= 60 {
            return Err(invalid);
        }
        m.checked_mul(60)
            .and_then(|v| v.checked_add(sec))
            .ok_or(invalid)?
    } else if let Some(sec) = s.strip_suffix('s') {
        sec.trim().parse().map_err(|_| invalid)?
    } else {
        let m: u32 = s.parse().map_err(|_| invalid)?;
        m.checked_mul(60).ok_or(invalid)?
    };
    if secs > MAX {
        return Err(ValidationError("validation.too_large"));
    }
    Ok(secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(parse_count("", 10), Ok(0));
        assert_eq!(parse_count(" 7 ", 10), Ok(7));
        assert_eq!(
            parse_count("11", 10),
            Err(ValidationError("validation.too_large"))
        );
        assert_eq!(
            parse_count("-1", 10),
            Err(ValidationError("validation.not_a_number"))
        );
        assert_eq!(
            parse_count("abc", 10),
            Err(ValidationError("validation.not_a_number"))
        );
    }

    #[test]
    fn decimals_accept_comma() {
        assert_eq!(parse_positive_decimal("2,5", 10.0), Ok(2.5));
        assert!(parse_positive_decimal("0", 10.0).is_err());
        assert!(parse_positive_decimal("NaN", 10.0).is_err());
        assert!(parse_positive_decimal("inf", 10.0).is_err());
    }

    #[test]
    fn text_is_trimmed_and_bounded() {
        assert_eq!(clean_text("  hi\u{7}  ", 10).unwrap(), "hi");
        assert!(clean_text("ğğğğ", 3).is_err());
        assert!(required_text("   ", 3).is_err());
    }

    #[test]
    fn urls() {
        assert!(is_http_url("https://example.com/feed.xml"));
        assert!(is_http_url("http://example.com"));
        assert!(!is_http_url("javascript:alert(1)"));
        assert!(!is_http_url("https://"));
        assert!(!is_http_url("https://exa mple.com"));
        assert!(!is_http_url("file:///etc/passwd"));
        assert_eq!(optional_url(""), Ok(None));
        assert!(optional_url("ftp://x").is_err());
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("12:30"), Ok(750));
        assert_eq!(parse_duration("10"), Ok(600));
        assert_eq!(parse_duration("45s"), Ok(45));
        assert_eq!(parse_duration(""), Ok(0));
        assert!(parse_duration("1:75").is_err());
        assert!(parse_duration("999999").is_err());
    }
}
