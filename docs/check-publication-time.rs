//! Isolated comparison for the 1.8.1 report. See AUDIT-1.8.1.md for the test matrix.

use chrono::TimeZone as _;
use jiff::{Timestamp, tz::TimeZone};

const FORMAT: &str = "%Y-%m-%d %H:%M:%S (UTC%:z)";

fn candidate(seconds: i64, zone: &TimeZone) -> Option<String> {
    Some(
        Timestamp::from_second(seconds)
            .ok()?
            .to_zoned_datetime(zone.clone())
            .strftime(FORMAT)
            .to_string(),
    )
}

fn main() {
    let name = std::env::var("TZ").unwrap();
    let zone = TimeZone::try_system().unwrap();
    let expected_zone = TimeZone::get(&name).unwrap();
    for ts in [
        -1, 0, 1709251199, 1709251200, 1711846799, 1711846800, 1729990799, 1729990800, 2147483647,
        2147483648, 4102444800,
    ] {
        let current = chrono::Local
            .timestamp_opt(ts, 0)
            .single()
            .unwrap()
            .fixed_offset()
            .format(FORMAT)
            .to_string();
        assert_eq!(candidate(ts, &zone), candidate(ts, &expected_zone));
        assert_eq!(candidate(ts, &zone).unwrap(), current, "{name} at {ts}");
    }
    for (zone, ts, expected) in [
        ("UTC", 0, "1970-01-01 00:00:00 (UTC+00:00)"),
        (
            "Asia/Kathmandu",
            2147483648,
            "2038-01-19 08:59:08 (UTC+05:45)",
        ),
        (
            "America/St_Johns",
            1709251200,
            "2024-02-29 20:30:00 (UTC-03:30)",
        ),
        (
            "Europe/Berlin",
            1711846799,
            "2024-03-31 01:59:59 (UTC+01:00)",
        ),
        (
            "Europe/Berlin",
            1711846800,
            "2024-03-31 03:00:00 (UTC+02:00)",
        ),
        (
            "Europe/Berlin",
            1729990799,
            "2024-10-27 02:59:59 (UTC+02:00)",
        ),
        (
            "Europe/Berlin",
            1729990800,
            "2024-10-27 02:00:00 (UTC+01:00)",
        ),
    ] {
        assert_eq!(
            candidate(ts, &TimeZone::get(zone).unwrap()).as_deref(),
            Some(expected)
        );
    }
    for ts in [i64::MIN, i64::MAX] {
        assert!(candidate(ts, &zone).is_none());
        assert!(chrono::Utc.timestamp_opt(ts, 0).single().is_none());
    }
    // The current library accepts the start of year 10000, Jiff does not.
    assert!(
        chrono::Utc
            .timestamp_opt(253402300800, 0)
            .single()
            .is_some()
    );
    assert!(candidate(253402300800, &TimeZone::UTC).is_none());
}
