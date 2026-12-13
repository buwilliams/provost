//! Calendar days in one zone, the setting PROVOST_TZ: what the model's `Days`
//! asks for. The model itself knows no zones.

use chrono::{Days as ChronoDays, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use chrono_tz::Tz;
use provost_model::{Days, Ms};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneDays {
    zone: Tz,
}

impl ZoneDays {
    /// `None` unless the text is an IANA zone's name, such as "America/New_York".
    pub fn named(zone: &str) -> Option<ZoneDays> {
        zone.parse().ok().map(|zone| ZoneDays { zone })
    }

    pub fn name(&self) -> &'static str {
        self.zone.name()
    }

    /// Use the installation clock. Do not guess which occurrence of a repeated hour was meant.
    pub(crate) fn local_minute(&self, value: &str) -> Option<Ms> {
        let local = NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M").ok()?;
        self.zone.from_local_datetime(&local).single().map(|time| time.timestamp_millis())
    }

    pub(crate) fn local_time(&self, at: Ms, format: &str) -> Option<String> {
        self.zone.timestamp_millis_opt(at).single().map(|t| t.format(format).to_string())
    }

    /// The first instant of a day. Where the clocks jump over midnight, the
    /// first instant that exists that day.
    fn first_instant(&self, day: NaiveDate) -> Option<Ms> {
        let mut local = NaiveDateTime::new(day, NaiveTime::MIN);
        for _ in 0..4 {
            match self.zone.from_local_datetime(&local) {
                LocalResult::Single(instant) => return Some(instant.timestamp_millis()),
                LocalResult::Ambiguous(first, _) => return Some(first.timestamp_millis()),
                LocalResult::None => local += chrono::Duration::minutes(30),
            }
        }
        None
    }
}

fn parse(day: &str) -> Option<NaiveDate> {
    // Only "YYYY-MM-DD", as the model reads it.
    if day.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()
}

impl Days for ZoneDays {
    fn day_of(&self, ms: Ms) -> String {
        match self.zone.timestamp_millis_opt(ms) {
            LocalResult::Single(instant) | LocalResult::Ambiguous(instant, _) => instant.format("%Y-%m-%d").to_string(),
            // An instant always has one local time; chrono answers None only out of its range.
            LocalResult::None => String::new(),
        }
    }

    fn start_of(&self, day: &str) -> Option<Ms> {
        self.first_instant(parse(day)?)
    }

    fn end_of(&self, day: &str) -> Option<Ms> {
        self.first_instant(parse(day)?.checked_add_days(ChronoDays::new(1))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use provost_model::UtcDays;

    #[test]
    fn utc_agrees_with_the_models_own_days() {
        let days = ZoneDays::named("UTC").unwrap();
        for day in ["2026-03-01", "2026-03-10", "2028-02-29"] {
            assert_eq!(days.start_of(day), UtcDays.start_of(day));
            assert_eq!(days.end_of(day), UtcDays.end_of(day));
        }
        assert_eq!(days.day_of(1_772_323_200_000 - 1), "2026-02-28");
        assert_eq!(days.start_of("2026-02-30"), None);
        assert_eq!(days.start_of("2026-3-1"), None);
    }

    #[test]
    fn a_day_in_a_zone_is_as_long_as_its_clocks_make_it() {
        let days = ZoneDays::named("America/New_York").unwrap();
        // 2026-03-08: the clocks go forward, so the day has 23 hours.
        let (start, end) = (days.start_of("2026-03-08").unwrap(), days.end_of("2026-03-08").unwrap());
        assert_eq!(end - start, 23 * 3_600_000);
        assert_eq!(days.day_of(start), "2026-03-08");
        assert_eq!(days.day_of(start - 1), "2026-03-07");
        assert!(ZoneDays::named("Nowhere/At_All").is_none());
    }
}
