//! The shared vectors of `vectors/store/`, run through this crate.
//!
//! They hold how a fixed window of an inbound limit counts: a [`Tally`]
//! stepped by [`Tally::take`] under each way a window starts, and the
//! bytes a limiter keeps one as, which an isolate in any language reads.
//! A limit's token bucket is `lunarlight-backoff`'s, held to
//! `vectors/backoff/`.
//!
//! They hold as well how the keys under a prefix are read a page at a
//! time: the text a [`Cursor`] crosses a request as, and the [`Page`] a
//! store that reads all its keys at once cuts from them.
//!
//! # The shapes
//!
//! A window is `{ "length_ms", "holds", "starts" }`: how long each window
//! is, in milliseconds, how many requests each holds, and where each
//! starts, `aligned`, at a whole multiple of its length since 1970, or
//! `at_first`, at the request that opens it. A tally is
//! `{ "start_ms", "count", "refused" }`, as a limiter keeps it.
//!
//! - `limit/take/…`: `input` is `{ "window", "tally", "steps" }`: the
//!   tally kept before the first step, or `null` for one never written,
//!   and the requests held to it in turn, each `{ "at_ms", "cost" }`.
//!   `expect` is `{ "ok": [<step>] }`, each step
//!   `{ "admitted", "remaining", "wait_ms", "full_in_ms", "first",
//!   "tally" }`: whether the request went, what the window holds after it,
//!   how long until it would go, `null` where it never will, how long until
//!   the window holds all it holds again, whether it is the window's first
//!   refusal, and the tally after it.
//! - `limit/kept/…`: `input` is `{ "tally" }`, answered as `{ "ok": <text> }`,
//!   the bytes it is kept as; or `{ "bytes" }`, answered as
//!   `{ "ok": <tally> }`, the tally they keep, or `{ "error": "unfit" }`
//!   where they keep none.
//!
//! A key and a prefix are each a list of texts, the prefix of the whole
//! store an empty one.
//!
//! - `page/cursor/…`: `input` is `{ "prefix", "after" }`, the prefix of a
//!   listing and the key it answered last, answered as `{ "ok": <text> }`,
//!   the text the cursor is written as; or `{ "text", "under" }`, a text
//!   and the prefix a page is asked under, answered as `{ "ok": <key> }`,
//!   the key the listing goes on after. Either is `{ "error": "refused" }`
//!   where the key does not lie under the prefix, the text is no cursor,
//!   or the cursor is of another prefix.
//! - `page/cut/…`: `input` is `{ "prefix", "keys", "after", "size" }`:
//!   every key under the prefix, in any order, the text of the cursor the
//!   page is asked with or `null` for the first, and how many keys the
//!   page holds at most. `expect` is `{ "ok": { "keys", "next" } }`, the
//!   keys of the page in the order of their parts, each compared byte by
//!   byte, and the text of the cursor the next page is asked with, `null`
//!   where there is none. It is `{ "error": "no_page" }` where the size is
//!   zero or more than 1000, and `{ "error": "refused" }` as a cursor is.
//!
//! And they hold what a batch of writes made together answers, through
//! the store in memory: which write of a batch moved, and what every key
//! holds after it. A versionstamp is each store's own, so a write names
//! the one it expects by how it was read.
//!
//! - `together/…`: `input` is `{ "held", "writes" }`: the keys made
//!   before the batch, in turn, each `{ "key", "value" }`, and the writes
//!   of the batch, each `{ "set", "value", "expected" }` or
//!   `{ "delete", "expected" }`, its key under `set` or `delete`. Each
//!   value is text, kept as its UTF-8. `expected` is `held`, the
//!   versionstamp the key is held at, `absent`, none, or `other`, one the
//!   store never gave. `expect` is `{ "ok": { "written", "held" } }`, each
//!   write answered as `set`, with the versionstamp its key is read at
//!   after, or `deleted`, and every key the store holds after, in the
//!   order of their parts; or `{ "ok": { "moved", "held" } }`, the place
//!   of the write whose key was not at what it expected, counted from 0,
//!   where the store holds what it held before. It is
//!   `{ "error": "refused" }` where the batch writes a key twice, and
//!   nothing is written.
//!
//! They hold as well the bodies a remote database is asked and answers
//! with, as `remote::wire` writes and reads them. A value is written as the
//! wire writes one: `null`, `{ "integer": <decimal text> }`,
//! `{ "text" }` or `{ "bytes": <padded base64> }`. A catalog is a list of
//! `{ "name", "sql", "answers" }`, `answers` being `rows` or `changes`, of
//! a SQLite database. An answer is `{ "names", "rows", "changed" }`, the
//! count as decimal text.
//!
//! - `remote/request/…`: `input` is `{ "statements" }`, each
//!   `{ "name", "values" }`, answered as `{ "ok": <text> }`, the body.
//! - `remote/read/…`: `input` is `{ "catalog", "body", "bounds" }`, the
//!   bounds optional and each of `request_bytes`, `statements` and
//!   `values` in them too, the rest as `Bounds::new` has them. It is
//!   answered as `{ "ok": [<statement>] }`, each `{ "sql", "answers",
//!   "values" }`, or `{ "error": "refused" }`.
//! - `remote/answers/…`: `input` is `{ "answers" }`, answered as
//!   `{ "ok": <text> }`, the body.
//! - `remote/answered/…`: `input` is `{ "body", "asked", "most" }`: the
//!   body, what each statement asked for, `rows` or `changes`, and the
//!   most bytes it is read within, which is optional. It is answered as
//!   `{ "ok": [<answer>] }`, or `{ "error": "unreadable" }`.
//! - `remote/error/…`: `input` is `{ "kind", "reason", "sqlstate",
//!   "sqlite_code", "constraint" }`, the last three optional and the code
//!   a whole number, answered as `{ "ok": <text> }`, the body.
//! - `remote/failed/…`: `input` is `{ "body" }`, answered as `{ "ok":
//!   <error> }` in the shape of `remote/error/`'s input, or
//!   `{ "error": "unreadable" }`.

#![cfg(all(feature = "limit", feature = "remote"))]

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_store::{
        Cursor, FailedKind, Kv, MemoryKv, NoPage, Page, PageSize, Record, Starts, StoreError,
        Tally, Together, Versionstamp, Window, Write,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value as Json, json};

    fn number(given: &Json, key: &str) -> u64 {
        given[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{key} is no whole number"))
    }

    fn instant(ms: u64) -> Timestamp {
        Timestamp::from_millisecond(i64::try_from(ms).unwrap()).unwrap()
    }

    fn window(given: &Json) -> Window {
        let starts = match given["starts"].as_str() {
            Some("aligned") => Starts::Aligned,
            Some("at_first") => Starts::AtFirst,
            other => panic!("no window starts {other:?}"),
        };
        Window::of(Duration::from_millis(number(given, "length_ms")))
            .holds(u32::try_from(number(given, "holds")).unwrap())
            .starting(starts)
    }

    fn tally(given: &Json) -> Tally {
        let count = u32::try_from(number(given, "count")).unwrap();
        let refused = given["refused"].as_bool().unwrap();
        let kept = Tally::new(instant(number(given, "start_ms")), count, refused);
        assert_eq!(kept.start_ms(), number(given, "start_ms"));
        kept
    }

    fn shown(tally: Tally) -> Json {
        json!({ "start_ms": tally.start_ms(), "count": tally.count(), "refused": tally.refused() })
    }

    fn millis(duration: Duration) -> u64 {
        u64::try_from(duration.as_millis()).unwrap()
    }

    fn take(input: &Json) -> Json {
        let window = window(&input["window"]);
        let mut kept = match &input["tally"] {
            Json::Null => Tally::NONE,
            given => tally(given),
        };
        let steps = input["steps"].as_array().unwrap();
        let answers: Vec<Json> = steps
            .iter()
            .map(|step| {
                let now = instant(number(step, "at_ms"));
                let cost = u32::try_from(number(step, "cost")).unwrap();
                let peeked = kept.peek(window, now, cost);
                let counted = kept.take(window, now, cost);
                assert_eq!(peeked, counted, "peek answers as take does");
                json!({
                    "admitted": counted.admitted(),
                    "remaining": counted.remaining(),
                    "wait_ms": counted.wait().map(millis),
                    "full_in_ms": millis(counted.full_in()),
                    "first": counted.first(),
                    "tally": shown(kept),
                })
            })
            .collect();
        json!({ "ok": answers })
    }

    fn kept(input: &Json) -> Json {
        if let Some(given) = input.get("tally") {
            let bytes = tally(given).to_bytes().unwrap();
            return json!({ "ok": String::from_utf8(bytes).unwrap() });
        }
        let bytes = input["bytes"].as_str().unwrap();
        match Tally::from_bytes(bytes.as_bytes()) {
            Ok(read) => json!({ "ok": shown(read) }),
            Err(unfit) => {
                assert!(!format!("{unfit} {unfit:?}").contains(bytes));
                json!({ "error": "unfit" })
            }
        }
    }

    fn parts(given: &Json) -> Vec<String> {
        let parts = given.as_array().unwrap().iter();
        parts
            .map(|part| part.as_str().unwrap().to_owned())
            .collect()
    }

    /// The word a refusal is answered as, which quotes none of `quoted`: a
    /// text of a character or none is in any sentence, and is not looked
    /// for.
    fn refused(error: &StoreError, quoted: &str) -> Json {
        assert_eq!(error.failed(), FailedKind::Refused);
        let said = format!("{error} {error:?}");
        assert!(quoted.len() < 2 || !said.contains(quoted), "{said}");
        json!({ "error": "refused" })
    }

    fn cursor(input: &Json) -> Json {
        let Some(text) = input.get("text") else {
            let (prefix, after) = (parts(&input["prefix"]), parts(&input["after"]));
            return match Cursor::after(&prefix, &after) {
                Ok(cursor) => json!({ "ok": cursor.expose() }),
                Err(error) => refused(&error, ""),
            };
        };
        let text = text.as_str().unwrap();
        let read = match Cursor::read(text) {
            Ok(read) => read,
            Err(error) => return refused(&error, text),
        };
        assert_eq!(read.expose(), text, "a cursor is written as it was read");
        assert!(!format!("{read:?}").contains(text));
        match read.under(&parts(&input["under"])) {
            Ok(after) => json!({ "ok": after }),
            Err(error) => refused(&error, text),
        }
    }

    fn cut(input: &Json) -> Json {
        let prefix = parts(&input["prefix"]);
        let keys = input["keys"].as_array().unwrap();
        let keys: Vec<Vec<String>> = keys.iter().map(parts).collect();
        let size = usize::try_from(number(input, "size")).unwrap();
        let Ok(size) = PageSize::new(size) else {
            return json!({ "error": NoPage.kind() });
        };
        let after = match &input["after"] {
            Json::Null => None,
            text => match Cursor::read(text.as_str().unwrap()) {
                Ok(cursor) => Some(cursor),
                Err(error) => return refused(&error, ""),
            },
        };
        match Page::cut(&prefix, keys, after.as_ref(), size) {
            Ok(page) => {
                let next = page.next.map(|next| next.expose());
                json!({ "ok": { "keys": page.keys, "next": next } })
            }
            Err(error) => refused(&error, ""),
        }
    }

    fn now<F: std::future::Future>(future: F) -> F::Output {
        lunarlight_testkit::answered(future).unwrap()
    }

    fn text_of(given: &Json) -> Vec<u8> {
        given.as_str().unwrap().as_bytes().to_vec()
    }

    /// Every key `kv` holds, with its value as text, in the order of their
    /// parts.
    fn held(kv: &MemoryKv) -> Json {
        let pairs = now(kv.list(&[])).unwrap().into_iter().map(|pair| {
            let value = String::from_utf8(pair.value).unwrap();
            json!({ "key": pair.key, "value": value })
        });
        Json::Array(pairs.collect())
    }

    /// The write `given` asks of `kv`, which expects its key as `kv` holds
    /// it now.
    fn write(kv: &MemoryKv, given: &Json) -> Write {
        let expected = |key: &[String]| match given["expected"].as_str() {
            Some("held") => Some(now(kv.get(key)).unwrap().unwrap().versionstamp),
            Some("absent") => None,
            Some("other") => Some(Versionstamp("other".to_owned())),
            other => panic!("no write expects {other:?}"),
        };
        if let Some(key) = given.get("set") {
            let key = parts(key);
            return Write::Set {
                expected: expected(&key),
                value: text_of(&given["value"]),
                key,
            };
        }
        let key = parts(&given["delete"]);
        Write::Delete {
            expected: expected(&key).expect("a delete expects a versionstamp"),
            key,
        }
    }

    fn together(input: &Json) -> Json {
        let kv = MemoryKv::new();
        for pair in input["held"].as_array().unwrap() {
            let (key, value) = (parts(&pair["key"]), text_of(&pair["value"]));
            now(kv.set_if(&key, value, None)).unwrap().unwrap();
        }
        let writes = input["writes"].as_array().unwrap().iter();
        let writes: Vec<Write> = writes.map(|given| write(&kv, given)).collect();
        let before = held(&kv);
        let answered = match now(kv.write_together(writes.clone())) {
            Ok(answered) => answered,
            Err(error) => {
                assert_eq!(held(&kv), before, "a refused batch wrote");
                return refused(&error, "");
            }
        };
        let after = held(&kv);
        match answered {
            Together::Written(versionstamps) => {
                assert_eq!(versionstamps.len(), writes.len());
                let written: Vec<&str> = writes
                    .iter()
                    .zip(versionstamps)
                    .map(|(write, versionstamp)| match (write, versionstamp) {
                        (Write::Set { key, .. }, Some(versionstamp)) => {
                            let read = now(kv.get(key)).unwrap().unwrap();
                            assert_eq!(read.versionstamp, versionstamp);
                            "set"
                        }
                        (Write::Delete { .. }, None) => "deleted",
                        (write, answered) => panic!("{write:?} was answered {answered:?}"),
                    })
                    .collect();
                json!({ "ok": { "written": written, "held": after } })
            }
            Together::Moved { place, key } => {
                assert_eq!(after, before, "a batch that moved wrote");
                assert_eq!(writes[place].key(), key);
                json!({ "ok": { "moved": place, "held": after } })
            }
        }
    }

    fn answer_case(case: &str, input: &Json) -> Json {
        match case.split('/').take(2).collect::<Vec<_>>()[..] {
            ["limit", "take"] => take(input),
            ["limit", "kept"] => kept(input),
            ["page", "cursor"] => cursor(input),
            ["page", "cut"] => cut(input),
            ["together", _] => together(input),
            ["remote", "request"] => remote::request(input),
            ["remote", "read"] => remote::read(input),
            ["remote", "answers"] => remote::answers(input),
            ["remote", "answered"] => remote::answered(input),
            ["remote", "error"] => remote::error(input),
            ["remote", "failed"] => remote::failed(input),
            _ => panic!("{case} is no kind of case store answers"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/store"),
            "store",
            |vector: Vector| {
                let answer = answer_case(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered > 0, "vectors/store holds no case");
    }

    /// The cases of `remote/`, answered through `remote::wire`.
    mod remote {
        use lunarlight_encoding::{decode_base64, encode_base64};
        use lunarlight_store::remote::{Bounds, Catalog, wire};
        use lunarlight_store::{Answer, Answers, Dialect, FailedKind, Said, StoreError, Value};
        use serde_json::{Value as Json, json};

        fn text<'j>(given: &'j Json, key: &str) -> &'j str {
            given[key]
                .as_str()
                .unwrap_or_else(|| panic!("{key} is no text"))
        }

        fn list<'j>(given: &'j Json, key: &str) -> &'j [Json] {
            given[key]
                .as_array()
                .unwrap_or_else(|| panic!("{key} is no list"))
        }

        fn value(given: &Json) -> Value {
            if given.is_null() {
                return Value::Null;
            }
            let (kind, written) = given.as_object().unwrap().iter().next().unwrap();
            let written = written.as_str().unwrap();
            match kind.as_str() {
                "integer" => Value::Integer(written.parse().unwrap()),
                "text" => Value::Text(written.to_owned()),
                "bytes" => Value::Bytes(decode_base64(written).unwrap()),
                other => panic!("{other} is no kind of value"),
            }
        }

        fn shown(value: &Value) -> Json {
            match value {
                Value::Null => Json::Null,
                Value::Integer(integer) => json!({ "integer": integer.to_string() }),
                Value::Text(text) => json!({ "text": text }),
                Value::Bytes(bytes) => json!({ "bytes": encode_base64(bytes) }),
            }
        }

        fn asked(name: &str) -> Answers {
            match name {
                "rows" => Answers::Rows,
                "changes" => Answers::Changes,
                other => panic!("{other} is nothing a statement answers with"),
            }
        }

        const fn named(answers: Answers) -> &'static str {
            match answers {
                Answers::Rows => "rows",
                Answers::Changes => "changes",
            }
        }

        fn catalog(given: &[Json]) -> Catalog {
            given
                .iter()
                .fold(Catalog::new(Dialect::Sqlite), |catalog, allowed| {
                    let (name, sql) = (text(allowed, "name"), text(allowed, "sql"));
                    match asked(text(allowed, "answers")) {
                        Answers::Rows => catalog.query(name, sql),
                        Answers::Changes => catalog.change(name, sql),
                    }
                    .unwrap()
                })
        }

        fn bounds(given: Option<&Json>) -> Bounds {
            let mut bounds = Bounds::new();
            let Some(given) = given else {
                return bounds;
            };
            let most = |key: &str| {
                let most = given.get(key)?.as_u64().unwrap();
                Some(usize::try_from(most).unwrap())
            };
            if let Some(bytes) = most("request_bytes") {
                bounds = bounds.request_bytes(bytes);
            }
            if let Some(statements) = most("statements") {
                bounds = bounds.statements(statements);
            }
            if let Some(values) = most("values") {
                bounds = bounds.values(values);
            }
            bounds
        }

        fn answer(given: &Json) -> Answer {
            let names = list(given, "names").iter();
            let rows = list(given, "rows").iter();
            Answer {
                names: names
                    .map(|name| name.as_str().unwrap().to_owned())
                    .collect(),
                rows: rows
                    .map(|row| row.as_array().unwrap().iter().map(value).collect())
                    .collect(),
                changed: text(given, "changed").parse().unwrap(),
            }
        }

        fn answer_shown(answer: &Answer) -> Json {
            let rows: Vec<Vec<Json>> = answer
                .rows
                .iter()
                .map(|row| row.iter().map(shown).collect())
                .collect();
            json!({ "names": answer.names, "rows": rows, "changed": answer.changed.to_string() })
        }

        pub(super) fn request(input: &Json) -> Json {
            let statements: Vec<(&str, Vec<Value>)> = list(input, "statements")
                .iter()
                .map(|statement| {
                    let values = list(statement, "values").iter().map(value).collect();
                    (text(statement, "name"), values)
                })
                .collect();
            let asked = statements
                .iter()
                .map(|(name, values)| (*name, values.as_slice()));
            json!({ "ok": wire::request(asked) })
        }

        pub(super) fn read(input: &Json) -> Json {
            let body = text(input, "body").as_bytes();
            let catalog = catalog(list(input, "catalog"));
            match wire::read_request(body, &catalog, &bounds(input.get("bounds"))) {
                Ok(statements) => {
                    let read: Vec<Json> = statements
                        .iter()
                        .map(|statement| {
                            let values: Vec<Json> = statement.params.iter().map(shown).collect();
                            let answers = named(statement.answers);
                            json!({ "sql": statement.sql, "answers": answers, "values": values })
                        })
                        .collect();
                    json!({ "ok": read })
                }
                Err(error) => {
                    assert_eq!(error.failed(), FailedKind::Refused, "{error}");
                    json!({ "error": "refused" })
                }
            }
        }

        pub(super) fn answers(input: &Json) -> Json {
            let answers: Vec<Answer> = list(input, "answers").iter().map(answer).collect();
            json!({ "ok": wire::answers(&answers) })
        }

        pub(super) fn answered(input: &Json) -> Json {
            let body = text(input, "body").as_bytes();
            let asked: Vec<Answers> = list(input, "asked")
                .iter()
                .map(|name| self::asked(name.as_str().unwrap()))
                .collect();
            let most = input
                .get("most")
                .map_or(Bounds::new().most_answer_bytes(), |most| {
                    usize::try_from(most.as_u64().unwrap()).unwrap()
                });
            match wire::read_answers(body, &asked, most) {
                Some(answers) => {
                    let shown: Vec<Json> = answers.iter().map(answer_shown).collect();
                    json!({ "ok": shown })
                }
                None => json!({ "error": "unreadable" }),
            }
        }

        fn kind(name: &str) -> FailedKind {
            let kinds = [
                FailedKind::Unavailable,
                FailedKind::Refused,
                FailedKind::Unaddressed,
                FailedKind::Foreign,
                FailedKind::Standby,
            ];
            kinds
                .into_iter()
                .find(|kind| kind.name() == name)
                .unwrap_or_else(|| panic!("{name} is no kind of failure"))
        }

        pub(super) fn error(input: &Json) -> Json {
            let optional = |key: &str| input.get(key).map(|written| written.as_str().unwrap());
            let reason = text(input, "reason");
            let mut error = StoreError::new(kind(text(input, "kind")), reason);
            let code = input
                .get("sqlite_code")
                .map(|code| i32::try_from(code.as_i64().unwrap()).unwrap());
            let (sqlstate, constraint) = (optional("sqlstate"), optional("constraint"));
            if sqlstate.is_some() || code.is_some() || constraint.is_some() {
                let mut said = Said::new(reason);
                if let Some(sqlstate) = sqlstate {
                    said = said.with_sqlstate(sqlstate);
                }
                if let Some(code) = code {
                    said = said.with_sqlite_code(code);
                }
                if let Some(constraint) = constraint {
                    said = said.with_constraint(constraint);
                }
                error = error.with_said(said);
            }
            json!({ "ok": wire::error(&error) })
        }

        pub(super) fn failed(input: &Json) -> Json {
            let body = text(input, "body").as_bytes();
            let Some(error) = wire::read_error(body, Bounds::new().most_answer_bytes()) else {
                return json!({ "error": "unreadable" });
            };
            let mut shown = json!({ "kind": error.kind(), "reason": error.reason() });
            if let Some(said) = error.said() {
                if let Some(sqlstate) = said.sqlstate() {
                    shown["sqlstate"] = json!(sqlstate);
                }
                if let Some(code) = said.sqlite_code() {
                    shown["sqlite_code"] = json!(code);
                }
                if let Some(constraint) = said.constraint() {
                    shown["constraint"] = json!(constraint);
                }
            }
            json!({ "ok": shown })
        }
    }
}
