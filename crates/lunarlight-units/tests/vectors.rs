//! The shared vectors of `vectors/units/`, run through this crate.
//!
//! They hold how a count of bytes is written in decimal and in binary
//! units, and what a text a person wrote is read as, and the same of a
//! length of time and a rate. A count of bytes is
//! written as a decimal text, `"1500000000"`, since a reader of JSON in
//! some languages holds no whole number past 2⁵³.
//!
//! # The shapes
//!
//! - `write/…`: `input` is `{ "bytes", "system", "places" }`: a count of
//!   bytes, `"decimal"` or `"binary"`, and how many places after the
//!   point, from 0 to 3, one where it is left out. `expect` is
//!   `{ "ok": { "written": <text> } }`, the count in the largest unit of
//!   the system it fills, rounded to the nearest, a half up, and written
//!   in the next unit where it rounds up to a whole one of it: the number
//!   with a point and the places, a space and the unit's symbol, and a
//!   count of bytes whole, as `512 B`.
//! - `read/…`: `input` is `{ "text", "bare" }`: a size as a person writes
//!   it, and what a bare letter means, `"refused"`, `"decimal"` or
//!   `"binary"`, refused where it is left out. `expect` is
//!   `{ "ok": { "bytes": <count> } }`, to the nearest byte, a half up, or
//!   `{ "error": <kind> }`: `too_long` for a text of more than 64 bytes,
//!   `empty` for one of nothing but ASCII white space, `number` for a
//!   number that is not digits with at most one point between two of
//!   them, `ambiguous` for a symbol in another case or a bare letter the
//!   case does not say the meaning of, `unit` for any other unit, `places`
//!   for more than 18 digits after the point once the zeros at their end
//!   are left off, `partial_byte` for a fraction of a byte, and
//!   `too_large` for more than 2⁶³ − 1 bytes, in that order. A `unit`
//!   that is a slip of a symbol comes with `meant`, that symbol: the
//!   nearest within `named`'s standard budget, compared without ASCII's
//!   case, one the unit is the start of where two are equally near, and
//!   then the first of `B`, `kB` … `EB`, `KiB` … `EiB`:
//!   `{ "error": "unit", "meant": "MB" }` for `10 MBB`, and `KiB` for `Ki`.
//! - `duration/read/…`: `input` is `{ "text" }`, a length of time as a
//!   person writes it. `expect` is `{ "ok": { "milliseconds": <count> } }`,
//!   a JSON number, or `{ "error": <kind> }`: `too_long` for a text of more
//!   than 64 bytes, `empty` for one of nothing but ASCII white space,
//!   `number` for a number that is not decimal digits alone, `unit` for no
//!   unit or one that is none of `ms`, `s`, `m`, `h`, `d` and `w`,
//!   `ambiguous` for one of those in another case, and `too_large` for
//!   more than 2⁵³ − 1 milliseconds, in that order. A `unit` that is a slip
//!   of a symbol comes with `meant`, the nearest as for a size, of `s`, `m`,
//!   `h`, `d`, `w` and `ms` in that order where two are equally near.
//! - `duration/write/…`: `input` is `{ "milliseconds" }`. `expect` is
//!   `{ "ok": { "written": <text> } }`, the length in the largest unit that
//!   holds it whole, `0s` for none, or `{ "ok": null }` for more than
//!   2⁵³ − 1 milliseconds, which no language writes.
//! - `duration/decimal/…`: `input` is `{ "text", "unit" }`, a number as
//!   JSON writes one, zeros before its digits allowed, and the symbol of
//!   the unit it counts. `expect` is `{ "ok": <nanoseconds> }`, the length
//!   it counts read exactly, a part of a nanosecond a whole one, as a
//!   decimal text, or `{ "ok": null }` for a text of more than 128 bytes,
//!   one that is no such number, one below nothing, or one past 2⁶⁴
//!   seconds less a nanosecond.
//! - `rate/read/…`: `input` is `{ "text" }`, a count, a slash and a unit.
//!   `expect` is `{ "ok": { "count", "per", "written" } }`, the count, the
//!   unit's symbol and the rate as it is written, or `{ "error": <kind> }`:
//!   `too_long`, `empty`, `rate` for a text with no slash, `number` for a
//!   count that is not decimal digits alone, `unit` and `ambiguous` as for
//!   a length, `too_many` for a count of more than 2³² − 1 and `zero` for a
//!   count of none, in that order.
//! - `rate/exceeds/…`: `input` is `{ "rate", "other" }`, two rates. `expect`
//!   is `{ "ok": <bool> }`, whether the first allows more than the second
//!   over any length of time.

#[cfg(test)]
mod runner {
    use core::time::Duration;
    use lunarlight_testkit::vectors::Vector;

    use lunarlight_units::time::{self, Rate};
    use lunarlight_units::{Bare, Error, Places, System, read, write};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        bytes: String,
        system: String,
        places: Option<u8>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        text: String,
        bare: Option<String>,
    }

    fn written(input: Json) -> Json {
        let input: Written = serde_json::from_value(input).unwrap();
        let system = System::ALL
            .into_iter()
            .find(|system| system.name() == input.system)
            .unwrap();
        let places = input
            .places
            .map_or(Places::ONE, |places| Places::new(places).unwrap());
        json!({ "ok": { "written": write(input.bytes.parse().unwrap(), system, places) } })
    }

    fn read_back(input: Json) -> Json {
        let input: Read = serde_json::from_value(input).unwrap();
        let bare = input.bare.map_or(Bare::Refused, |bare| {
            Bare::ALL
                .into_iter()
                .find(|one| one.name() == bare)
                .unwrap()
        });
        match read(&input.text, bare) {
            Ok(bytes) => json!({ "ok": { "bytes": bytes.to_string() } }),
            Err(Error::Unit { meant: Some(meant) }) => json!({ "error": "unit", "meant": meant }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Length {
        milliseconds: u64,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Two {
        rate: String,
        other: String,
    }

    fn refused(error: time::Error) -> Json {
        match error {
            time::Error::Unit { meant: Some(meant) } => json!({ "error": "unit", "meant": meant }),
            error => json!({ "error": error.kind() }),
        }
    }

    fn length_read(input: Json) -> Json {
        let Text { text } = serde_json::from_value(input).unwrap();
        match time::read(&text) {
            Ok(length) => {
                let milliseconds = u64::try_from(length.as_millis()).unwrap();
                json!({ "ok": { "milliseconds": milliseconds } })
            }
            Err(error) => refused(error),
        }
    }

    fn length_written(input: Json) -> Json {
        let Length { milliseconds } = serde_json::from_value(input).unwrap();
        // A length past the most is written by no language: `null`.
        let written = time::write(Duration::from_millis(milliseconds));
        json!({ "ok": written.map(|written| json!({ "written": written })) })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Counted {
        text: String,
        unit: String,
    }

    fn length_decimal(input: Json) -> Json {
        let Counted { text, unit } = serde_json::from_value(input).unwrap();
        let unit = time::Unit::read(&unit).unwrap();
        let nanos = time::decimal(&text, unit).map(|length| length.as_nanos().to_string());
        json!({ "ok": nanos })
    }

    fn rate_read(input: Json) -> Json {
        let Text { text } = serde_json::from_value(input).unwrap();
        match Rate::read(&text) {
            Ok(rate) => json!({ "ok": {
                "count": rate.count().get(),
                "per": rate.per().name(),
                "written": rate.to_string(),
            } }),
            Err(error) => refused(error),
        }
    }

    fn exceeds(input: Json) -> Json {
        let Two { rate, other } = serde_json::from_value(input).unwrap();
        let (rate, other) = (Rate::read(&rate).unwrap(), Rate::read(&other).unwrap());
        json!({ "ok": rate.exceeds(&other) })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        let mut parts = case.split('/');
        match (parts.next(), parts.next()) {
            (Some("write"), _) => written(input),
            (Some("read"), _) => read_back(input),
            (Some("duration"), Some("read")) => length_read(input),
            (Some("duration"), Some("write")) => length_written(input),
            (Some("duration"), Some("decimal")) => length_decimal(input),
            (Some("rate"), Some("read")) => rate_read(input),
            (Some("rate"), Some("exceeds")) => exceeds(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/units"),
            "units",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
