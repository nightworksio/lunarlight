//! The schedule a test's jobs run on.
//!
//! A job a test runs is due at the instants its cron expression names on
//! UTC's wall clock, which no zone's change of offset moves, so what the
//! test expects is the same wherever it runs.

use jiff::tz::TimeZone;
use lunarlight_schedule::{Cron, Error, Schedule};

/// The schedule `cron` writes, on UTC's wall clock.
///
/// ```
/// use lunarlight_testkit::schedule::utc;
///
/// let hourly = utc("0 * * * *").unwrap();
/// let after = "2026-01-01T00:30:00Z".parse().unwrap();
/// assert_eq!(hourly.next_after(after), "2026-01-01T01:00:00Z".parse().ok());
/// ```
///
/// # Errors
///
/// The [`Error`] of a `cron` that is no cron expression.
pub fn utc(cron: &str) -> Result<Schedule, Error> {
    Ok(Schedule::new(Cron::parse(cron)?, TimeZone::UTC))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_schedule_is_its_cron_on_utc_and_no_cron_is_refused() {
        let schedule = utc("*/5 * * * *").unwrap();
        assert_eq!(schedule.cron(), &Cron::parse("*/5 * * * *").unwrap());
        assert_eq!(schedule.zone(), &TimeZone::UTC);
        assert!(utc("every so often").is_err());
    }
}
