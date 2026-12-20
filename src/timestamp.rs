//! RFC 3339 date-times read as milliseconds since the Unix epoch.
//!
//! Parsing and formatting use the `time` crate's RFC 3339 support.

use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

/// Longest timestamp text accepted. An RFC 3339 date-time with a
/// nanosecond fraction and a numeric offset is 35 characters.
const MAX_TIMESTAMP_LEN: usize = 64;

/// Byte index of the separator between the date and the time.
const DATE_TIME_SEPARATOR_INDEX: usize = 10;

const NANOS_PER_MILLI: i128 = 1_000_000;

/// Parse an RFC 3339 date-time into milliseconds since the Unix epoch.
///
/// Accepts `YYYY-MM-DDTHH:MM:SS[.fraction]` followed by `Z` or `±HH:MM`.
/// Sub-millisecond digits are truncated. Returns `None` for any other
/// text and for instants before the Unix epoch.
pub fn parse_rfc3339_millis(text: &str) -> Option<u64> {
    let separator = text.as_bytes().get(DATE_TIME_SEPARATOR_INDEX);
    if text.len() > MAX_TIMESTAMP_LEN || !matches!(separator, Some(b'T' | b't')) {
        return None;
    }
    let parsed = OffsetDateTime::parse(text, &Rfc3339).ok()?;
    u64::try_from(parsed.unix_timestamp_nanos().div_euclid(NANOS_PER_MILLI)).ok()
}

/// Format milliseconds since the Unix epoch as an RFC 3339 date-time in
/// UTC. Returns `None` past the year 9999.
pub fn format_rfc3339_millis(millis: u64) -> Option<String> {
    let nanos = i128::from(millis) * NANOS_PER_MILLI;
    OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .ok()?
        .format(&Rfc3339)
        .ok()
}

/// Serde adapter for a `u64` millisecond field carried as RFC 3339 text.
pub mod rfc3339_millis {
    use serde::{de, ser, Deserialize, Deserializer, Serializer};

    /// Write milliseconds since the Unix epoch as RFC 3339 text in UTC.
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's `with` passes `&T`.
    pub fn serialize<S: Serializer>(millis: &u64, serializer: S) -> Result<S::Ok, S::Error> {
        let text = super::format_rfc3339_millis(*millis).ok_or_else(|| {
            <S::Error as ser::Error>::custom("timestamp is past the RFC 3339 range")
        })?;
        serializer.serialize_str(&text)
    }

    /// Read RFC 3339 text into milliseconds since the Unix epoch.
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
        let text = String::deserialize(deserializer)?;
        super::parse_rfc3339_millis(&text)
            .ok_or_else(|| de::Error::custom("timestamp is not RFC 3339"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLIS: u64 = 1_710_000_000_000;

    #[test]
    fn parses_utc() {
        assert_eq!(parse_rfc3339_millis("2024-03-09T16:00:00Z"), Some(MILLIS));
    }

    #[test]
    fn parses_numeric_offset() {
        assert_eq!(
            parse_rfc3339_millis("2024-03-09T18:00:00+02:00"),
            Some(MILLIS)
        );
        assert_eq!(
            parse_rfc3339_millis("2024-03-09T11:00:00-05:00"),
            Some(MILLIS)
        );
    }

    #[test]
    fn truncates_fraction_to_millis() {
        assert_eq!(
            parse_rfc3339_millis("2024-03-09T16:00:00.123Z"),
            Some(MILLIS + 123)
        );
        assert_eq!(
            parse_rfc3339_millis("2024-03-09T16:00:00.123999999Z"),
            Some(MILLIS + 123)
        );
    }

    #[test]
    fn rejects_text_without_offset() {
        assert_eq!(parse_rfc3339_millis("2024-03-09T16:00:00"), None);
    }

    #[test]
    fn rejects_text_without_seconds() {
        assert_eq!(parse_rfc3339_millis("2024-03-09T16:00Z"), None);
    }

    #[test]
    fn rejects_other_separators() {
        assert_eq!(parse_rfc3339_millis("2024-03-09 16:00:00Z"), None);
        assert_eq!(parse_rfc3339_millis("2024-03-09X16:00:00Z"), None);
    }

    #[test]
    fn rejects_epoch_milliseconds_text() {
        assert_eq!(parse_rfc3339_millis("1710000000000"), None);
    }

    #[test]
    fn rejects_instants_before_epoch() {
        assert_eq!(parse_rfc3339_millis("1969-12-31T23:59:59Z"), None);
    }

    #[test]
    fn rejects_overlong_text() {
        let text = format!("2024-03-09T16:00:00.{}Z", "0".repeat(60));
        assert_eq!(parse_rfc3339_millis(&text), None);
    }

    #[test]
    fn formats_utc() {
        assert_eq!(
            format_rfc3339_millis(MILLIS).as_deref(),
            Some("2024-03-09T16:00:00Z")
        );
    }

    #[test]
    fn round_trips_millis() {
        let millis = MILLIS + 123;
        let text = format_rfc3339_millis(millis).unwrap();
        assert_eq!(parse_rfc3339_millis(&text), Some(millis));
    }
}
