//! The shared vectors of `vectors/sql/`, run through this crate.
//!
//! They hold the cursor of a page, byte for byte: a client keeps one
//! across a deployment, so the next build of an application reads what
//! this one wrote. The statements, the rows and the migrations are what a
//! database answers, and are held by tests over one.
//!
//! # The shapes
//!
//! A cursor is made and read by a query's name, `query`, under `key`, the
//! bytes of an HMAC-SHA256's key in hexadecimal. A value is `null`,
//! `{ "integer": <text> }`, a signed integer of 64 bits in decimal digits,
//! `{ "text": <text> }`, or `{ "hex": <text> }`, bytes in hexadecimal.
//!
//! - `cursor/made/…`: `input` is `{ "key", "query", "values" }`, the values
//!   the last row of a page is ordered by. `expect` is `{ "ok": <text> }`,
//!   the cursor, or `{ "error": "long" }` where it would be longer than
//!   1024 characters.
//! - `cursor/read/…`: `input` is `{ "key", "query", "cursor" }`, and
//!   `"as": "integer"` where the query is ordered by one integer. `expect`
//!   is `{ "ok": [<value>, …] }`, or `{ "error": <kind> }`: `long`,
//!   `unreadable` where it is no cursor, `forged` where its tag does not
//!   hold for the key and the query, and `unfit` where it holds and its
//!   values are not what a cursor writes, or not one integer where the
//!   query reads one.

#[cfg(test)]
mod runner {
    use lunarlight_crypto::SharedKey;
    use lunarlight_secret::Secret;
    use lunarlight_sql::{CursorError, Keyset, Value};
    use lunarlight_testkit::vectors::{Vector, hex, unhex};
    use serde_json::{Value as Json, json};

    /// The text `given` holds at `key`.
    fn text<'a>(given: &'a Json, key: &str) -> &'a str {
        let found = given[key].as_str();
        assert!(found.is_some(), "{key} is no text in {given}");
        found.unwrap_or_default()
    }

    /// The value a vector writes as `given`.
    fn value(given: &Json) -> Value {
        if given.is_null() {
            Value::Null
        } else if given["integer"].is_string() {
            Value::Integer(text(given, "integer").parse().unwrap())
        } else if given["hex"].is_string() {
            Value::Bytes(unhex(text(given, "hex")).unwrap())
        } else {
            Value::Text(text(given, "text").to_owned())
        }
    }

    /// `value`, as a vector writes it.
    fn shown(value: &Value) -> Json {
        match value {
            Value::Null => Json::Null,
            Value::Integer(integer) => json!({ "integer": integer.to_string() }),
            Value::Text(text) => json!({ "text": text }),
            Value::Bytes(bytes) => json!({ "hex": hex(bytes) }),
        }
    }

    /// The pages of the query `input` names, under its key.
    fn keyset(input: &Json) -> Keyset {
        let key = Secret::named("CURSOR_KEY", unhex(text(input, "key")).unwrap());
        Keyset::new(SharedKey::new(key).unwrap(), text(input, "query"), 20, 100)
    }

    /// What `input` is answered, asked as its case's directory says.
    fn answered(case: &str, input: &Json) -> Result<Json, CursorError> {
        let keyset = keyset(input);
        if case.starts_with("cursor/made/") {
            let values: Vec<Value> = input["values"]
                .as_array()
                .unwrap()
                .iter()
                .map(value)
                .collect();
            return keyset.cursor(values).map(Json::from);
        }
        assert!(
            case.starts_with("cursor/read/"),
            "{case}: no such kind of case"
        );
        let cursor = text(input, "cursor");
        let values = if input["as"].is_null() {
            keyset.read::<Vec<Value>>(cursor)?
        } else {
            assert_eq!(input["as"], "integer", "{case}");
            let (integer,) = keyset.read::<(i64,)>(cursor)?;
            vec![Value::Integer(integer)]
        };
        Ok(values.iter().map(shown).collect())
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let ran = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/sql"),
            "sql",
            |vector: Vector| {
                let answer = match answered(&vector.case, &vector.input) {
                    Ok(answer) => json!({ "ok": answer }),
                    Err(error) => json!({ "error": error.kind() }),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(ran >= 30, "{ran}");
    }
}
