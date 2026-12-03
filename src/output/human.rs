use serde_json::Value;
use time::{OffsetDateTime, UtcOffset};

pub(super) fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.is_finite() && *n >= 0.0)
}

pub(super) fn duration(seconds: f64) -> String {
    if seconds < 60.0 {
        return format!("{}s", seconds.floor() as u64);
    }
    let minutes = (seconds / 60.0).round() as u64;
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes}m"),
        (0, _) => format!("{hours}h {minutes}m"),
        _ => format!("{days}d {hours}h {minutes}m"),
    }
}

pub(super) fn compact(number: f64) -> String {
    for (scale, suffix) in [(1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "k"), (1.0, "")] {
        if number >= scale {
            let scaled = number / scale;
            let precision = if scaled >= 100.0 { 0 } else { 1 };
            return format!("{scaled:.precision$}{suffix}");
        }
    }
    format!("{number:.1}")
}

pub(super) fn finish(value: &Value) -> Option<String> {
    let ms = crate::contract::count(value)?;
    let date = OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok()?;
    let offset = UtcOffset::local_offset_at(date).unwrap_or(UtcOffset::UTC);
    finish_at(date, offset)
}

fn finish_at(date: OffsetDateTime, offset: UtcOffset) -> Option<String> {
    let format = time::format_description::parse_borrowed::<2>(
        "[day] [month repr:short] [year], [hour]:[minute]",
    )
    .ok()?;
    let date = date.to_offset(offset).format(&format).ok()?;
    let zone = if offset.is_utc() {
        "UTC".into()
    } else {
        let seconds = offset.whole_seconds().unsigned_abs();
        format!(
            "UTC{}{:02}:{:02}",
            if offset.is_negative() { "-" } else { "+" },
            seconds / 3600,
            seconds / 60 % 60
        )
    };
    Some(format!("{date} {zone}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_round_without_sixty_minute_or_twenty_four_hour_fields() {
        assert_eq!(duration(0.0), "0s");
        assert_eq!(duration(59.9), "59s");
        assert_eq!(duration(3599.0), "1h 0m");
        assert_eq!(duration(86399.0), "1d 0h 0m");
        assert_eq!(duration(186336.25), "2d 3h 46m");
        assert_eq!(duration(1476646.19), "17d 2h 11m");
        assert_eq!(compact(661168.5), "661k");
    }

    #[test]
    fn estimated_end_identifies_the_actual_timezone_offset() {
        let date = OffsetDateTime::from_unix_timestamp(1797638511).unwrap();
        assert_eq!(
            finish_at(date, UtcOffset::from_hms(2, 0, 0).unwrap()).unwrap(),
            "19 Dec 2026, 02:01 UTC+02:00"
        );
        assert_eq!(
            finish_at(date, UtcOffset::UTC).unwrap(),
            "19 Dec 2026, 00:01 UTC"
        );
        assert!(
            finish_at(date, UtcOffset::from_hms(0, -30, 0).unwrap())
                .unwrap()
                .ends_with("UTC-00:30")
        );
        assert_eq!(finish(&Value::Null), None);
        assert_eq!(finish(&serde_json::json!(u64::MAX)), None);
    }
}
