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
//! - `quiet/…`: `input` is `{ "window", "zone", "at" }`, a window and a list
//!   of instants. `expect` is `{ "ok": [ { "holds", "start", "end" }, … ] }`:
//!   for each instant, whether the window holds it, and the stretch of the
//!   window it is inside or comes before.
//!
//! An error is its kind: `too_long`, `fields`, `shortcut`, `name`,
//! `special`, `value`, `out_of_bounds`, `backwards`, `step` and `never` for
//! an expression; `window`, `time`, `no_width` and `too_long` for a window.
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
//! the whole of 30 December 2011.

#[cfg(test)]
mod directory {
    //! `vectors/schedule/`, read when the test runs.

    /// Every vector of `vectors/schedule/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/schedule");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use jiff::tz::TimeZone;
    use lunarlight_schedule::{Cron, Error, Field, Quiet, Schedule};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::directory;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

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
    struct Asked {
        window: String,
        zone: String,
        at: Vec<String>,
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

    fn quiet(input: Json) -> Json {
        let input: Asked = serde_json::from_value(input).unwrap();
        match Quiet::parse(&input.window, zone(&input.zone)) {
            Ok(window) => {
                let answers: Vec<Json> = input
                    .at
                    .iter()
                    .map(|at| {
                        let at = instant(at);
                        let stretch = window.stretch(at).unwrap();
                        assert_eq!(window.holds(at), stretch.holds(at));
                        json!({
                            "holds": stretch.holds(at),
                            "start": stretch.start().to_string(),
                            "end": stretch.end().to_string(),
                        })
                    })
                    .collect();
                json!({ "ok": answers })
            }
            Err(error) => refused(error),
        }
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("cron") => cron(input),
            Some("fires") => fires(input),
            Some("quiet") => quiet(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "schedule");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
