//! The shared vectors of `vectors/sql/`, run through this crate.
//!
//! They hold what outlives a build. A client keeps the cursor of a page
//! across a deployment, so the next build of an application reads what
//! this one wrote, byte for byte. A database keeps the checksum of each
//! migration it ran for as long as it lives, and where a migration stands is
//! read from that record. And they hold what is asked of a text before a
//! database sees it: how a migration's file is named, and how a statement's
//! parameters are. The rows, and how migrations run, are what a database
//! answers, and are held by tests over one.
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
//! - `checksum/…`: `input` is `{ "text" }`, a migration's text. `expect` is
//!   `{ "ok": <text> }`, its checksum.
//! - `file/…`: `input` is `{ "file" }`, a migration's file name. `expect` is
//!   `{ "ok": { "version", "name" } }`, or `{ "error": <kind> }`: `file`
//!   where it is not named for both, and `version` where its version is none.
//! - `statement/…`: `input` is `{ "dialect", "sql", "params" }`, the dialect
//!   `sqlite` or `postgres` and the values bound, `$1` first. `expect` is
//!   `{ "ok": <text> }`, the statement as the database is handed it, or
//!   `{ "error": <kind>, "number" }`: `unbound` where it names a parameter no
//!   value is given for, and `unused` where a value is given that it does not
//!   name.
//! - `plan/…`: `input` is `{ "migrations", "recorded" }`: the program's list,
//!   each `{ "version", "name", "text" }`, and the rows of the record, each
//!   `{ "version", "name", "checksum", "state" }`. `expect` is `{ "ok": [{
//!   "version", "name", "state" }, …] }`, where each stands in the order of
//!   their versions, or `{ "error": "foreign" }` where a row records no
//!   migration.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_crypto::SharedKey;
    use lunarlight_secret::Secret;
    use lunarlight_sql::{
        Bound, CursorError, Database, Dialect, Keyset, Migration, MigrationError, Migrations,
        Migrator, SetError, SqlError, Value, checksum,
    };
    use lunarlight_store::{Leases, SqlKv};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::vectors::{Vector, hex, unhex};
    use lunarlight_testkit::{StoppedClock, StoppedTimer};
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

    /// `{ "ok": answer }`, or the error's kind.
    fn told<E>(answer: Result<Json, E>, kind: impl FnOnce(&E) -> &'static str) -> Json {
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": kind(&error) }),
        }
    }

    /// The values the list `given` writes.
    fn values(given: &Json) -> Vec<Value> {
        given.as_array().unwrap().iter().map(value).collect()
    }

    /// The values the cursor `input` names holds.
    fn read(input: &Json) -> Result<Json, CursorError> {
        let (keyset, cursor) = (keyset(input), text(input, "cursor"));
        let values = if input["as"].is_null() {
            keyset.read::<Vec<Value>>(cursor)?
        } else {
            assert_eq!(input["as"], "integer");
            let (integer,) = keyset.read::<(i64,)>(cursor)?;
            vec![Value::Integer(integer)]
        };
        Ok(values.iter().map(shown).collect())
    }

    /// The statement `input` names, as its dialect is handed it.
    fn statement(input: &Json) -> Json {
        let dialect = match text(input, "dialect") {
            "sqlite" => Dialect::Sqlite,
            dialect => {
                assert_eq!(dialect, "postgres");
                Dialect::Postgres
            }
        };
        let bound = Bound::change(text(input, "sql"), values(&input["params"]));
        match bound.statement(dialect) {
            Ok(statement) => json!({ "ok": statement.sql }),
            Err(error) => {
                let mut told = json!({ "error": error.kind() });
                if let SqlError::Unbound { number } | SqlError::Unused { number } = error {
                    told["number"] = number.into();
                }
                told
            }
        }
    }

    /// Where each migration `input` names stands, as the status of a record
    /// that holds its rows says.
    async fn plan(input: &Json) -> Json {
        let listed = |given: &Json| {
            let version = given["version"].as_i64().unwrap();
            Migration::new(version, text(given, "name"), text(given, "text")).unwrap()
        };
        let list = input["migrations"].as_array().unwrap();
        let migrations = Migrations::new("app", list.iter().map(listed)).unwrap();
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let leases = Leases::new(
            SqlKv::new(&sqlite, "leases"),
            &clock,
            Vec::new(),
            Duration::from_secs(300),
        )
        .unwrap();
        let runner = Migrator::new(&sqlite, leases, StoppedTimer::new(&clock), "vectors");
        // A status lays the record out, and the rows are written into it.
        runner.status(&migrations).await.unwrap();
        for row in input["recorded"].as_array().unwrap() {
            let values = (
                row["version"].as_i64().unwrap(),
                text(row, "name"),
                text(row, "checksum"),
                text(row, "state"),
            );
            Database::new(&sqlite)
                .change(
                    "INSERT INTO lunarlight_sql_migrations (history, version, name, checksum, state, ran_at) VALUES ('app', $1, $2, $3, $4, '2026-12-14 09:30:00')",
                    values,
                )
                .await
                .unwrap();
        }
        let status = runner.status(&migrations).await.map(|entries| {
            entries
                .iter()
                .map(|entry| {
                    json!({
                        "version": entry.version,
                        "name": entry.name,
                        "state": entry.state.name(),
                    })
                })
                .collect()
        });
        told(status, MigrationError::kind)
    }

    /// What `input` is answered, asked as its case's directory says.
    fn answered(case: &str, input: &Json) -> Json {
        let kind = case.rsplit_once('/').map(|(kind, _)| kind);
        match kind {
            Some("cursor/made") => {
                let made = keyset(input).cursor(values(&input["values"]));
                told(made.map(Json::from), |error| error.kind())
            }
            Some("cursor/read") => told(read(input), |error| error.kind()),
            Some("checksum") => json!({ "ok": checksum(text(input, "text")) }),
            Some("file") => {
                let read = Migration::from_file(text(input, "file"), "");
                let named = read.map(
                    |migration| json!({ "version": migration.version(), "name": migration.name() }),
                );
                told(named, SetError::kind)
            }
            Some("statement") => statement(input),
            _ => {
                assert_eq!(kind, Some("plan"), "{case}: no such kind of case");
                tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap()
                    .block_on(plan(input))
            }
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let ran = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/sql"),
            "sql",
            |vector: Vector| {
                let answer = answered(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(ran >= 81, "{ran}");
    }
}
