//! The shared vectors of `vectors/config/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `limits`, where an input has it, is `{ "bytes", "lines", "tags" }`, each
//! left out for its default: a mebibyte, a hundred thousand lines, and a
//! YAML file's tags refused; `tags` `true` reads a tagged scalar. A
//! vector's case says what is asked, by its first two directories.
//!
//! - `dotenv/read/…`: `input` is `{ "text" }`, and `expect` is `{ "ok": {
//!   "settings" } }`, every setting in the order the file has them, each `{
//!   "key", "value", "refers" }`.
//! - `dotenv/set/…`, `dotenv/put/…` and `dotenv/insert/…`: `{ "text",
//!   "key", "value" }`; `dotenv/remove/…`: `{ "text", "key" }`; and
//!   `dotenv/rename/…`: `{ "text", "key", "to" }`. Each answers the text
//!   the file is once it is edited, by `set` only where the file sets the
//!   key, by `put` with it added where it does not, and by `insert` only
//!   where it does not.
//! - `ini/read/…`: `{ "text" }`, and `{ "sections", "settings" }`: the name
//!   of every section header in order, `null` for `General`, and every
//!   setting, each `{ "section", "key", "value" }`, `section` `null` for
//!   none and `key` with its groups parted by `/`. A value is one of `{
//!   "text" }`, `{ "list": [<value>, …] }`, `{ "bytes_hex" }`, `{ "rect":
//!   [x, y, width, height] }`, `{ "size": [width, height] }`, `{ "point":
//!   [x, y] }`, `{ "invalid": true }` and `{ "kept" }`.
//! - `ini/set/…`, `ini/put/…` and `ini/insert/…`: `{ "text", "section",
//!   "key", "value" }`, `value` text, or `typed` in its place, a value as
//!   above; `ini/remove/…`: `{ "text", "section", "key" }`; and
//!   `ini/rename/…`: `{ "text", "section", "key", "to" }`. Each answers the
//!   text, as the `.env` edits do.
//! - `path/dotted/…`: `{ "path" }`, and its steps.
//! - `path/get/…`: `{ "format", "text", "path" }`, `format` one of `yaml`,
//!   `ini`, `dotenv` and `toml` and `path` a list of steps, and the value
//!   as text or `null`.
//! - `path/set/…`: `{ "format", "text", "path", "value" }`, and the text.
//! - `region/…`: `{ "opens", "closes", "note", "text" }`, `note` left out
//!   for none, and for `put/` an `owner` and a `body`, which answers the
//!   text; for `within/` an `owner`, which answers the body or `null`; for
//!   `without/` an `owner`, which answers the text or `null`; for
//!   `carried/` a `desired` text, which answers the text; and for
//!   `owners/` nothing more, which answers `{ "owners", "holds" }`.
//! - `ours/mark/…`: `{ "prefix", "text" }`, and the marked text.
//! - `ours/check/…`: `{ "prefix", "text" }`, and `{ "standing" }`, one of
//!   `ours`, `changed` and `unmarked`, with `rest` for `ours`.
//! - `toml/read/…`: `{ "text" }`, and `{ "settings" }`, every value the
//!   file sets that is no table and no item of an array, in the order the
//!   file sets them, each `{ "path", "value" }`: `path` a list of steps, an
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
//! - `toml/get/…`: `{ "text", "path" }`, and the TOML value at the path,
//!   or `null`: a table its keys in the order the file names them, an
//!   array of tables a list of its tables.
//! - `toml/set/…` and `toml/put/…`: `{ "text", "path", "typed" }`,
//!   `typed` a TOML value, and the text the file is once it is set: by
//!   `set` only where the file has a value at the path, by `put` with the
//!   keys on the way added.
//! - `toml/insert/…`: `{ "text", "path", "key", "typed" }`, and the text
//!   the file is once the table at the path has the key.
//! - `toml/insert_at/…`: `{ "text", "path", "index", "key", "typed" }`,
//!   and the text the file is once the table at the path has the key at
//!   that index among its members, in the order the file names them.
//! - `toml/remove/…`: `{ "text", "path" }`, and the text the file is
//!   without what the path names.
//! - `toml/rename/…`: `{ "text", "path", "key" }`, and the text the file
//!   is once what the path names has the key.
//! - `toml/push/…`: `{ "text", "path", "typed" }`, and the text the file
//!   is once the array or the array of tables at the path has the value
//!   as its last item.
//! - `toml/clear/…`: `{ "text", "path" }`, and the text the file is once
//!   the table at the path holds no key.
//! - `toml/splice/…`: `{ "text", "path", "from", "from_path" }`, and the
//!   text the file is once the table at `from_path` of the TOML file
//!   `from`, read within the default limits, is spliced in at the path.
//! - `toml/comment/…`: `{ "text", "path", "comment" }`, and the text the
//!   file is once the comment is written above what the path names.
//! - `toml/sectioned/…`: `{ "text", "path" }`, and whether the file
//!   writes what the path names as sections under headers, `true`, or on
//!   a key's line, `false`, or `null` where it names nothing.
//! - `toml/refused/…`: `{ "text", "span", "message" }`, what a TOML reader
//!   refused `text` for: `span` is `{ "start", "end" }`, the bytes it
//!   names, or `null` where it names none, and `message` its words. It is
//!   always answered with a refusal, its kind the reason the message says.
//! - `toml/setting/…`: `{ "text", "path" }`, a setting of `text` a program
//!   refuses by a check of its own, `path` its key path as a list of
//!   steps, an item of an array its index from `0`. It is always answered
//!   with a refusal, `refused_setting`, at the place the setting is
//!   written: where the file leaves it out, the deepest table or array on
//!   its path the file writes, or the start of the file.
//!
//! - `php/get/…`: `{ "text", "path" }`, and the PHP value at the path, the
//!   array the file returns for the empty path, or `null`. A PHP value is
//!   one of `{ "text" }`, `{ "array": [{ "key", "value" }, …] }`, each
//!   element in the order PHP holds them, `key` `null` where PHP gives it
//!   one that is not known before the file runs, and `{ "expression": true
//!   }`, which no value is written as.
//! - `php/set/…` and `php/put/…`: `{ "text", "path", "typed" }`, `typed` a
//!   PHP value, `key` `null` for an element written with no key, and the
//!   text the file is once it is set, as the TOML edits are.
//! - `php/insert/…`: `{ "text", "path", "key", "typed" }`;
//!   `php/insert_at/…`: `{ "text", "path", "index", "key", "typed" }`;
//!   `php/remove/…`: `{ "text", "path" }`; and `php/rename/…`: `{ "text",
//!   "path", "key" }`. Each answers the text, as the TOML edits do.
//!
//! A refusal is answered as `{ "ok": { "error", "at", "line" } }`: its
//! kind, the byte from 0 and the line from 1 it is at, in the text that was
//! read or, for a change past the bounds or one the text it would make is
//! refused for, in the text it would make, and
//! `null` for both where what was asked is the reason or a TOML reader
//! named no place. The kinds are `too_large`, `too_many_lines`,
//! `line_break`, `key`, `path`, `no_path`, `mismatch`, `key_exists`,
//! `marks`, `body`, `unclosed`, `nested`,
//! those `lunarlight-yaml` names, for a PHP file's `php`, `php_too_deep`,
//! `php_no_array` and `php_expression`, for a TOML reader's refusal `toml`,
//! `duplicate_key`, `unknown_field`, `missing_field`, `duplicate_field`,
//! `invalid_type`, `invalid_value`, `invalid_length` and `unknown_variant`,
//! and for a program's `refused_setting`. A refusal of a TOML reader,
//! and a program's of a setting, answers `fix` too: the sentence that
//! says how to put it right, one for each of those kinds.
//!
//! - `where/…`: a refusal, asked as the case named by the directories
//!   after `where/` asks, `where/dotenv/set/…` as `dotenv/set/…`, and
//!   answered with where it is in full: `{ "ok": { "error", "at", "line",
//!   "column", "path" } }`, the column from 1 in characters on its line,
//!   and `path` the key path of the setting it is about, as `path/get/…`
//!   names one, or `null` where it is about none; a TOML file's holds an
//!   item of an array as its index from `0`. A YAML file's lines end at
//!   `\n`, `\r\n` and a lone `\r`; the other formats' at `\n`, a `\r`
//!   before it part of the end.

#[cfg(test)]
mod runner {
    use lunarlight_config::ini::Value as IniValue;
    use lunarlight_config::php::Value as PhpValue;
    use lunarlight_config::toml::Value as TomlValue;
    use lunarlight_config::{
        Dotenv, Error, Format, Ini, Limits, Marker, Php, Regions, Standing, Toml, path,
    };
    use lunarlight_testkit::vectors::{Vector, hex, unhex};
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
        value: Option<String>,
        /// The section of an INI case, `null` for none.
        #[serde(default)]
        section: Json,
        format: Option<String>,
        path: Option<Json>,
        opens: Option<String>,
        closes: Option<String>,
        note: Option<String>,
        owner: Option<String>,
        /// The key a key is renamed to.
        to: Option<String>,
        /// Where among a table's members a key is inserted.
        index: Option<usize>,
        body: Option<String>,
        desired: Option<String>,
        prefix: Option<String>,
        /// A value of a type for an INI or a TOML file, in place of
        /// `value`'s text.
        typed: Option<Json>,
        /// The bytes a TOML reader's refusal names, `null` for none.
        span: Option<Span>,
        /// What a TOML reader said.
        message: Option<String>,
        /// The TOML file a table is spliced from.
        from: Option<String>,
        /// The path of the table spliced from it.
        from_path: Option<Json>,
        /// A comment written above a TOML setting.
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
        /// Whether a YAML file's tagged scalars are read.
        tags: Option<bool>,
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
                if let Some(tags) = bounds.tags {
                    limits = limits.yaml(lunarlight_yaml::Options::new().tags(tags));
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

        fn regions(&self, limits: Limits) -> Result<Regions, Error> {
            let opens = Self::given(self.opens.as_ref(), "opens");
            let closes = Self::given(self.closes.as_ref(), "closes");
            let regions = Regions::new(&opens, &closes)?.limits(limits);
            match &self.note {
                Some(note) => regions.noting(note),
                None => Ok(regions),
            }
        }
    }

    /// The answer, or the refusal as its kind, the byte and the line it
    /// is at, `null` where what was asked is the reason.
    fn answered(answer: Result<Json, Error>) -> Json {
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => refused(
                &error,
                json!({ "error": error.kind(), "at": error.at(), "line": error.line() }),
            ),
        }
    }

    /// A refusal answered as `fields`, with the fix it carries where it
    /// carries one.
    fn refused(error: &Error, mut fields: Json) -> Json {
        if let (Some(fix), Some(object)) = (error.fix(), fields.as_object_mut()) {
            object.insert("fix".to_owned(), json!(fix));
        }
        json!({ "ok": fields })
    }

    /// An INI value, as a vector writes one.
    fn ini_value(value: &IniValue) -> Json {
        match value {
            IniValue::Text(text) => json!({ "text": text }),
            IniValue::List(items) => {
                json!({ "list": items.iter().map(ini_value).collect::<Vec<_>>() })
            }
            IniValue::Bytes(bytes) => json!({ "bytes_hex": hex(bytes) }),
            IniValue::Rect(x, y, width, height) => json!({ "rect": [x, y, width, height] }),
            IniValue::Size(width, height) => json!({ "size": [width, height] }),
            IniValue::Point(x, y) => json!({ "point": [x, y] }),
            IniValue::Invalid => json!({ "invalid": true }),
            IniValue::Kept(text) => json!({ "kept": text }),
        }
    }

    /// The INI value a vector writes.
    fn ini_typed(json: &Json) -> IniValue {
        let (kind, held) = json
            .as_object()
            .and_then(|object| object.iter().next())
            .expect("a value is an object of one key");
        let said = || held.as_str().expect("text").to_owned();
        let numbers: Vec<i32> = held
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(Json::as_i64)
                    .map(|number| i32::try_from(number).expect("32 bits"))
                    .collect()
            })
            .unwrap_or_default();
        match (kind.as_str(), numbers.as_slice()) {
            ("text", _) => IniValue::Text(said()),
            ("kept", _) => IniValue::Kept(said()),
            ("list", _) => IniValue::List(
                held.as_array()
                    .expect("a list")
                    .iter()
                    .map(ini_typed)
                    .collect(),
            ),
            ("bytes_hex", _) => IniValue::Bytes(unhex(&said()).expect("hex")),
            ("rect", &[x, y, width, height]) => IniValue::Rect(x, y, width, height),
            ("size", &[width, height]) => IniValue::Size(width, height),
            ("point", &[x, y]) => IniValue::Point(x, y),
            ("invalid", _) => IniValue::Invalid,
            (other, _) => panic!("no value {other}"),
        }
    }

    /// A TOML value, as a vector writes one.
    fn toml_value(value: &TomlValue) -> Json {
        match value {
            TomlValue::Text(text) => json!({ "text": text }),
            TomlValue::Integer(number) if number.unsigned_abs() < 1 << 53 => {
                json!({ "integer": number })
            }
            TomlValue::Integer(number) => json!({ "integer": number.to_string() }),
            TomlValue::Bool(flag) => json!({ "bool": flag }),
            TomlValue::List(items) => {
                json!({ "list": items.iter().map(toml_value).collect::<Vec<_>>() })
            }
            TomlValue::Table(entries) => json!({ "table": toml_entries(entries) }),
            TomlValue::Inline(entries) => json!({ "inline": toml_entries(entries) }),
        }
    }

    /// A TOML table's entries, as a vector writes them.
    fn toml_entries(entries: &[(String, TomlValue)]) -> Vec<Json> {
        entries
            .iter()
            .map(|(key, value)| json!({ "key": key, "value": toml_value(value) }))
            .collect()
    }

    /// The TOML value a vector writes.
    fn toml_typed(json: &Json) -> TomlValue {
        let (kind, held) = json
            .as_object()
            .and_then(|object| object.iter().next())
            .expect("a value is an object of one key");
        match kind.as_str() {
            "text" => TomlValue::Text(held.as_str().expect("text").to_owned()),
            "integer" => TomlValue::Integer(
                held.as_i64()
                    .or_else(|| held.as_str().and_then(|text| text.parse().ok()))
                    .expect("an integer"),
            ),
            "bool" => TomlValue::Bool(held.as_bool().expect("a boolean")),
            "list" => TomlValue::List(
                held.as_array()
                    .expect("a list")
                    .iter()
                    .map(toml_typed)
                    .collect(),
            ),
            "table" | "inline" => {
                let entries = held
                    .as_array()
                    .expect("a table's entries")
                    .iter()
                    .map(|entry| {
                        let key = entry["key"].as_str().expect("a key").to_owned();
                        (key, toml_typed(&entry["value"]))
                    })
                    .collect();
                if kind == "inline" {
                    TomlValue::Inline(entries)
                } else {
                    TomlValue::Table(entries)
                }
            }
            other => panic!("no TOML value {other}"),
        }
    }

    fn format(name: &str) -> Format {
        match name {
            "yaml" => Format::Yaml,
            "ini" => Format::Ini,
            "dotenv" => Format::Dotenv,
            "toml" => Format::Toml,
            "php" => Format::Php,
            other => panic!("no format {other}"),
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
        let Some(asked) = case.strip_prefix("where/") else {
            let kind: Vec<&str> = case.splitn(3, '/').take(2).collect();
            return answered(asking(&kind, case, input));
        };
        let kind: Vec<&str> = asked.splitn(3, '/').take(2).collect();
        match asking(&kind, case, input) {
            Ok(answer) => panic!("{case} asks for a refusal, and was answered {answer}"),
            Err(error) => refused(
                &error,
                json!({
                    "error": error.kind(), "at": error.at(), "line": error.line(),
                    "column": error.column(), "path": error.path(),
                }),
            ),
        }
    }

    /// What `kind`, the two directories that name what a case asks, answers
    /// for `input`.
    fn asking(kind: &[&str], case: &str, input: &Input) -> Result<Json, Error> {
        let limits = input.limits();
        let value = || Input::given(input.value.as_ref(), "value");
        match kind {
            ["dotenv", "read"] => Dotenv::read(input.text(), limits).map(|file| {
                let settings: Vec<Json> = file
                    .settings()
                    .map(|(key, value)| {
                        json!({ "key": key, "value": value.text(), "refers": value.refers() })
                    })
                    .collect();
                json!({ "settings": settings })
            }),
            ["dotenv", how] => dotenv(how, input),
            ["ini", "read"] => Ini::read(input.text(), limits).map(|file| {
                let sections: Vec<Option<&str>> = file.sections().collect();
                let settings: Vec<Json> = file
                    .settings()
                    .map(|(section, key, value)| {
                        json!({ "section": section, "key": key, "value": ini_value(value) })
                    })
                    .collect();
                json!({ "sections": sections, "settings": settings })
            }),
            ["ini", how] => ini(how, input),
            ["path", "dotted"] => {
                let dotted = input
                    .path
                    .as_ref()
                    .and_then(Json::as_str)
                    .expect("a dotted path");
                path::dotted(dotted).map(|steps| json!(steps))
            }
            ["path", "get" | "set"] => {
                let format = format(input.format.as_deref().expect("the case has a format"));
                let steps = steps(input.path.as_ref().expect("the case has a path"));
                let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
                if kind == ["path", "get"] {
                    path::get(format, input.text(), &steps, &limits).map(|value| json!(value))
                } else {
                    path::set(format, input.text(), &steps, &value(), &limits)
                        .map(|text| json!(text))
                }
            }
            ["region", how] => input.regions(limits).and_then(|regions| {
                let text = input.text();
                let owner = || Input::given(input.owner.as_ref(), "owner");
                Ok(match *how {
                    "put" => json!(regions.put(
                        text,
                        &owner(),
                        &Input::given(input.body.as_ref(), "body")
                    )?),
                    "within" => json!(regions.within(text, &owner())),
                    "without" => json!(regions.without(text, &owner())),
                    "carried" => json!(
                        regions.carried(text, &Input::given(input.desired.as_ref(), "desired"))?
                    ),
                    "owners" => {
                        json!({ "owners": regions.owners(text), "holds": regions.holds(text) })
                    }
                    other => panic!("no kind of region case {other}"),
                })
            }),
            ["ours", how] => ours(how, input),
            ["toml", "refused"] => {
                let message = Input::given(input.message.as_ref(), "message");
                Err(Error::toml(
                    input.text(),
                    input.span.map(Span::range),
                    &message,
                ))
            }
            ["toml", "setting"] => Err(Error::toml_setting(
                input.text(),
                &steps(input.path.as_ref().expect("the case has a path")),
            )),
            ["toml", how] => toml(how, input),
            ["php", how] => php(how, input),
            _ => panic!("{case} is no kind of case this runner knows"),
        }
    }

    /// What a case of an edit of a `.env` file, `how` it asks, answers for
    /// `input`: the text the file becomes.
    fn dotenv(how: &str, input: &Input) -> Result<Json, Error> {
        let mut file = Dotenv::read(input.text(), input.limits())?;
        let key = Input::given(input.key.as_ref(), "key");
        let value = || Input::given(input.value.as_ref(), "value");
        match how {
            "set" => file.set(&key, &value())?,
            "put" => file.put(&key, &value())?,
            "insert" => file.insert(&key, &value())?,
            "remove" => file.remove(&key)?,
            "rename" => file.rename(&key, &Input::given(input.to.as_ref(), "to"))?,
            other => panic!("no kind of .env case {other}"),
        }
        Ok(json!(file.text()))
    }

    /// What a case of an edit of an INI file, `how` it asks, answers for
    /// `input`: the text the file becomes.
    fn ini(how: &str, input: &Input) -> Result<Json, Error> {
        let mut file = Ini::read(input.text(), input.limits())?;
        let key = Input::given(input.key.as_ref(), "key");
        let section = input.section.as_str();
        let value = || match &input.typed {
            Some(typed) => ini_typed(typed),
            None => IniValue::Text(Input::given(input.value.as_ref(), "value")),
        };
        match how {
            "set" => file.set(section, &key, &value())?,
            "put" => file.put(section, &key, &value())?,
            "insert" => file.insert(section, &key, &value())?,
            "remove" => file.remove(section, &key)?,
            "rename" => file.rename(section, &key, &Input::given(input.to.as_ref(), "to"))?,
            other => panic!("no kind of INI case {other}"),
        }
        Ok(json!(file.text()))
    }

    /// What a case of a TOML file, `how` it asks, answers for `input`.
    fn toml(how: &str, input: &Input) -> Result<Json, Error> {
        let mut file = Toml::read(input.text(), input.limits())?;
        let path = || steps(input.path.as_ref().expect("the case has a path"));
        match how {
            "read" => {
                let settings: Vec<Json> = file
                    .settings()
                    .map(|(path, value)| {
                        json!({ "path": path, "value": value.as_ref().map(toml_value) })
                    })
                    .collect();
                Ok(json!({ "settings": settings }))
            }
            "get" => Ok(json!(file.get(&path()).as_ref().map(toml_value))),
            "remove" => {
                file.remove(&path())?;
                Ok(json!(file.text()))
            }
            "rename" => {
                file.rename(&path(), &Input::given(input.key.as_ref(), "key"))?;
                Ok(json!(file.text()))
            }
            "clear" => {
                file.clear(&path())?;
                Ok(json!(file.text()))
            }
            "comment" => {
                file.comment(&path(), &Input::given(input.comment.as_ref(), "comment"))?;
                Ok(json!(file.text()))
            }
            "sectioned" => Ok(json!(file.sectioned(&path()))),
            "splice" => {
                let from = Toml::read(&Input::given(input.from.as_ref(), "from"), Limits::new())?;
                let from_path = steps(input.from_path.as_ref().expect("the case has a from_path"));
                file.splice(&path(), &from, &from_path)?;
                Ok(json!(file.text()))
            }
            _ => {
                let typed = toml_typed(input.typed.as_ref().expect("the case has a value"));
                match how {
                    "set" => file.set(&path(), &typed)?,
                    "put" => file.put(&path(), &typed)?,
                    "push" => file.push(&path(), &typed)?,
                    "insert" => {
                        file.insert(&path(), &Input::given(input.key.as_ref(), "key"), &typed)?;
                    }
                    "insert_at" => {
                        let index = input.index.expect("the case has an index");
                        let key = Input::given(input.key.as_ref(), "key");
                        file.insert_at(&path(), index, &key, &typed)?;
                    }
                    other => panic!("no kind of TOML case {other}"),
                }
                Ok(json!(file.text()))
            }
        }
    }

    /// A PHP value, as a vector writes one.
    fn php_value(value: &PhpValue) -> Json {
        match value {
            PhpValue::Text(text) => json!({ "text": text }),
            PhpValue::Array(entries) => {
                let entries: Vec<Json> = entries
                    .iter()
                    .map(|(key, value)| json!({ "key": key, "value": php_value(value) }))
                    .collect();
                json!({ "array": entries })
            }
            PhpValue::Expression => json!({ "expression": true }),
        }
    }

    /// The PHP value a vector writes.
    fn php_typed(json: &Json) -> PhpValue {
        if let Some(text) = json.get("text").and_then(Json::as_str) {
            return PhpValue::Text(text.to_owned());
        }
        let Some(entries) = json.get("array").and_then(Json::as_array) else {
            return PhpValue::Expression;
        };
        let entries = entries
            .iter()
            .map(|entry| {
                let key = entry["key"].as_str().map(str::to_owned);
                (key, php_typed(&entry["value"]))
            })
            .collect();
        PhpValue::Array(entries)
    }

    /// What a case of a PHP file, `how` it asks, answers for `input`.
    fn php(how: &str, input: &Input) -> Result<Json, Error> {
        let mut file = Php::read(input.text(), input.limits())?;
        let path = steps(input.path.as_ref().expect("the case has a path"));
        let key = || Input::given(input.key.as_ref(), "key");
        let typed = || php_typed(input.typed.as_ref().expect("the case has a value"));
        match how {
            "get" => return Ok(json!(file.get(&path).as_ref().map(php_value))),
            "set" => file.set(&path, &typed())?,
            "put" => file.put(&path, &typed())?,
            "insert" => file.insert(&path, &key(), &typed())?,
            "insert_at" => {
                let index = input.index.expect("the case has an index");
                file.insert_at(&path, index, &key(), &typed())?;
            }
            "remove" => file.remove(&path)?,
            "rename" => file.rename(&path, &key())?,
            other => panic!("no kind of PHP case {other}"),
        }
        Ok(json!(file.text()))
    }

    /// What a marker case, `how` it asks, answers for `input`.
    fn ours(how: &str, input: &Input) -> Result<Json, Error> {
        Marker::new(&Input::given(input.prefix.as_ref(), "prefix")).map(|marker| match how {
            "mark" => json!(marker.mark(input.text())),
            "check" => match marker.check(input.text()) {
                Standing::Ours(rest) => json!({ "standing": "ours", "rest": rest }),
                Standing::Changed => json!({ "standing": "changed" }),
                Standing::Unmarked => json!({ "standing": "unmarked" }),
            },
            other => panic!("no kind of marker case {other}"),
        })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/config"),
            "config",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    #[test]
    fn an_input_with_nothing_in_it_is_the_default() {
        let input = Input::default();
        assert_eq!(input.limits(), Limits::new());
    }
}
