use std::fmt;

use time::{
    format_description::{well_known::Rfc3339, FormatItem},
    macros::format_description,
    Date, OffsetDateTime, PrimitiveDateTime,
};

use crate::error::DomainError;

const FIXTURE_FORMAT: &[FormatItem<'static>] =
    format_description!("[year]-[month]-[day] [hour]:[minute]:[second]");
const JOURNAL_FORMAT: &[FormatItem<'static>] =
    format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]Z");

fn offset_from_millis(millis: i64) -> Option<OffsetDateTime> {
    let nanos = i128::from(millis).checked_mul(1_000_000)?;
    OffsetDateTime::from_unix_timestamp_nanos(nanos).ok()
}

fn millis_from(offset: OffsetDateTime) -> i64 {
    i64::try_from(offset.unix_timestamp_nanos() / 1_000_000)
        .expect("the supported date range fits in i64 milliseconds")
}

fn format_seconds(offset: OffsetDateTime, format: &[FormatItem<'static>]) -> String {
    offset
        .format(format)
        .expect("fixed UTC timestamp formats always format successfully")
}

/// Current UTC instant in Unix epoch milliseconds.
#[must_use]
pub fn now_millis() -> i64 {
    millis_from(OffsetDateTime::now_utc())
}

/// Current UTC date, used for the daily loss-limit boundary.
#[must_use]
pub fn utc_today() -> Date {
    OffsetDateTime::now_utc().date()
}

/// Formats a Unix epoch millisecond value as `YYYY-MM-DDTHH:MM:SSZ`.
#[must_use]
pub fn rfc3339_seconds_from_millis(millis: i64) -> Option<String> {
    offset_from_millis(millis).map(|offset| format_seconds(offset, JOURNAL_FORMAT))
}

/// Current UTC instant as `YYYY-MM-DDTHH:MM:SSZ`.
#[must_use]
pub fn now_rfc3339_seconds() -> String {
    format_seconds(OffsetDateTime::now_utc(), JOURNAL_FORMAT)
}

/// Current UTC instant as RFC 3339, including subseconds when present.
#[must_use]
pub fn now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .expect("RFC 3339 formatting always succeeds for a valid UTC instant")
}

/// Converts Unix epoch milliseconds into a UTC calendar date.
#[must_use]
pub fn utc_date_from_millis(millis: i64) -> Option<Date> {
    offset_from_millis(millis).map(OffsetDateTime::date)
}

/// A UTC instant represented as milliseconds since the Unix epoch.
///
/// The original Python bot treats timezone-naive candle timestamps as UTC:
/// `pandas.to_datetime(..., unit="ms")` produces UTC-naive values, and the
/// replay test explicitly localizes them to UTC. This type makes that
/// convention explicit and never consults the local machine timezone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(i64);

impl Timestamp {
    /// Creates a timestamp from Unix epoch milliseconds.
    pub fn from_millis(millis: i64) -> Result<Self, DomainError> {
        if offset_from_millis(millis).is_some() {
            Ok(Self(millis))
        } else {
            Err(DomainError::InvalidTimestamp(format!(
                "{millis} ms is outside the supported range"
            )))
        }
    }

    /// Parses the fixture/CSV timestamp format `YYYY-MM-DD HH:MM:SS` as UTC.
    pub fn parse_fixture(value: &str) -> Result<Self, DomainError> {
        let naive = PrimitiveDateTime::parse(value, &FIXTURE_FORMAT)
            .map_err(|_| DomainError::InvalidTimestamp(value.to_owned()))?;
        Self::from_millis(millis_from(naive.assume_utc()))
    }

    #[must_use]
    pub const fn as_millis(self) -> i64 {
        self.0
    }

    /// Formats the timestamp using the original fixture format in UTC.
    #[must_use]
    pub fn to_fixture_string(&self) -> String {
        let offset =
            offset_from_millis(self.0).expect("Timestamp values are range-checked at construction");
        format_seconds(offset, FIXTURE_FORMAT)
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_fixture_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fixture_timestamps_as_utc() {
        let first = Timestamp::parse_fixture("2023-09-01 00:00:00").unwrap();
        let last = Timestamp::parse_fixture("2024-12-31 20:00:00").unwrap();

        assert_eq!(first.as_millis(), 1_693_526_400_000);
        assert_eq!(last.as_millis(), 1_735_675_200_000);
        assert_eq!(first.to_fixture_string(), "2023-09-01 00:00:00");
        assert_eq!(last.to_fixture_string(), "2024-12-31 20:00:00");
    }

    #[test]
    fn parses_epoch_milliseconds() {
        let ts = Timestamp::from_millis(1_693_526_400_000).unwrap();
        assert_eq!(ts.to_fixture_string(), "2023-09-01 00:00:00");
        assert_eq!(ts.to_string(), "2023-09-01 00:00:00");
    }

    #[test]
    fn formats_journal_and_rfc3339_timestamps() {
        assert_eq!(
            rfc3339_seconds_from_millis(1_700_000_000_000).unwrap(),
            "2023-11-14T22:13:20Z"
        );
        assert_eq!(
            utc_date_from_millis(1_700_000_000_000).unwrap().to_string(),
            "2023-11-14"
        );
        let now = now_millis();
        let system = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        assert!((u128::try_from(now).unwrap()).abs_diff(system) < 60_000);
        assert!(now_rfc3339().ends_with('Z') || now_rfc3339().contains('+'));
        assert_eq!(now_rfc3339_seconds().len(), 20);
    }

    #[test]
    fn rejects_other_timestamp_formats() {
        assert!(Timestamp::parse_fixture("2023-09-01T00:00:00").is_err());
        assert!(Timestamp::parse_fixture("2023-09-01").is_err());
        assert!(Timestamp::parse_fixture("2023-02-30 00:00:00").is_err());
    }

    #[test]
    fn rejects_out_of_range_milliseconds() {
        assert!(Timestamp::from_millis(i64::MAX).is_err());
        assert!(Timestamp::from_millis(i64::MIN).is_err());
    }
}
