//! RFC 3339 timestamp formatting (§2: no date/time crate in the dependency
//! allow-list; timestamps are plain strings).
//!
//! [rfc3339_utc] is a pure function over Unix seconds; [now_rfc3339] reads
//! the system clock. The civil-calendar conversion is Howard Hinnant's
//! `civil_from_days` algorithm.

use std::time::{SystemTime, UNIX_EPOCH};

/// Format `unix_secs` since the Unix epoch as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn rfc3339_utc(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let secs_of_day = unix_secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day / 60) % 60;
    let second = secs_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// The current system time as an RFC 3339 string. Times before the epoch
/// (impossible on any realistic host) degrade to the epoch.
pub fn now_rfc3339() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    rfc3339_utc(secs)
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

#[cfg(test)]
mod tests {
    use super::rfc3339_utc;

    #[test]
    fn epoch() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
    }

    #[test]
    fn millennium() {
        assert_eq!(rfc3339_utc(946_684_800), "2000-01-01T00:00:00Z");
    }

    #[test]
    fn leap_day() {
        assert_eq!(rfc3339_utc(1_709_164_800), "2024-02-29T00:00:00Z");
    }

    #[test]
    fn time_of_day() {
        assert_eq!(
            rfc3339_utc(12 * 3600 + 34 * 60 + 56),
            "1970-01-01T12:34:56Z"
        );
    }
}
