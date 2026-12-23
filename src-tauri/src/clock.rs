//! Calendar days in KickTrack's product timezone, `Europe/Berlin`.
//!
//! Kickbase publishes market values at 22:00 German time, so days must not
//! depend on the timezone the computer is set to.

use time::{Date, Duration, Month, OffsetDateTime, UtcOffset, Weekday};

/// Hour of the daily market value refresh.
const REFRESH_HOUR: u8 = 22;

#[derive(Debug, Clone, Copy)]
pub struct BerlinTime(OffsetDateTime);

impl BerlinTime {
    pub fn now() -> Self {
        Self::from_utc(OffsetDateTime::now_utc())
    }

    fn from_utc(utc: OffsetDateTime) -> Self {
        let summer = clock_change(utc.year(), Month::March)
            .zip(clock_change(utc.year(), Month::October))
            .is_some_and(|(start, end)| (start..end).contains(&utc));
        let offset = UtcOffset::from_whole_seconds(if summer { 7_200 } else { 3_600 })
            .unwrap_or(utc.offset());
        Self(utc.to_offset(offset))
    }

    pub fn today(&self) -> String {
        self.day(0)
    }

    /// Calendar day relative to today as `YYYY-MM-DD`.
    pub fn day(&self, offset: i64) -> String {
        let date = self.0.date().saturating_add(Duration::days(offset));
        format!(
            "{:04}-{:02}-{:02}",
            date.year(),
            u8::from(date.month()),
            date.day()
        )
    }

    /// `YYYY-MM-DD HH:MM:SS`, the format SQLite uses.
    pub fn timestamp(&self) -> String {
        let (hour, minute, second) = self.0.time().as_hms();
        format!("{} {hour:02}:{minute:02}:{second:02}", self.today())
    }

    /// Whether today's market value refresh is through.
    pub fn is_refreshed(&self) -> bool {
        self.0.hour() >= REFRESH_HOUR
    }

    /// Day of the next refresh.
    pub fn next_refresh_day(&self) -> String {
        self.day(i64::from(self.is_refreshed()))
    }

    /// Day of the last completed refresh.
    pub fn last_refresh_day(&self) -> String {
        self.day(i64::from(self.is_refreshed()) - 1)
    }
}

/// The EU changes its clocks on the last Sunday of March and October, 01:00 UTC.
fn clock_change(year: i32, month: Month) -> Option<OffsetDateTime> {
    let last_day = Date::from_calendar_date(year, month, 31).ok()?;
    let since_sunday = match last_day.weekday() {
        Weekday::Sunday => 0,
        day => i64::from(day.number_from_monday()),
    };
    let sunday = last_day - Duration::days(since_sunday);
    Some(sunday.with_hms(1, 0, 0).ok()?.assume_utc())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn berlin(utc: &str) -> BerlinTime {
        BerlinTime::from_utc(
            OffsetDateTime::parse(utc, &time::format_description::well_known::Rfc3339)
                .expect("time"),
        )
    }

    #[test]
    fn day_changes_at_german_midnight() {
        assert_eq!(berlin("2026-12-22T22:59:59Z").today(), "2026-12-22");
        assert_eq!(berlin("2026-12-22T23:30:00Z").today(), "2026-12-23");
        assert_eq!(berlin("2026-07-01T22:30:00Z").today(), "2026-07-02");
        assert_eq!(berlin("2026-12-31T23:30:00Z").day(-1), "2026-12-31");
    }

    #[test]
    fn follows_the_european_clock_changes() {
        for (utc, local) in [
            ("2026-03-29T00:59:59Z", "2026-03-29 01:59:59"),
            ("2026-03-29T01:00:00Z", "2026-03-29 03:00:00"),
            ("2026-10-25T00:59:59Z", "2026-10-25 02:59:59"),
            ("2026-10-25T01:00:00Z", "2026-10-25 02:00:00"),
            ("2027-03-28T01:00:00Z", "2027-03-28 03:00:00"),
            // The last day of the month is a Sunday itself.
            ("2027-10-31T00:59:59Z", "2027-10-31 02:59:59"),
            ("2027-10-31T01:00:00Z", "2027-10-31 02:00:00"),
        ] {
            assert_eq!(berlin(utc).timestamp(), local);
        }
    }

    #[test]
    fn refresh_days_switch_at_22_00() {
        let before = berlin("2026-12-22T20:59:59Z");
        assert_eq!(before.next_refresh_day(), "2026-12-22");
        assert_eq!(before.last_refresh_day(), "2026-12-21");
        let after = berlin("2026-12-22T21:00:00Z");
        assert_eq!(after.next_refresh_day(), "2026-12-23");
        assert_eq!(after.last_refresh_day(), "2026-12-22");
    }
}
