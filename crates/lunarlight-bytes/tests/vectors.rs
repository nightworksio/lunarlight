//! The shared vectors of `vectors/bytes/`, run through this crate.
//!
//! They hold what a structure's bytes read as, read in turn from the front,
//! and which read refuses them, and whether a text is written as
//! hexadecimal digits in lower case.
//!
//! # The shape
//!
//! A case of `lower-hex/` asks `is_lower_hex`: `input` is
//! `{ "lower_hex" }`, the text asked of, and `expect` is `{ "ok": <bool> }`.
//!
//! A case of `decimal/` asks `digits`, `leading_digits` and `decimal`:
//! `input` is `{ "decimal", "most" }`, the text and the bound as decimal
//! digits in a string, and `expect` is `{ "ok": { "digits", "leading",
//! "value" } }`, the value as its digits in a string, or `null`, as an
//! answer holds no integer a double does not hold exactly.
//!
//! Every other case reads a structure. `input` is `{ "hex", "reads" }`: the bytes,
//! as hex in lower case, and the reads made of them in turn. A read is
//! one of these:
//!
//! - `"byte"`, `"u16"` or `"u32"`: a number written big-endian in one, two
//!   or four bytes, answered as the number;
//! - `"u64"`: a number written big-endian in eight bytes, answered as its
//!   decimal digits in a string, as an answer holds no integer a double
//!   does not hold exactly;
//! - `{ "take": <count> }`: that many bytes, answered as hex;
//! - `"counted_u8"` or `"counted_u16"`: a field one byte or two count, its
//!   length big-endian and then that many bytes, answered as the bytes
//!   after the length, as hex;
//! - `"left"`: the bytes not read yet, as hex, which are left where they
//!   are;
//! - `"end"`: nothing may follow, answered as `null`.
//!
//! `expect` is `{ "ok": [<answer>, …] }`, an answer for each read in turn,
//! or `{ "error": <kind> }` for the first read that is refused: `short`
//! where fewer bytes are left than it names, a field's length included,
//! and `trailing` where `end` finds bytes left.

#[cfg(test)]
mod runner {
    use lunarlight_bytes::{Error, Reader, decimal, digits, is_lower_hex, leading_digits};
    use lunarlight_testkit::vectors::{self, Vector};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        hex: String,
        reads: Vec<Read>,
    }

    /// The input of a case of `lower-hex/`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        lower_hex: String,
    }

    /// The input of a case of `decimal/`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Decimal {
        decimal: String,
        most: String,
    }

    fn read_decimal(input: Json) -> Json {
        let asked: Decimal = serde_json::from_value(input).unwrap();
        let most: u64 = asked.most.parse().unwrap();
        json!({ "ok": {
            "digits": digits(&asked.decimal),
            "leading": leading_digits(&asked.decimal),
            "value": decimal(&asked.decimal, most).map(|value| value.to_string()),
        } })
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Read {
        Named(String),
        Taken(Take),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Take {
        take: usize,
    }

    fn hex(bytes: &[u8]) -> Json {
        json!(vectors::hex(bytes))
    }

    fn one(reader: &mut Reader<'_>, read: &Read) -> Result<Json, Error> {
        Ok(match read {
            Read::Taken(Take { take }) => hex(reader.take(*take)?),
            Read::Named(name) => match name.as_str() {
                "byte" => json!(reader.byte()?),
                "u16" => json!(reader.u16()?),
                "u32" => json!(reader.u32()?),
                "u64" => json!(reader.u64()?.to_string()),
                "counted_u8" => hex(reader.counted_u8()?),
                "counted_u16" => hex(reader.counted_u16()?),
                "left" => hex(reader.left()),
                "end" => {
                    reader.end()?;
                    Json::Null
                }
                _ => panic!("no read named {name}"),
            },
        })
    }

    fn answer(input: Json) -> Json {
        let input: Input = serde_json::from_value(input).unwrap();
        let bytes = vectors::unhex(&input.hex).unwrap();
        let mut reader = Reader::new(&bytes);
        let read: Result<Vec<Json>, Error> = input
            .reads
            .iter()
            .map(|read| one(&mut reader, read))
            .collect();
        match read {
            Ok(answers) => json!({ "ok": answers }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/bytes"),
            "bytes",
            |vector: Vector| {
                let answered = if vector.case.starts_with("lower-hex/") {
                    let asked: Asked = serde_json::from_value(vector.input).unwrap();
                    json!({ "ok": is_lower_hex(&asked.lower_hex) })
                } else if vector.case.starts_with("decimal/") {
                    read_decimal(vector.input)
                } else {
                    answer(vector.input)
                };
                (vector.expect, answered)
            },
        )
        .unwrap();
    }
}
