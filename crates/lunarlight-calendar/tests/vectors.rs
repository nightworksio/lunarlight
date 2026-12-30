//! The shared vectors of `vectors/calendar/`, run through this crate.
//!
//! # The shape
//!
//! A case's directory says what it asks, and its input is a list, each of
//! whose items is answered in turn:
//!
//! - `days/…`: `input` is `{ "dates": [[<year>, <month>, <day>], …] }`, and
//!   each date is answered as the days from 1 January 1970 to it,
//!   negative before it, or `null` for a month or a day the year does not
//!   have; a count past ±(2⁵³ − 1), which only a year past those the
//!   TypeScript package counts reaches, is `{ "$integer": "<decimal>" }`;
//! - `civil/…`: `input` is `{ "days": [<count>, …] }`, and each count of
//!   days from 1 January 1970 is answered as the date it is, `[<year>,
//!   <month>, <day>]`;
//! - `days_in/…`: `input` is `{ "months": [[<year>, <month>], …] }`, and
//!   each is answered as the days of that month, 0 for a month there is
//!   not;
//! - `leap/…`: `input` is `{ "years": [<year>, …] }`, and each year is
//!   answered as whether it is a leap year, whose February has 29 days;
//! - `weekday/…`: `input` is `{ "days": [<count>, …] }`, and each count of
//!   days from 1 January 1970 is answered as the day of the week it is,
//!   from 0 for Monday to 6 for Sunday.
//!
//! `expect` is `{ "ok": [<answer>, …] }`, an answer for each item in turn.
//! No case is refused: every count names a date and a weekday, and every
//! year and month a number of days.
//!
//! The vectors below `days/past-the-package/` and `civil/past-the-package/`
//! are this crate's alone: they ask of years past the 24 trillion either
//! way the TypeScript package counts exactly in doubles, and of the counts
//! where this crate meets the bounds of an `i64` and saturates.

#[cfg(test)]
mod runner {
    use lunarlight_calendar::{civil, days, days_in, leap, weekday};
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value as Json, json};

    /// The largest count a double holds with every one below it, past which
    /// a vector writes a count as a tagged string.
    const EXACT: u64 = 1 << 53;

    /// The list under `key` of `input`, each item read as `T`.
    fn list<T: serde::de::DeserializeOwned>(input: &Json, key: &str) -> Vec<T> {
        serde_json::from_value(input[key].clone()).unwrap()
    }

    /// A count of days as a vector writes it: a number a double holds,
    /// and past it the decimal digits under `$integer`.
    fn count(count: i64) -> Json {
        if count.unsigned_abs() < EXACT {
            json!(count)
        } else {
            json!({ "$integer": count.to_string() })
        }
    }

    fn answer_case(case: &str, input: &Json) -> Json {
        let answers: Vec<Json> = match case.split('/').next() {
            Some("days") => list::<(i64, i64, i64)>(input, "dates")
                .into_iter()
                .map(|(year, month, day)| days(year, month, day).map_or(Json::Null, count))
                .collect(),
            Some("civil") => list::<i64>(input, "days")
                .into_iter()
                .map(|count| json!(civil(count)))
                .collect(),
            Some("days_in") => list::<(i64, i64)>(input, "months")
                .into_iter()
                .map(|(year, month)| json!(days_in(year, month)))
                .collect(),
            Some("leap") => list::<i64>(input, "years")
                .into_iter()
                .map(|year| json!(leap(year)))
                .collect(),
            Some("weekday") => list::<i64>(input, "days")
                .into_iter()
                .map(|count| json!(weekday(count)))
                .collect(),
            _ => panic!("{case}: no such kind of case"),
        };
        json!({ "ok": answers })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/calendar"),
            "calendar",
            |vector: Vector| {
                let answer = answer_case(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered >= 22);
    }
}
