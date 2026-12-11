//! Calendar days.
//!
//! The model reads no clock and knows no time zones. Whoever calls it says
//! which instants a calendar day runs between, through `Days`. `UtcDays` is
//! the plain case, by arithmetic; the front door gives one for his zone.

use crate::things::Ms;

/// The milliseconds in a day of 24 hours.
pub const DAY_MS: Ms = 86_400_000;

pub trait Days {
    /// The calendar day, "YYYY-MM-DD", that holds this instant.
    fn day_of(&self, ms: Ms) -> String;
    /// The first instant of that calendar day; `None` if the text is not a day.
    fn start_of(&self, day: &str) -> Option<Ms>;
    /// The first instant after that calendar day: where a Release due that day ends.
    fn end_of(&self, day: &str) -> Option<Ms>;
}

/// Calendar days in UTC.
#[derive(Debug, Clone, Copy, Default)]
pub struct UtcDays;

impl Days for UtcDays {
    fn day_of(&self, ms: Ms) -> String {
        let (year, month, day) = civil_from_days(ms.div_euclid(DAY_MS));
        format!("{year:04}-{month:02}-{day:02}")
    }

    fn start_of(&self, day: &str) -> Option<Ms> {
        let (year, month, day) = parse_day(day)?;
        Some(days_from_civil(year, month, day) * DAY_MS)
    }

    fn end_of(&self, day: &str) -> Option<Ms> {
        self.start_of(day).map(|start| start + DAY_MS)
    }
}

/// Reads "YYYY-MM-DD"; `None` unless it names a real day.
pub fn parse_day(text: &str) -> Option<(i64, i64, i64)> {
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let all_digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if !(all_digits(year) && all_digits(month) && all_digits(day)) {
        return None;
    }
    let (year, month, day) = (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
    // A day that does not exist (02-30) does not come back as itself.
    let back = civil_from_days(days_from_civil(year, month, day));
    (back == (year, month, day)).then_some((year, month, day))
}

/// Days since 1970-01-01 of a day of the Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_from_march = (month + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The day of the Gregorian calendar that is this many days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_and_its_instants() {
        assert_eq!(UtcDays.start_of("1970-01-01"), Some(0));
        assert_eq!(UtcDays.start_of("2026-03-01"), Some(1_772_323_200_000));
        assert_eq!(UtcDays.end_of("2026-03-10"), Some(1_772_323_200_000 + 10 * DAY_MS));
        assert_eq!(UtcDays.day_of(1_772_323_200_000), "2026-03-01");
        assert_eq!(UtcDays.day_of(1_772_323_200_000 - 1), "2026-02-28");
        assert_eq!(UtcDays.day_of(-1), "1969-12-31");
        assert_eq!(UtcDays.start_of("2028-02-29").map(|ms| UtcDays.day_of(ms)).as_deref(), Some("2028-02-29"));
    }

    #[test]
    fn text_that_is_not_a_day_is_refused() {
        for text in ["", "2026-3-1", "2026-02-30", "2026-13-01", "03-01-2026", "2026-03-01T00:00", "2026-03-0x"] {
            assert_eq!(UtcDays.start_of(text), None, "{text}");
        }
    }
}
