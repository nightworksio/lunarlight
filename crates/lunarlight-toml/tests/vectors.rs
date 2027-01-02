//! The shared vectors of `vectors/toml/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `limits`, where an input has it, is `{ "bytes", "lines" }`, each left
//! out for its default: a mebibyte, and a hundred thousand lines. A
//! vector's case says what is asked, by its first directory.
//!
//! - `read/…`: `{ "text" }`, and `{ "settings" }`, every value the file
//!   sets that is no table and no item of an array, in the order the file
//!   sets them, each `{ "path", "value" }`: `path` a list of steps, an
//!   item of an array of tables its index from `0`, and `value` a TOML
//!   value or `null` for one of no type every language reads alike, a
//!   float, a date, a time, or an array that holds one. A TOML value is
//!   one of `{ "text" }`, `{ "integer" }`, `{ "bool" }`, `{ "list":
//!   [<value>, …] }`, `{ "table": [{ "key", "value" }, …] }`, a table's
//!   keys in their order, and `{ "inline": [{ "key", "value" }, …] }`, a
//!   table set in braces wherever it goes, which no file is read as; an
//!   integer is a JSON number from -(2^53 - 1) to 2^53 - 1, which every
//!   language's JSON reader holds exactly, and its decimal text past
//!   them.
//! - `get/…`: `{ "text", "path" }`, and the TOML value at the path, or
//!   `null`: a table its keys in the order the file names them, an array
//!   of tables a list of its tables.
//! - `keys/…`: `{ "text", "path" }`, and the keys of the table at the
//!   path, in the order the file names them, or `null` where it names no
//!   table.
//! - `len/…`: `{ "text", "path" }`, and how many items the array or the
//!   array of tables at the path holds, or `null` where it names neither.
//! - `span/…`: `{ "text", "path" }`, and `{ "start", "end" }`, the bytes
//!   the value at the path is written in, empty at the first byte that
//!   names a table no one value writes, or `null` where the path names
//!   nothing.
//! - `set/…` and `put/…`: `{ "text", "path", "typed" }`, `typed` a TOML
//!   value, and the text the file is once it is set: by `set` only where
//!   the file has a value at the path, by `put` with the keys on the way
//!   added. A case that writes a value may have `lists` too, a count:
//!   `typed` is then within that many lists, each its one item, so that a
//!   value as deep as the bound is written in fewer levels than a JSON
//!   reader takes.
//! - `insert/…`: `{ "text", "path", "key", "typed" }`, and the text the
//!   file is once the table at the path has the key.
//! - `insert_at/…`: `{ "text", "path", "index", "key", "typed" }`, and the
//!   text the file is once the table at the path has the key at that
//!   index among its members, in the order the file names them.
//! - `remove/…`: `{ "text", "path" }`, and the text the file is without
//!   what the path names.
//! - `rename/…`: `{ "text", "path", "key" }`, and the text the file is
//!   once what the path names has the key.
//! - `push/…`: `{ "text", "path", "typed" }`, and the text the file is
//!   once the array or the array of tables at the path has the value as
//!   its last item.
//! - `clear/…`: `{ "text", "path" }`, and the text the file is once the
//!   table at the path holds no key.
//! - `splice/…`: `{ "text", "path", "from", "from_path" }`, and the text
//!   the file is once the table at `from_path` of the TOML file `from`,
//!   read within the default limits, is spliced in at the path.
//! - `comment/…`: `{ "text", "path", "comment" }`, and the text the file
//!   is once the comment is written above what the path names.
//! - `sectioned/…`: `{ "text", "path" }`, and whether the file writes
//!   what the path names as sections under headers, `true`, or on a key's
//!   line, `false`, or `null` where it names nothing.
//! - `quoted/…`: `{ "text" }`, any text, and the TOML basic string it is
//!   written as, on one line between double quotes.
//! - `bare/…`: `{ "text" }`, a word written without quotes, and the TOML
//!   value it holds, a boolean or an integer, or `null` for any other
//!   word.
//! - `spelt/…`: `{ "text" }`, a word written without quotes, and what it
//!   is where it is spelt as TOML spells one: `"bool"`, `"integer"`,
//!   `"float"`, `"offset_date_time"`, `"local_date_time"`, `"local_date"`
//!   or `"local_time"`, or `null` for any other word.
//! - `spelling/…`: `{ "text" }`, and `true` where every value the file
//!   writes without quotes is spelt as TOML spells one; the first that is
//!   not is refused as `toml`, at its first byte.
//! - `refused/…`: `{ "text", "span", "message" }`, what a TOML reader
//!   refused `text` for: `span` is `{ "start", "end" }`, the bytes it
//!   names, or `null` where it names none, and `message` its words. It is
//!   always answered with a refusal, its kind the reason the message says.
//! - `setting/…`: `{ "text", "path" }`, a setting of `text` a program
//!   refuses by a check of its own, `path` its key path as a list of
//!   steps, an item of an array its index from `0`. It is always answered
//!   with a refusal, `refused_setting`, at the place the setting is
//!   written: where the file leaves it out, the deepest table or array on
//!   its path the file writes, or the start of the file.
//!
//! A refusal is expected as `{ "error", "at", "line" }`: its kind, the
//! byte from 0 and the line from 1 it is at, in the text that was read or,
//! for a change past the bounds or one the text it would make is refused
//! for, in the text it would make. Both are left out where a TOML reader
//! named no place. The kinds are `too_large`,
//! `too_many_lines`, `no_path`, `mismatch`, `key_exists`, for a path of
//! the file a section is spliced from `no_source` and `source_mismatch`,
//! at a place in that file's text, for a TOML
//! reader's refusal `toml`, `duplicate_key`, `unknown_field`,
//! `missing_field`, `duplicate_field`, `invalid_type`, `invalid_value`,
//! `invalid_length` and `unknown_variant`, and for a program's
//! `refused_setting`.
//!
//! - `where/…`: a refusal, asked as the case named by the directory after
//!   `where/` asks, `where/set/…` as `set/…`. What is asked is where the
//!   refusal is, so all of that is the answer, and a key path, which is a
//!   list, may be in it: `{ "ok": { "error", "at", "line", "column", "path"
//!   } }`, each `null` where there is none, the column from 1 in characters on its line, and `path` the key path
//!   of the setting it is about, or `null` where it is about none; it
//!   holds an item of an array as its index from `0`. A line ends at
//!   `\n`, a `\r` before it part of the end. A refusal of a TOML reader,
//!   and a program's of a setting, answers `fix` too: the sentence that says
//!   how to put it right, one for each of those kinds.

#[cfg(test)]
mod runner {
    use lunarlight_testkit::vectors::{Vector, error_on_line};
    use lunarlight_toml::{Error, Limits, Spelt, Toml, Value, bare, quoted, spelt};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};
    use std::ops::Range;

    /// Everything a vector of any kind hands over; each kind reads its own.
    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: Option<String>,
        limits: Option<Bounds>,
        key: Option<String>,
        path: Option<Json>,
        /// Where among a table's members a key is inserted.
        index: Option<usize>,
        /// A value of a type, set, put, inserted or pushed.
        typed: Option<Json>,
        /// How many lists, each its one item, the value is within.
        lists: Option<usize>,
        /// The bytes a TOML reader's refusal names, `null` for none.
        span: Option<Span>,
        /// What a TOML reader said.
        message: Option<String>,
        /// The TOML file a table is spliced from.
        from: Option<String>,
        /// The path of the table spliced from it.
        from_path: Option<Json>,
        /// A comment written above a setting.
        comment: Option<String>,
    }

    /// The bytes a TOML reader's refusal names.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct Span {
        start: usize,
        end: usize,
    }

    impl Span {
        const fn range(self) -> Range<usize> {
            self.start..self.end
        }
    }

    /// The bounds a vector reads within.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: Option<usize>,
        lines: Option<usize>,
    }

    impl Input {
        fn limits(&self) -> Limits {
            let mut limits = Limits::new();
            if let Some(bounds) = self.limits {
                if let Some(bytes) = bounds.bytes {
                    limits = limits.bytes(bytes);
                }
                if let Some(lines) = bounds.lines {
                    limits = limits.lines(lines);
                }
            }
            limits
        }

        fn text(&self) -> &str {
            self.text.as_deref().expect("the case has a text")
        }

        fn given(field: Option<&String>, name: &str) -> String {
            field
                .cloned()
                .unwrap_or_else(|| panic!("the case has a {name}"))
        }
    }

    /// The answer, or the refusal as its kind, and the byte and the line it
    /// is at where it is at one.
    fn answered(answer: Result<Json, Error>) -> Json {
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => {
                let mut refusal = error_on_line(error.kind(), error.line());
                if let Some(at) = error.at() {
                    refusal["at"] = json!(at);
                }
                refusal
            }
        }
    }

    /// The answer to a case of `where/`: all of where `error` is, with the
    /// fix it carries where it carries one.
    fn refused(error: &Error) -> Json {
        let mut fields = json!({
            "error": error.kind(), "at": error.at(), "line": error.line(),
            "column": error.column(), "path": error.path(),
        });
        if let Some(fix) = error.fix() {
            fields["fix"] = json!(fix.english());
        }
        json!({ "ok": fields })
    }

    /// A TOML value, as a vector writes one.
    fn value(held: &Value) -> Json {
        match held {
            Value::Text(text) => json!({ "text": text }),
            Value::Integer(number) if number.unsigned_abs() < 1 << 53 => {
                json!({ "integer": number })
            }
            Value::Integer(number) => json!({ "integer": number.to_string() }),
            Value::Bool(flag) => json!({ "bool": flag }),
            Value::List(items) => {
                json!({ "list": items.iter().map(value).collect::<Vec<_>>() })
            }
            Value::Table(members) => json!({ "table": entries(members) }),
            Value::Inline(members) => json!({ "inline": entries(members) }),
        }
    }

    /// A TOML table's entries, as a vector writes them.
    fn entries(members: &[(String, Value)]) -> Vec<Json> {
        members
            .iter()
            .map(|(key, held)| json!({ "key": key, "value": value(held) }))
            .collect()
    }

    /// The TOML value a vector writes.
    fn typed(json: &Json) -> Value {
        let (kind, held) = json
            .as_object()
            .and_then(|object| object.iter().next())
            .expect("a value is an object of one key");
        match kind.as_str() {
            "text" => Value::Text(held.as_str().expect("text").to_owned()),
            "integer" => Value::Integer(
                held.as_i64()
                    .or_else(|| held.as_str().and_then(|text| text.parse().ok()))
                    .expect("an integer"),
            ),
            "bool" => Value::Bool(held.as_bool().expect("a boolean")),
            "list" => Value::List(held.as_array().expect("a list").iter().map(typed).collect()),
            "table" | "inline" => {
                let members = held
                    .as_array()
                    .expect("a table's entries")
                    .iter()
                    .map(|entry| {
                        let key = entry["key"].as_str().expect("a key").to_owned();
                        (key, typed(&entry["value"]))
                    })
                    .collect();
                if kind == "inline" {
                    Value::Inline(members)
                } else {
                    Value::Table(members)
                }
            }
            other => panic!("no TOML value {other}"),
        }
    }

    fn steps(path: &Json) -> Vec<String> {
        path.as_array()
            .expect("a path is a list")
            .iter()
            .map(|step| step.as_str().expect("a step is text").to_owned())
            .collect()
    }

    /// The answer to a vector of `case`, as a vector holds it: for a case
    /// of `where/`, the refusal it asks for with all of where it is.
    fn answer(case: &str, input: &Input) -> Json {
        let kind = |case: &str| case.split('/').next().unwrap_or_default().to_owned();
        let Some(asked) = case.strip_prefix("where/") else {
            return answered(asking(&kind(case), input));
        };
        match asking(&kind(asked), input) {
            Ok(answer) => panic!("{case} asks for a refusal, and was answered {answer}"),
            Err(error) => refused(&error),
        }
    }

    /// What `how`, the directory that names what a case asks, answers for
    /// `input`.
    fn asking(how: &str, input: &Input) -> Result<Json, Error> {
        let path = || steps(input.path.as_ref().expect("the case has a path"));
        match how {
            "quoted" => return Ok(json!(quoted(input.text()))),
            "bare" => return Ok(json!(bare(input.text()).as_ref().map(value))),
            "spelt" => return Ok(json!(spelt(input.text()).map(Spelt::name))),
            "refused" => {
                let message = Input::given(input.message.as_ref(), "message");
                return Err(Error::refused(
                    input.text(),
                    input.span.map(Span::range),
                    &message,
                ));
            }
            "setting" => return Err(Error::setting(input.text(), &path())),
            _ => {}
        }
        let mut file = Toml::read(input.text(), input.limits())?;
        match how {
            "read" => {
                let settings: Vec<Json> = file
                    .settings()
                    .map(|(path, held)| json!({ "path": path, "value": held.as_ref().map(value) }))
                    .collect();
                return Ok(json!({ "settings": settings }));
            }
            "get" => return Ok(json!(file.get(&path()).as_ref().map(value))),
            "keys" => return Ok(json!(file.keys(&path()))),
            "len" => return Ok(json!(file.len(&path()))),
            "span" => {
                let span = file.span(&path());
                return Ok(json!(
                    span.map(|span| json!({ "start": span.start, "end": span.end }))
                ));
            }
            "sectioned" => return Ok(json!(file.sectioned(&path()))),
            "spelling" => {
                file.spelling()?;
                return Ok(json!(true));
            }
            "remove" => file.remove(&path())?,
            "rename" => file.rename(&path(), &Input::given(input.key.as_ref(), "key"))?,
            "clear" => file.clear(&path())?,
            "comment" => {
                file.comment(&path(), &Input::given(input.comment.as_ref(), "comment"))?;
            }
            "splice" => {
                let from = Toml::read(&Input::given(input.from.as_ref(), "from"), Limits::new())?;
                let from_path = steps(input.from_path.as_ref().expect("the case has a from_path"));
                file.splice(&path(), &from, &from_path)?;
            }
            _ => {
                let new = typed(input.typed.as_ref().expect("the case has a value"));
                let new =
                    (0..input.lists.unwrap_or(0)).fold(new, |item, _| Value::List(vec![item]));
                match how {
                    "set" => file.set(&path(), &new)?,
                    "put" => file.put(&path(), &new)?,
                    "push" => file.push(&path(), &new)?,
                    "insert" => {
                        file.insert(&path(), &Input::given(input.key.as_ref(), "key"), &new)?;
                    }
                    "insert_at" => {
                        let index = input.index.expect("the case has an index");
                        let key = Input::given(input.key.as_ref(), "key");
                        file.insert_at(&path(), index, &key, &new)?;
                    }
                    other => panic!("no kind of case {other}"),
                }
            }
        }
        Ok(json!(file.text()))
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/toml"),
            "toml",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    #[test]
    fn an_input_reads_within_the_bounds_it_names_and_the_defaults_for_the_rest() {
        assert_eq!(Input::default().limits(), Limits::new());
        let named = |bytes, lines| Input {
            limits: Some(Bounds { bytes, lines }),
            ..Input::default()
        };
        assert_eq!(named(None, None).limits(), Limits::new());
        assert_eq!(named(Some(9), None).limits(), Limits::new().bytes(9));
        assert_eq!(named(None, Some(2)).limits(), Limits::new().lines(2));
        assert_eq!(
            named(Some(9), Some(2)).limits(),
            Limits::new().bytes(9).lines(2)
        );
    }
}
