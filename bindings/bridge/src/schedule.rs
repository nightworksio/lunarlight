//! When a cron expression or an interval fires and whether a quiet window
//! holds, the first and the last read on the wall clock of a zone.
//!
//! A [`Zone`] is a host's time zone, made once and kept: from the bytes of
//! its file in the time zone database, which a host that has one hands over,
//! or, in a build with the feature `zones`, by its name from the database
//! the build carries, about 230 KB of it. Everything else is a text a person
//! wrote and an instant, asked of a zone.
//!
//! An instant crosses as an [`Instant`], and a time on a wall clock is
//! `YYYY-MM-DDTHH:MM:SS`. A stretch of a window is `{ "holds", "start", "end"
//! }`: whether the instant it is asked for is in it, the first instant in it
//! and the first after it. Where there is no stretch to come, its `start` and
//! its `end` are `null`.
//!
//! A refusal is a [`Failure`] of the crate's kind, such as `out_of_bounds`
//! or `window`, with the `field` of the expression it is about in its detail
//! where it is about one, and nothing of the text.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use lunarlight_schedule::{Cron, Error, Field, Gap, Interval, Quiet, Schedule, Stretch, Weekly};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::failure::{Failure, written};
use crate::instant::Instant;
use crate::object::read_object;

/// The most instants one call answers: a host that wants more asks again
/// after the last.
pub const MOST_FIRES: usize = 1000;

/// How long a time on a wall clock is, written to the second.
const WALL: usize = "YYYY-MM-DDTHH:MM:SS".len();

/// A time zone.
#[derive(Debug, Clone)]
pub struct Zone(TimeZone);

/// When an expression is asked to fire, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Firing {
    cron: String,
    after: Instant,
    count: usize,
}

/// When an interval is asked to fire, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Every {
    minutes: i64,
    after: Instant,
    count: usize,
}

/// A window and the instants it is asked about, as a host writes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Windowed {
    window: String,
    at: Vec<Instant>,
}

/// A time on a wall clock, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placed {
    wall: String,
    gap: String,
}

impl Zone {
    /// The zone the database this build carries names `name`, such as
    /// `Europe/Amsterdam`, in any case.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where it names none, which quotes
    /// nothing of the name.
    #[cfg(feature = "zones")]
    pub fn named(name: &str) -> Result<Self, Failure> {
        TimeZone::get(name).map(Self).map_err(|_| {
            Failure::new(
                Failure::REQUEST,
                "the time zone database names no such zone",
            )
        })
    }

    /// The zone whose file in the time zone database, in the format of RFC
    /// 9636, is `bytes`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where they are no such file.
    pub fn tzif(bytes: &[u8]) -> Result<Self, Failure> {
        TimeZone::tzif("", bytes)
            .map(Self)
            .map_err(|_| Failure::new(Failure::REQUEST, "the bytes are no time zone's file"))
    }

    /// The first instants an expression fires at after another: `firing`
    /// writes `{ "cron", "after", "count" }`, and the answer is a JSON list
    /// of as many instants, or fewer where there are no more before the end
    /// of the year 9999.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the crate's kind for an expression that is none, and
    /// of kind `request` where `firing` is not JSON of its shape or asks for
    /// more than [`MOST_FIRES`].
    pub fn fires(&self, firing: &str) -> Result<String, Failure> {
        let given: Firing = read_object(firing)?;
        let cron = Cron::parse(&given.cron).map_err(refused)?;
        let schedule = Schedule::new(cron, self.0.clone());
        first(schedule.fires(given.after.timestamp()), given.count)
    }

    /// The stretch of a window of every day that each instant is in or comes
    /// before: `asked` writes `{ "window", "at" }`, a window as
    /// `22:00-07:00` and a list of instants, and the answer is a JSON list of
    /// a stretch for each. A window is checked where it is asked about none.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the crate's kind for a window that is none, and of
    /// kind `request` where `asked` is not JSON of its shape.
    pub fn quiet(&self, asked: &str) -> Result<String, Failure> {
        let given: Windowed = read_object(asked)?;
        let window = Quiet::parse(&given.window, self.0.clone()).map_err(refused)?;
        Ok(written(&stretches(&given.at, |at| window.stretch(at))))
    }

    /// The same of a window of chosen days of the week, written as
    /// `Mon-Fri 22:00-07:00; Sat-Sun`: `{ "written", "stretches" }`, the
    /// window as every language writes it and a stretch for each instant.
    ///
    /// # Errors
    ///
    /// As [`quiet`](Self::quiet).
    pub fn weekly(&self, asked: &str) -> Result<String, Failure> {
        let given: Windowed = read_object(asked)?;
        let window = Weekly::parse(&given.window, self.0.clone()).map_err(refused)?;
        let stretches = stretches(&given.at, |at| window.stretch(at));
        Ok(written(
            &json!({ "written": window.to_string(), "stretches": stretches }),
        ))
    }

    /// The instant a time on the zone's wall clock stands for, or nothing
    /// past the last instant there is: `placed` writes `{ "wall", "gap" }`,
    /// where `gap` says what a time the clocks skip stands for, `jump` the
    /// instant they jump over it and `shift` the time as far past the jump
    /// as it is past the start of the gap.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `placed` is not JSON of its
    /// shape, or its `wall` or its `gap` is none.
    pub fn instant(&self, placed: &str) -> Result<Option<Instant>, Failure> {
        let given: Placed = read_object(placed)?;
        let gap = match given.gap.as_str() {
            "jump" => Gap::Jump,
            "shift" => Gap::Shift,
            _ => {
                return Err(Failure::new(
                    Failure::REQUEST,
                    "a gap is read as `jump` or as `shift`",
                ));
            }
        };
        let wall = wall(&given.wall)?;
        Ok(lunarlight_schedule::instant(&self.0, wall, gap).map(Instant::cut_up))
    }
}

/// The expression `text`, read: `{ "minute", "hour", "day", "month",
/// "weekday", "either_day" }`, the values of each field from the least,
/// Sunday as 0, and whether a day either of its two days names is enough.
///
/// # Errors
///
/// A [`Failure`] of the crate's kind for a text that is no expression, with
/// the `field` it is about in its detail where it is about one.
pub fn cron(text: &str) -> Result<String, Failure> {
    let cron = Cron::parse(text).map_err(refused)?;
    let mut read = Map::new();
    for field in Field::ALL {
        read.insert(field.name().to_owned(), json!(cron.values(field)));
    }
    read.insert("either_day".to_owned(), json!(cron.either_day()));
    Ok(written(&read))
}

/// The first instants an interval fires at after another, which no zone has a
/// say in: `asked` writes `{ "minutes", "after", "count" }`, and the answer is
/// a JSON list as [`Zone::fires`]' is. An interval is checked where it is
/// asked for no instant.
///
/// # Errors
///
/// A [`Failure`] of kind `interval` for one of no minute or of more than a
/// year of them, and of kind `request` as [`Zone::fires`] has it.
pub fn interval(asked: &str) -> Result<String, Failure> {
    let given: Every = read_object(asked)?;
    // What a `u32` does not hold is no interval either.
    let every = Interval::minutes(u32::try_from(given.minutes).unwrap_or(0)).map_err(refused)?;
    first(every.fires(given.after.timestamp()), given.count)
}

/// The first `count` of `fires`, as a JSON list.
fn first(fires: impl Iterator<Item = Timestamp>, count: usize) -> Result<String, Failure> {
    if count > MOST_FIRES {
        return Err(Failure::new(
            Failure::REQUEST,
            format_args!("at most {MOST_FIRES} instants are answered at once"),
        ));
    }
    let fires: Vec<Instant> = fires.take(count).map(Instant::cut_up).collect();
    Ok(written(&fires))
}

/// The stretch `stretch` answers for each instant of `at`.
fn stretches(at: &[Instant], stretch: impl Fn(Timestamp) -> Option<Stretch>) -> Vec<Value> {
    at.iter()
        .map(|at| {
            let at = at.timestamp();
            let stretch = stretch(at);
            json!({
                "holds": stretch.is_some_and(|stretch| stretch.holds(at)),
                "start": stretch.map(|stretch| Instant::cut_up(stretch.start())),
                "end": stretch.map(|stretch| Instant::cut_up(stretch.end())),
            })
        })
        .collect()
}

/// The time on a wall clock `text` writes, as `YYYY-MM-DDTHH:MM:SS` alone.
/// `jiff` reads more as one and leaves out what it does not hold: an offset
/// or a zone, which names another time than the one asked about, a day with
/// no time, and a 60th second. So it is what it is written as, or refused.
fn wall(text: &str) -> Result<DateTime, Failure> {
    let read: Option<DateTime> = text.parse().ok();
    read.filter(|wall| text.len() == WALL && wall.to_string() == text)
        .ok_or_else(|| {
            Failure::new(
                Failure::REQUEST,
                "a time on a wall clock is written as YYYY-MM-DDTHH:MM:SS",
            )
        })
}

/// A refusal of the crate's, as a host is told it.
fn refused(error: Error) -> Failure {
    let failure = Failure::new(error.kind(), error).said_by(&error);
    match error.field() {
        Some(field) => failure.with("field", field.name()),
        None => failure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{instant, instants_alone};

    /// A zone two hours ahead of UTC all year, as its file has it: the
    /// header of version 1 with one type of time, the same of version 2, and
    /// the rule after the last change, which is none.
    fn two_hours_ahead() -> Vec<u8> {
        let block = |version: u8| {
            let mut block = b"TZif".to_vec();
            block.push(version);
            block.extend([0; 15]);
            // How many of each there are: no UT or standard marks, no leap
            // seconds, no changes, one type and four bytes of its name.
            for count in [0_u32, 0, 0, 0, 1, 4] {
                block.extend(count.to_be_bytes());
            }
            block.extend(7200_i32.to_be_bytes());
            block.extend([0, 0]);
            block.extend(b"EET\0");
            block
        };
        let mut file = block(b'2');
        file.extend(block(b'2'));
        file.extend(b"\nEET-2\n");
        file
    }

    fn zone() -> Zone {
        Zone::tzif(&two_hours_ahead()).unwrap()
    }

    /// The kind and the message `result` is refused with.
    fn told<T: std::fmt::Debug>(result: Result<T, Failure>) -> (&'static str, String) {
        let failure = result.unwrap_err();
        (failure.kind, failure.message)
    }

    #[test]
    fn a_zone_is_read_from_its_file() {
        let after = instant("2026-01-01T00:30:00Z");
        let firing = json!({ "cron": "30 2 * * *", "after": after, "count": 2 });
        let fires = ["2026-01-02T00:30:00Z", "2026-01-03T00:30:00Z"].map(instant);
        assert_eq!(
            zone().fires(&firing.to_string()),
            Ok(json!(fires).to_string())
        );
        assert_eq!(
            told(Zone::tzif(b"Europe/Amsterdam")),
            ("request", "the bytes are no time zone's file".to_owned())
        );
    }

    #[cfg(feature = "zones")]
    #[test]
    fn a_zone_is_named_by_the_database_the_build_carries() {
        let amsterdam = Zone::named("Europe/Amsterdam").unwrap();
        let placed = |gap: &str| {
            let placed = json!({ "wall": "2026-03-29T02:30:00", "gap": gap });
            amsterdam
                .instant(&placed.to_string())
                .unwrap()
                .map(|at| json!(at))
        };
        assert_eq!(placed("jump"), Some(json!(instant("2026-03-29T01:00:00Z"))));
        assert_eq!(
            placed("shift"),
            Some(json!(instant("2026-03-29T01:30:00Z")))
        );
        assert_eq!(
            told(Zone::named("Europe/Hush")),
            (
                "request",
                "the time zone database names no such zone".to_owned()
            )
        );
    }

    #[test]
    fn no_more_instants_are_answered_than_the_most() {
        let count = |count: usize| {
            let firing = json!({ "cron": "* * * * *", "after": instant("2026-01-01T00:00:00Z"), "count": count });
            zone().fires(&firing.to_string())
        };
        let most: Vec<Instant> = serde_json::from_str(&count(MOST_FIRES).unwrap()).unwrap();
        assert_eq!(most.len(), MOST_FIRES);
        assert_eq!(count(0).as_deref(), Ok("[]"));
        assert_eq!(
            told(count(MOST_FIRES + 1)),
            (
                "request",
                "at most 1000 instants are answered at once".to_owned()
            )
        );
    }

    #[test]
    fn an_interval_is_checked_where_it_is_asked_for_no_instant() {
        let every = |minutes: i64, count: usize| {
            let asked = json!({ "minutes": minutes, "after": instant("2026-01-01T00:00:00Z"), "count": count });
            interval(&asked.to_string())
        };
        let fires = ["2026-01-01T01:30:00Z", "2026-01-01T03:00:00Z"].map(instant);
        assert_eq!(every(90, 2), Ok(json!(fires).to_string()));
        assert_eq!(every(525_600, 0).as_deref(), Ok("[]"));
        for minutes in [i64::MIN, -1, 0, 525_601, 1 << 32, (1 << 32) + 1] {
            assert_eq!(told(every(minutes, 0)).0, "interval", "{minutes}");
        }
        assert_eq!(told(every(1, MOST_FIRES + 1)).0, "request");
        assert_eq!(told(interval("{}")).0, "request");
    }

    #[test]
    fn a_window_is_checked_where_it_is_asked_about_no_instant() {
        assert_eq!(
            zone()
                .quiet(r#"{ "window": "22:00-07:00", "at": [] }"#)
                .as_deref(),
            Ok("[]")
        );
        let weekly = zone().weekly(r#"{ "window": "sat-SUN", "at": [] }"#);
        assert_eq!(
            weekly.as_deref(),
            Ok(r#"{"stretches":[],"written":"Sat-Sun"}"#)
        );
        assert_eq!(
            told(zone().quiet(r#"{ "window": "22:00", "at": [] }"#)).0,
            "window"
        );
        assert_eq!(
            told(zone().weekly(r#"{ "window": "Mon-Sun", "at": [] }"#)).0,
            "always"
        );
    }

    #[test]
    fn a_window_with_no_stretch_to_come_holds_nothing() {
        let asked = json!({ "window": "12:00-13:00", "at": [Instant::LAST] });
        assert_eq!(
            zone().quiet(&asked.to_string()).as_deref(),
            Ok(r#"[{"end":null,"holds":false,"start":null}]"#)
        );
    }

    #[test]
    fn what_is_asked_of_a_zone_is_asked_at_instants_and_at_no_bare_count() {
        instants_alone(|after| {
            let firing = json!({ "cron": "* * * * *", "after": after, "count": 1 });
            zone().fires(&firing.to_string())
        });
        instants_alone(|after| {
            let asked = json!({ "minutes": 1, "after": after, "count": 1 });
            interval(&asked.to_string())
        });
        for window in ["22:00-07:00", "Mon-Fri 22:00-07:00"] {
            instants_alone(|at| {
                let asked = json!({ "window": window, "at": [at] });
                zone().weekly(&asked.to_string())
            });
        }
        instants_alone(|at| {
            let asked = json!({ "window": "22:00-07:00", "at": [at] });
            zone().quiet(&asked.to_string())
        });
    }

    #[test]
    fn what_is_no_time_is_the_callers_mistake() {
        for wall in [
            "hush",
            "2026-01-01",
            "2026-01-01 00:00:00",
            "2026-01-01T00:00",
            "2026-01-01T00:00:00Z",
            "2026-01-01T00:00:00+05:00",
            "2026-01-01T00:00:00[Asia/Tokyo]",
            "2026-01-01T00:00:00.5",
            "2026-01-01T00:00:60",
        ] {
            let placed = json!({ "wall": wall, "gap": "jump" }).to_string();
            assert_eq!(
                told(zone().instant(&placed)).1,
                "a time on a wall clock is written as YYYY-MM-DDTHH:MM:SS",
                "{wall}"
            );
        }
        assert_eq!(
            told(zone().instant(r#"{ "wall": "2026-01-01T00:00:00", "gap": "hush" }"#)).1,
            "a gap is read as `jump` or as `shift`"
        );
        for refused in [
            told(zone().fires(r#"["* * * * *", "2026-01-01T00:00:00Z", 1]"#)),
            told(zone().quiet("{}")),
            told(zone().weekly("{}")),
            told(zone().instant("{}")),
        ] {
            assert_eq!(refused.0, "request");
        }
    }

    #[test]
    fn a_refusal_names_the_field_it_is_about_where_it_is_about_one() {
        let hour = cron("0 24 * * *").unwrap_err();
        assert_eq!(
            (hour.kind, &hour.detail["field"]),
            ("out_of_bounds", &json!("hour"))
        );
        let fields = cron("0 0").unwrap_err();
        assert_eq!(fields.kind, "fields");
        assert!(fields.detail.is_empty());
    }
}
