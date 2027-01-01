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
//!   "key", "value", "refers", "inherits" }`, `inherits` for a key alone,
//!   whose value is empty.
//! - `dotenv/set/…`, `dotenv/put/…` and `dotenv/insert/…`: `{ "text",
//!   "key", "value" }`; `dotenv/remove/…` and `dotenv/remove_last/…`:
//!   `{ "text", "key" }`; and `dotenv/rename/…`: `{ "text", "key", "to" }`. Each answers the text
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
//!   `ini`, `dotenv`, `toml`, `php`, `json` and `xml` and `path` a list of
//!   steps, and the value as text or `null`.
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
//! - `php/get/…`: `{ "text", "path" }`, and the PHP value at the path, the
//!   array the file returns for the empty path, or `null`. A PHP value is
//!   one of `{ "text" }`, `{ "array": [{ "key", "value" }, …] }`, each
//!   element in the order PHP holds them, `key` `null` where PHP gives it
//!   one that is not known before the file runs, and `{ "expression": true
//!   }`, which no value is written as.
//! - `php/set/…` and `php/put/…`: `{ "text", "path", "typed" }`, `typed` a
//!   PHP value, `key` `null` for an element written with no key, and the
//!   text the file is once it is set: by `set` only where the file has a
//!   value at the path, by `put` with the arrays on the way added.
//! - `php/insert/…`: `{ "text", "path", "key", "typed" }`;
//!   `php/insert_at/…`: `{ "text", "path", "index", "key", "typed" }`;
//!   `php/remove/…`: `{ "text", "path" }`; and `php/rename/…`: `{ "text",
//!   "path", "key" }`. Each answers the text the file is once it is
//!   edited.
//!
//! A refusal is expected as `{ "error", "at", "line" }`: its kind, the
//! byte from 0 and the line from 1 it is at, in the text that was read or,
//! for a change past the bounds or one the text it would make is refused
//! for, in the text it would make. Both are left out where what was asked
//! is the reason or a TOML reader named no place. The kinds are `too_large`, `too_many_lines` and
//! `too_deep` for a bound of any format, `line_break`, `key`, `path`,
//! `no_path`, `mismatch`, `not_scalar`, `key_exists`, `marks`, `body`,
//! `unclosed`, `nested`, those `lunarlight-yaml` names, those
//! `lunarlight-toml` names, those `lunarlight-json` names, but their
//! bounds, for a PHP file `php`, `php_no_array` and `php_expression`, and
//! for an XML file `xml`, `xml_doctype`, `xml_entity`, `xml_no_root` and
//! `xml_unwritable`.
//!
//! - `where/…`: a refusal, asked as the case named by the directories
//!   after `where/` asks, `where/dotenv/set/…` as `dotenv/set/…`. What is
//!   asked is where the refusal is, so all of that is the answer, and a key
//!   path, which is a list, may be in it: `{ "ok": { "error", "at", "line",
//!   "column", "path" } }`, each `null` where there is none, the column from 1 in characters on its line,
//!   and `path` the key path of the setting it is about, as `path/get/…`
//!   names one, or `null` where it is about none; a TOML file's holds an
//!   item of an array as its index from `0`. A YAML and a JSON file's
//!   lines end at `\n`, `\r\n` and a lone `\r`, and are counted so for
//!   their bound too; the other formats' at `\n`, a `\r` before it part of
//!   the end. A refusal a TOML reader would give answers `fix` too: the
//!   sentence that says how to put it right, as `lunarlight-toml` words it.

#[cfg(test)]
mod runner {
    use lunarlight_config::ini::Value as IniValue;
    use lunarlight_config::php::Value as PhpValue;
    use lunarlight_config::{
        Dotenv, Error, Format, Ini, Limits, Marker, Php, Regions, Standing, path,
    };
    use lunarlight_testkit::vectors::{Vector, error_on_line, hex, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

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
        /// Where among an array's elements a key is inserted.
        index: Option<usize>,
        body: Option<String>,
        desired: Option<String>,
        prefix: Option<String>,
        /// A value of a type for an INI or a PHP file, in place of
        /// `value`'s text.
        typed: Option<Json>,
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

    fn format(name: &str) -> Format {
        match name {
            "yaml" => Format::Yaml,
            "ini" => Format::Ini,
            "dotenv" => Format::Dotenv,
            "toml" => Format::Toml,
            "php" => Format::Php,
            "json" => Format::Json,
            "xml" => Format::Xml,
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
            Err(error) => refused(&error),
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
                        json!({
                            "key": key, "value": value.text(), "refers": value.refers(),
                            "inherits": value.inherits(),
                        })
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
            "remove_last" => file.remove_last(&key)?,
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
