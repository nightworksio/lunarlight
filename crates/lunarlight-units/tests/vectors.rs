//! The shared vectors of `vectors/units/`, run through this crate.
//!
//! They hold how a count of bytes is written in decimal and in binary
//! units, and what a text a person wrote is read as. A count of bytes is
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

#[cfg(test)]
mod runner {
    use lunarlight_testkit::vectors::Vector;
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

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("write") => written(input),
            Some("read") => read_back(input),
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
