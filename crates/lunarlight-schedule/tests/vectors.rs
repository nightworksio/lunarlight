//! The shared vectors of `vectors/schedule/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A time is RFC 3339 in UTC with `Z`, and a zone is its name in the IANA
//! time zone database, which each implementation reads from the database it
//! has.
//!
//! - `cron/…`: `input` is `{ "text" }`, an expression. `expect` is
//!   `{ "ok": { "minute", "hour", "day", "month", "weekday", "either_day" } }`:
//!   each field's values from the least, Sunday as 0, and whether either day
//!   is enough.
//! - `fires/…`: `input` is `{ "cron", "zone", "after", "count" }`, and
//!   `expect` is `{ "ok": [ … ] }`, the first `count` instants the
//!   expression fires at after `after`, read on the zone's wall clock.
//! - `interval/…`: `input` is `{ "minutes", "after", "count" }`, and
//!   `expect` is `{ "ok": [ … ] }`, the first `count` instants after `after`
//!   that are a whole number of those minutes from the Unix epoch.
//! - `quiet/…`: `input` is `{ "window", "zone", "at" }`, a window and a list
//!   of instants. `expect` is `{ "ok": [ { "holds", "start", "end" }, … ] }`:
//!   for each instant, whether the window holds it, and the stretch of the
//!   window it is inside or comes before.
//! - `weekly/…`: `input` is `{ "window", "zone", "at" }`, a weekly window
//!   (parts joined by `;`, each days and a window or days alone) and a list
//!   of instants. `expect` is `{ "ok": { "written", "stretches" } }`: the
//!   window as it is written back, and for each instant the same answer as
//!   a `quiet/` case gives.
//! - `instant/…`: `input` is `{ "zone", "wall", "gap" }`, a wall-clock time
//!   written `YYYY-MM-DDTHH:MM:SS` and `jump` or `shift`, the directory
//!   below `instant/` named for it. `expect` is `{ "ok": … }`, the instant
//!   the time stands for in the zone, or `null` past the last instant
//!   `jiff` holds, 22:00 UTC on 30 December 9999.
//!
//! An error is its kind: `too_long`, `fields`, `shortcut`, `name`,
//! `special`, `value`, `out_of_bounds`, `backwards`, `step` and `never` for
//! an expression; `window`, `time`, `no_width` and `too_long` for a window;
//! those and `days` and `always` for a weekly window; and `interval` for an
//! interval.
//! `name`, `special`, `value`, `out_of_bounds`, `backwards` and `step` are
//! about a field, which the vector names beside the kind:
//! `{ "error": "out_of_bounds", "field": "hour" }`, the field one of
//! `minute`, `hour`, `day`, `month` and `weekday`.
//!
//! # Where the cases come from
//!
//! Every expected answer was worked out by trying each wall-clock minute in
//! turn against the zone's rules as Python's `zoneinfo` reads them, apart
//! from the field-by-field search the implementations do. The zones are
//! those whose clocks change in each way: `Europe/Amsterdam` and
//! `America/New_York` by an hour, at different times of night,
//! `Australia/Lord_Howe` by half an hour, and `Pacific/Apia`, which skipped
//! the whole of 30 December 2011. An `instant/` case was answered by
//! reading the time with `zoneinfo`'s two folds: the first of a time the
//! clocks repeat, the offset from before a gap for `shift`, and for `jump`
//! the first second whose offset is the one after. A `weekly/` case was
//! answered by placing each part on each day as instants so, and joining
//! every stretch of every part on instants, apart from the crate's joining
//! on the wall clock; whether a window holds the whole week was counted
//! minute by minute. An `interval/` case was answered by trying each second
//! after `after` in turn for one the minutes divide. `Pacific/Apia` has a Friday no one lived.

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use jiff::civil::DateTime;
    use jiff::tz::TimeZone;
    use lunarlight_schedule::{
        Cron, Error, Field, Gap, Interval, Quiet, Schedule, Stretch, Weekly, instant as placed,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fires {
        cron: String,
        zone: String,
        after: String,
        count: usize,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Every {
        minutes: u32,
        after: String,
        count: usize,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        window: String,
        zone: String,
        at: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Placed {
        zone: String,
        wall: String,
        gap: String,
    }

    /// A refusal as a vector expects it: its kind, and the field it is
    /// about where it is about one.
    fn refused(error: Error) -> Json {
        match error.field() {
            Some(field) => json!({ "error": error.kind(), "field": field.name() }),
            None => json!({ "error": error.kind() }),
        }
    }

    fn zone(name: &str) -> TimeZone {
        TimeZone::get(name).unwrap()
    }

    fn instant(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn cron(input: Json) -> Json {
        let read: Read = serde_json::from_value(input).unwrap();
        match Cron::parse(&read.text) {
            Ok(cron) => {
                let mut answer = serde_json::Map::new();
                for field in Field::ALL {
                    answer.insert(field.name().to_owned(), json!(cron.values(field)));
                }
                answer.insert("either_day".to_owned(), json!(cron.either_day()));
                json!({ "ok": answer })
            }
            Err(error) => refused(error),
        }
    }

    fn fires(input: Json) -> Json {
        let input: Fires = serde_json::from_value(input).unwrap();
        match Cron::parse(&input.cron) {
            Ok(cron) => {
                let schedule = Schedule::new(cron, zone(&input.zone));
                let times: Vec<String> = schedule
                    .fires(instant(&input.after))
                    .take(input.count)
                    .map(|at| at.to_string())
                    .collect();
                json!({ "ok": times })
            }
            Err(error) => refused(error),
        }
    }

    fn interval(input: Json) -> Json {
        let input: Every = serde_json::from_value(input).unwrap();
        match Interval::minutes(input.minutes) {
            Ok(interval) => {
                let times = interval.fires(instant(&input.after)).take(input.count);
                let times: Vec<String> = times.map(|at| at.to_string()).collect();
                json!({ "ok": times })
            }
            Err(error) => refused(error),
        }
    }

    /// For each instant of `at`, whether a window holds it, and the stretch
    /// it is in or comes before, as `stretch` and `holds` answer them.
    fn stretches(
        at: &[String],
        stretch: impl Fn(Timestamp) -> Option<Stretch>,
        holds: impl Fn(Timestamp) -> bool,
    ) -> Vec<Json> {
        at.iter()
            .map(|at| {
                let at = instant(at);
                let stretch = stretch(at).unwrap();
                assert_eq!(holds(at), stretch.holds(at));
                json!({
                    "holds": stretch.holds(at),
                    "start": stretch.start().to_string(),
                    "end": stretch.end().to_string(),
                })
            })
            .collect()
    }

    fn quiet(input: Json) -> Json {
        let input: Asked = serde_json::from_value(input).unwrap();
        match Quiet::parse(&input.window, zone(&input.zone)) {
            Ok(window) => {
                let answers = stretches(&input.at, |at| window.stretch(at), |at| window.holds(at));
                json!({ "ok": answers })
            }
            Err(error) => refused(error),
        }
    }

    fn weekly(input: Json) -> Json {
        let input: Asked = serde_json::from_value(input).unwrap();
        match Weekly::parse(&input.window, zone(&input.zone)) {
            Ok(window) => {
                let answers = stretches(&input.at, |at| window.stretch(at), |at| window.holds(at));
                json!({ "ok": { "written": window.to_string(), "stretches": answers } })
            }
            Err(error) => refused(error),
        }
    }

    fn wall(input: Json) -> Json {
        let input: Placed = serde_json::from_value(input).unwrap();
        let gap = match input.gap.as_str() {
            "jump" => Gap::Jump,
            "shift" => Gap::Shift,
            other => panic!("{other}: no such gap"),
        };
        let wall: DateTime = input.wall.parse().unwrap();
        let at = placed(&zone(&input.zone), wall, gap);
        json!({ "ok": at.map(|at| at.to_string()) })
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("cron") => cron(input),
            Some("fires") => fires(input),
            Some("interval") => interval(input),
            Some("quiet") => quiet(input),
            Some("weekly") => weekly(input),
            Some("instant") => wall(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/schedule"),
            "schedule",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
