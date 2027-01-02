//! The shared vectors of `vectors/json/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A vector's case says what it does.
//!
//! - `parse/…`: `input` is `{ "text", "limits" }`, and `limits` may be left
//!   out. `expect` is `{ "ok": { "values", "duplicates" } }`. `values` holds
//!   every value in the order it starts in the text, each as
//!   `{ "path", "kind", "span", "key", "value", "shadowed" }`: `kind` is
//!   `null`, `bool`, `number`, `string`, `array` or `object`; `key` is
//!   `{ "span", "name" }` for a member's value and left out otherwise;
//!   `value` is what a string says, a number as it is written, or a bool,
//!   and is left out for the rest; `shadowed` is `true` for a member a later
//!   one with the same key hides, and left out otherwise. `duplicates` is
//!   each key an earlier member of its object has, as the span of that
//!   earlier key and its own.
//! - `edit/…`: `input` is `{ "text", "limits", "indent", "line_end", "op",
//!   "path", "key", "index", "value" }`. `op` is `set`, `put`, `insert`,
//!   `insert_at`, `remove` or `rename`, and each reads the fields its method
//!   takes. `indent` is a number of spaces or `"tab"`, and `line_end` is
//!   `"lf"` or `"crlf"`. `expect` is `{ "ok": { "edits", "text" } }`: each
//!   replacement as `[start, end, "text"]`, in the order they are made, and
//!   the text with them made.
//! - `session/…`: `input` is `{ "text", "limits", "indent", "line_end",
//!   "edits" }`, and `edits` is a list of edits made one after another in a
//!   session, each `{ "op", "path", "key", "index", "value" }` as for
//!   `edit/…`. `expect` is `{ "ok": { "text", "edits", "refused" } }`: the
//!   text the session leaves, its changes to the text it was given, as for
//!   `edit/…`, and each edit it refused, as `{ "edit", "error", "at",
//!   "line" }`: where the edit is in the list, from 0, its kind, and the
//!   byte and the line it names in the text as the edits before it left
//!   it. A refused edit changes nothing, and the session goes on. A text
//!   that is not JSON is refused as `parse/…` refuses it.

//! - `canonical/…`: `input` is `{ "text", "limits", "integers" }`, and
//!   `limits` and `integers` may be left out. `integers` is `"exact"`, the
//!   default, or `"rounded"`. `expect` is `{ "ok": "<the canonical text>" }`.
//! - `number/…`: `input` is `{ "bits" }`, a double's 64 bits of IEEE 754
//!   as sixteen hexadecimal digits, so that a negative zero, a value that is
//!   no number and the infinities are written exactly. `expect` is
//!   `{ "ok": "<the double as ECMAScript writes it>" }`, as `number` writes
//!   it, or `{ "ok": null }` for one that JSON writes no number for.
//! - `quoted/…`: `input` is `{ "quote" }`, a string, and `expect` is
//!   `{ "ok": "<the string written as JSON>" }`, as `quoted` writes it.
//! - `compact/…`: `input` is `{ "value" }`, a new value, and `expect` is
//!   `{ "ok": "<the value written as compact JSON>" }`, as `New::compact`
//!   writes it, or `{ "error": "spelling" }` for a number that is not
//!   spelled as JSON spells one, which no value is made of.
//! - `indented/…`: `input` is `{ "value", "indent", "line_end" }`, a new
//!   value and the layout it is written in, as for `edit/…`. `line_end`
//!   may be left out, for `\n`; `indent` is always there, which tells the
//!   case from a `compact/` one by its keys. `expect` is
//!   `{ "ok": "<the value laid out over lines>" }`, as `New::indented`
//!   writes it, or `{ "error": "too_wide" }` for an indent of more than
//!   `MOST_INDENT` spaces.
//! - `pointer/read/…`: `input` is `{ "pointer", "limits" }`, and `limits`
//!   may be left out. `expect` is `{ "ok": { "tokens", "written" } }`, the
//!   tokens as they read and the pointer written back, or
//!   `{ "ok": { "kind", "at" } }` where it is refused: `too_long`,
//!   `too_deep`, `rooted` or `escape`, at the byte of the fault.
//! - `pointer/resolve/…`: `input` is `{ "text", "pointer" }`, and `expect`
//!   is `{ "ok": <the span of the value the pointer names> }`, or
//!   `{ "ok": null }` where it names none. The cases of
//!   `pointer/resolve/rfc6901/` are the examples of RFC 6901, section 5.
//! - `where/…`: `input` is `{ "text", "limits" }`, a text that is refused,
//!   and `limits` may be left out. `expect` is
//!   `{ "ok": { "error", "at", "line" } }`: the kind, the byte from 0 and
//!   the line from 1, a line ending at `\n`, `\r\n` or `\r`, and a byte
//!   between a `\r` and its `\n` on the line they end. A text that is read
//!   is `{ "ok": null }`.
//! - `parse/…` and `where/…` may have `unique`, `true` where the text is
//!   read as `parse_unique` reads it: refused as `repeated`, at the later
//!   key of the first key an object has twice, once it is within its
//!   limits and read as JSON. It is `false` where it is left out.
//! - `where/…` may have `object`, `true` where the text's bytes are read
//!   as `parse_object` reads them: past the limits before a byte is read,
//!   `unexpected` at the first byte that is no part of a UTF-8 character,
//!   as `unique` then, and `not_an_object` at a value that is none. It is
//!   `false` where it is left out, and with it `base64` may stand for
//!   `text`, for bytes that are no UTF-8.
//! - `itemised/…`: `input` is `{ "text", "limits", "way", "beside" }`, and
//!   `base64` may stand for `text`. `way` is a list of the name of each
//!   member on the way to the lists, `null` for every one, and `beside`, which
//!   may be left out, the names of the members kept beside it. `expect` is
//!   `{ "ok": { "outer", "items" } }` as `Itemised` reads it: the text of the
//!   outer part, and each item, its text or `{ "error", "at" }`, the kind it
//!   is refused for and the byte in the item.
//! - `duration/…`: `input` is `{ "text", "unit" }`, `unit` being the symbol
//!   of a unit of time as `units` writes it: `ms`, `s`, `m`, `h`, `d` or
//!   `w`. `expect` is `{ "ok": "<nanoseconds>" }`, the span of time
//!   the document's own value counts in that unit as `Node::duration` reads
//!   it, a whole number written as a string so that no double rounds it,
//!   or `{ "ok": null }` where it reads none.
//!
//! - `rpc/call/…`: `input` is `{ "call": { "version", "method", "params",
//!   "id" } }`: `version` is `"1.0"` or `"2.0"`, `params`, which may be
//!   left out, is `{ "positional": [<new value>, …] }` or `{ "named":
//!   [[key, <new value>], …] }`, and `id`, which may be left out for a call
//!   that has none, is a string, `{ "number": "<as it is written>" }` or
//!   `null`. `expect` is `{ "ok": "<the call as compact JSON>" }`, as
//!   `rpc::Call::compact` writes it.
//! - `rpc/reply/…`: `input` is `{ "reply": { "version", "id", "result" } }`
//!   or `{ "reply": { "version", "id", "error": { "code", "message",
//!   "data" } } }`, a result and `data` being new values and `data` left
//!   out where there is none. `expect` is `{ "ok": "<the reply as compact
//!   JSON>" }`, as `rpc::Reply::compact` writes it.
//! - `rpc/requests/…` and `rpc/answers/…`: `input` is `{ "text" }`, read
//!   with the default limits, and `expect` is `{ "ok": { "one": <item> } }`
//!   or `{ "ok": { "batch": [<item>, …] } }`, as `rpc::requests` and
//!   `rpc::answers` read it, or the kind a text that is not JSON is refused
//!   for. An item is `{ "request": { "version", "method", "params", "id",
//!   "notification" } }`, `{ "answer": { "version", "id", "result" } }`,
//!   `{ "answer": { "version", "id", "fault": { "code", "message", "data",
//!   "span" } } }` or `{ "invalid": { "flaw", "at", "version", "id" } }`:
//!   `params`, `result`, `data` and `span` are spans, an id is written as
//!   for `rpc/call/…`, and a key is left out where there is nothing.
//!
//! A path is a list of keys, as strings, and indexes, as numbers. A new
//! value is written as JSON, but for a number, which is `{ "number":
//! "<as it is written>" }`, an object, which is `{ "object": [[key,
//! value], …] }`, so that its order and its repeated keys are kept, and a
//! value written as JSON already, which is `{ "raw": "<its text>" }`. A span
//! is `[start, end]`, in bytes from 0. `limits` is `{ "bytes", "depth" }`;
//! without it, the default limits hold. An error is its kind. A number or
//! an id of a number that is not spelled as JSON spells one is refused as
//! `spelling` where it is made, before any text is read or written.

#[cfg(test)]
mod runner {
    use lunarlight_json::rpc::{
        self, Answer, Batched, Call, Failure, Id, Invalid, Params, Reply, Request, Version,
    };
    use lunarlight_json::{
        Document, Edits, Error, Indent, Integers, Itemised, Limits, LineEnd, New, Node, Options,
        Pointer, Session, Step, Toward, Unit, Value, parse, parse_object, parse_unique,
    };
    use lunarlight_testkit::vectors::described::unbase64;
    use lunarlight_testkit::vectors::{Bounds, Vector};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        #[serde(default)]
        text: String,
        quote: Option<String>,
        limits: Option<Bounds>,
        indent: Option<Json>,
        line_end: Option<String>,
        op: Option<String>,
        path: Option<Vec<Json>>,
        key: Option<String>,
        index: Option<usize>,
        integers: Option<String>,
        pointer: Option<String>,
        unit: Option<String>,
        edits: Option<Vec<Asked>>,
        call: Option<Json>,
        reply: Option<Json>,
        /// `null` is a value here, so a vector without one reads as `null`
        /// too.
        #[serde(default)]
        value: Json,
        #[serde(default)]
        unique: bool,
        #[serde(default)]
        object: bool,
        base64: Option<String>,
        bits: Option<String>,
        way: Option<Vec<Option<String>>>,
        #[serde(default)]
        beside: Vec<String>,
    }

    /// One edit of a session, with the fields its method takes.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        op: String,
        path: Vec<Json>,
        key: Option<String>,
        index: Option<usize>,
        #[serde(default)]
        value: Json,
    }

    impl Asked {
        fn key(&self) -> &str {
            self.key.as_deref().expect("the edit names a key")
        }
    }

    impl Input {
        /// The text read as the case asks: each key once where it is
        /// `unique`.
        fn document(&self) -> Result<Document<'_>, Error> {
            if self.unique {
                parse_unique(&self.text, &self.options()?)
            } else {
                parse(&self.text, &self.options()?)
            }
        }

        /// Where the text is refused, read as the case asks: its bytes as
        /// one object where it is `object`, from `base64` where it gives
        /// them so.
        fn refused(&self) -> Option<Error> {
            if !self.object {
                return self.document().err();
            }
            self.options()
                .and_then(|options| parse_object(&self.bytes(), &options).map(drop))
                .err()
        }

        /// The bytes the case gives: its `base64`, or its text.
        fn bytes(&self) -> Vec<u8> {
            match &self.base64 {
                Some(written) => unbase64(written).expect("the base64 is base64"),
                None => self.text.clone().into_bytes(),
            }
        }

        /// The outer part of the text and each of its items.
        fn itemised(&self) -> Result<Json, Error> {
            let way = self.way.as_deref().expect("the vector names a way");
            let way: Vec<Toward<'_>> = way
                .iter()
                .map(|step| step.as_deref().map_or(Toward::Each, Toward::Named))
                .collect();
            let beside: Vec<&str> = self.beside.iter().map(String::as_str).collect();
            let bytes = self.bytes();
            let read = Itemised::of(&bytes, &self.options()?, &way, &beside)?;
            let outer = read.outer()?;
            let items: Vec<Json> = read
                .items()
                .iter()
                .map(|item| match item.read() {
                    Ok(item) => json!(item.text()),
                    Err(error) => json!({ "error": error.kind(), "at": error.at() }),
                })
                .collect();
            Ok(json!({ "outer": outer.text(), "items": items }))
        }

        fn bounds(&self) -> Limits {
            Bounds::set(self.limits, Limits::bytes, Limits::depth)
        }

        fn options(&self) -> Result<Options, Error> {
            Ok(Options::new()
                .limits(self.bounds())
                .indent(self.indent()?)
                .line_end(self.line_end()))
        }

        fn indent(&self) -> Result<Indent, Error> {
            match &self.indent {
                None => Ok(Indent::default()),
                Some(Json::String(tab)) if tab == "tab" => Ok(Indent::TAB),
                Some(Json::Number(spaces)) => {
                    let spaces = spaces.as_u64().expect("a number of spaces");
                    Indent::spaces(spaces.try_into().unwrap())
                }
                Some(other) => panic!("{other} is no indent"),
            }
        }

        fn line_end(&self) -> LineEnd {
            match self.line_end.as_deref() {
                None | Some("lf") => LineEnd::Lf,
                Some("crlf") => LineEnd::CrLf,
                Some(other) => panic!("{other} is no line end"),
            }
        }

        fn integers(&self) -> Integers {
            match self.integers.as_deref() {
                None | Some("exact") => Integers::Exact,
                Some("rounded") => Integers::Rounded,
                Some(other) => panic!("{other} is no way to take integers"),
            }
        }

        fn path(&self) -> Vec<Step<'_>> {
            steps(self.path.as_deref().expect("an edit names a path"))
        }

        fn key(&self) -> &str {
            self.key.as_deref().expect("the edit names a key")
        }

        fn value(&self) -> Result<New<'_>, Error> {
            new(&self.value)
        }
    }

    /// A path, as a vector writes one.
    fn steps(path: &[Json]) -> Vec<Step<'_>> {
        path.iter()
            .map(|step| match step {
                Json::String(key) => Step::Key(key),
                Json::Number(index) => {
                    Step::Index(index.as_u64().expect("an index").try_into().unwrap())
                }
                other => panic!("{other} is no step"),
            })
            .collect()
    }

    /// A new value, as a vector writes one, or why a number in it is made
    /// of none.
    fn new(value: &Json) -> Result<New<'_>, Error> {
        Ok(match value {
            Json::Null => New::Null,
            Json::Bool(value) => New::Bool(*value),
            Json::String(text) => New::String(text),
            Json::Array(items) => New::Array(items.iter().map(new).collect::<Result<_, _>>()?),
            Json::Object(tagged) => match (tagged.get("number"), tagged.get("object")) {
                _ if tagged.len() == 1 && tagged.contains_key("raw") => match tagged.get("raw") {
                    Some(Json::String(raw)) => New::Raw(raw),
                    _ => panic!("{value} is no raw value"),
                },
                (Some(Json::String(number)), None) => New::number(number)?,
                (None, Some(Json::Array(pairs))) => New::Object(members(pairs)?),
                _ => panic!("{value} is no value"),
            },
            Json::Number(number) => panic!("{number} is written as {{\"number\": \"…\"}}"),
        })
    }

    /// The members of an object, as a vector writes them: `[key, value]`
    /// each.
    fn members(given: &[Json]) -> Result<Vec<(&str, New<'_>)>, Error> {
        given
            .iter()
            .map(|member| match member.as_array().map(Vec::as_slice) {
                Some([Json::String(key), value]) => Ok((key.as_str(), new(value)?)),
                _ => panic!("{member} is no member"),
            })
            .collect()
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let answered = if case.starts_with("parse/") {
            input.document().map(|document| read(&document))
        } else if case.starts_with("edit/") {
            edited(input)
        } else if case.starts_with("session/") {
            session(input)
        } else if case.starts_with("number/") {
            let bits = input
                .bits
                .as_deref()
                .expect("the vector names a double's bits");
            let bits = u64::from_str_radix(bits, 16).expect("the bits are hexadecimal");
            Ok(json!(lunarlight_json::number(f64::from_bits(bits))))
        } else if case.starts_with("quoted/") {
            let text = input.quote.as_deref().expect("the vector names a string");
            Ok(Json::String(lunarlight_json::quoted(text)))
        } else if case.starts_with("compact/") {
            input.value().map(|value| Json::String(value.compact()))
        } else if case.starts_with("indented/") {
            input.value().and_then(|value| {
                let written = value.indented(input.indent()?, input.line_end());
                Ok(Json::String(written))
            })
        } else if case.starts_with("pointer/") {
            Ok(pointer(case, input))
        } else if case.starts_with("where/") {
            Ok(input.refused().map_or(
                Json::Null,
                |error| json!({ "error": error.kind(), "at": error.at(), "line": error.line() }),
            ))
        } else if case.starts_with("itemised/") {
            input.itemised()
        } else if case.starts_with("duration/") {
            input
                .options()
                .and_then(|options| parse(&input.text, &options))
                .map(|document| {
                    let written = input.unit.as_deref().expect("the vector names a unit");
                    let unit = Unit::read(written).expect("the vector names a unit of time");
                    json!(
                        document
                            .root()
                            .duration(unit)
                            .map(|span| span.as_nanos().to_string())
                    )
                })
        } else if case.starts_with("rpc/") {
            rpc_answer(case, input)
        } else if case.starts_with("canonical/") {
            input
                .options()
                .and_then(|options| parse(&input.text, &options))
                .and_then(|document| document.canonical(input.integers()))
                .map(Json::String)
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The version a vector names.
    fn version(given: &Json) -> Version {
        match given.as_str() {
            Some("1.0") => Version::One,
            Some("2.0") => Version::Two,
            _ => panic!("{given} is no version"),
        }
    }

    /// An id, as a vector writes one, or why a number is made of none.
    fn id(given: &Json) -> Result<Id<'_>, Error> {
        match given {
            Json::Null => Ok(Id::Null),
            Json::String(text) => Ok(Id::String(text)),
            Json::Object(tagged) => match tagged.get("number") {
                Some(Json::String(number)) if tagged.len() == 1 => Id::number(number),
                _ => panic!("{given} is no id"),
            },
            _ => panic!("{given} is no id"),
        }
    }

    /// An id, as a vector expects one.
    fn id_shown(id: Id<'_>) -> Json {
        match id {
            Id::Number(number) => json!({ "number": number.written() }),
            Id::String(text) => json!(text),
            Id::Null => Json::Null,
        }
    }

    /// The fields of `given`, an object that holds none but `known`.
    fn object<'a>(given: &'a Json, known: &[&str]) -> &'a serde_json::Map<String, Json> {
        let fields = given.as_object().expect("an object");
        for name in fields.keys() {
            assert!(known.contains(&name.as_str()), "{name} is no field");
        }
        fields
    }

    /// The parameters of a call, as a vector writes them.
    fn params(given: &Json) -> Result<Params<'_>, Error> {
        let fields = object(given, &["positional", "named"]);
        Ok(match (fields.get("positional"), fields.get("named")) {
            (Some(Json::Array(items)), None) => {
                Params::Positional(items.iter().map(new).collect::<Result<_, _>>()?)
            }
            (None, Some(Json::Array(given))) => Params::Named(members(given)?),
            _ => panic!("{given} are no params"),
        })
    }

    /// The answer to a vector of `case` below `rpc/`.
    fn rpc_answer(case: &str, input: &Input) -> Result<Json, Error> {
        if case.starts_with("rpc/call/") {
            return Ok(Json::String(call(input)?.compact()));
        }
        if case.starts_with("rpc/reply/") {
            return Ok(Json::String(reply(input)?.compact()));
        }
        let document = parse(&input.text, &input.options()?)?;
        if case.starts_with("rpc/requests/") {
            Ok(batched(rpc::requests(&document), request_shown))
        } else if case.starts_with("rpc/answers/") {
            Ok(batched(rpc::answers(&document), answer_shown))
        } else {
            panic!("{case} is no kind of case this runner knows");
        }
    }

    /// The call a vector below `rpc/call/` names.
    fn call(input: &Input) -> Result<Call<'_>, Error> {
        let given = input.call.as_ref().expect("the vector names a call");
        let fields = object(given, &["version", "method", "params", "id"]);
        let method = fields["method"].as_str().expect("a method");
        let mut call = Call::new(version(&fields["version"]), method);
        if let Some(given) = fields.get("params") {
            call = call.params(params(given)?);
        }
        if let Some(given) = fields.get("id") {
            call = call.id(id(given)?);
        }
        Ok(call)
    }

    /// The reply a vector below `rpc/reply/` names: a result, or an error
    /// with its code, its message and any data.
    fn reply(input: &Input) -> Result<Reply<'_>, Error> {
        let given = input.reply.as_ref().expect("the vector names a reply");
        let fields = object(given, &["version", "id", "result", "error"]);
        let (version, id) = (version(&fields["version"]), id(&fields["id"])?);
        Ok(match (fields.get("result"), fields.get("error")) {
            (Some(result), None) => Reply::result(version, id, new(result)?),
            (None, Some(error)) => {
                let error = object(error, &["code", "message", "data"]);
                let code = error["code"].as_i64().expect("a code");
                let message = error["message"].as_str().expect("a message");
                let mut failure = Failure::new(code, message);
                if let Some(data) = error.get("data") {
                    failure = failure.data(new(data)?);
                }
                Reply::error(version, id, failure)
            }
            _ => panic!("{given} is no reply"),
        })
    }

    /// A request read, as a vector expects it.
    fn request_shown(request: &Request<'_>) -> Json {
        let mut shown = json!({
            "version": request.version().name(),
            "method": request.method(),
            "notification": request.is_notification(),
        });
        if let Some(params) = request.params() {
            shown["params"] = span(&params);
        }
        if let Some(id) = request.id() {
            shown["id"] = id_shown(id);
        }
        json!({ "request": shown })
    }

    /// An answer read, as a vector expects it: its result's span, or its
    /// fault with what the fault says.
    fn answer_shown(answer: &Answer<'_>) -> Json {
        let mut shown = json!({ "version": answer.version().name() });
        if let Some(id) = answer.id() {
            shown["id"] = id_shown(id);
        }
        match answer.outcome() {
            Ok(result) => shown["result"] = span(&result),
            Err(fault) => {
                let mut said = json!({ "span": span(&fault.node()) });
                if let Some(code) = fault.code() {
                    said["code"] = json!(code);
                }
                if let Some(message) = fault.message() {
                    said["message"] = json!(message);
                }
                if let Some(data) = fault.data() {
                    said["data"] = span(&data);
                }
                shown["fault"] = said;
            }
        }
        json!({ "answer": shown })
    }

    /// The span of `node`, as `[start, end]`.
    fn span(node: &Node<'_>) -> Json {
        json!([node.span().start, node.span().end])
    }

    /// What `read` holds, each envelope as `shown` writes it or as invalid.
    fn batched<'d, T>(read: Batched<Result<T, Invalid<'d>>>, shown: impl Fn(&T) -> Json) -> Json {
        let item = |one: &Result<T, Invalid<'d>>| match one {
            Ok(one) => shown(one),
            Err(invalid) => {
                let mut said = json!({
                    "flaw": invalid.kind(),
                    "at": invalid.at(),
                    "version": invalid.version().name(),
                });
                if let Some(id) = invalid.id() {
                    said["id"] = id_shown(id);
                }
                json!({ "invalid": said })
            }
        };
        match read {
            Batched::One(one) => json!({ "one": item(&one) }),
            Batched::Batch(items) => json!({ "batch": items.iter().map(item).collect::<Vec<_>>() }),
        }
    }

    /// The answer to a vector of `case` below `pointer/`.
    fn pointer(case: &str, input: &Input) -> Json {
        let written = input
            .pointer
            .as_deref()
            .expect("the vector names a pointer");
        if case.starts_with("pointer/read/") {
            return match Pointer::parse_within(written, &input.bounds()) {
                Ok(pointer) => json!({
                    "tokens": pointer.tokens().collect::<Vec<_>>(),
                    "written": pointer.to_string(),
                }),
                Err(refused) => json!({ "kind": refused.kind(), "at": refused.at() }),
            };
        }
        assert!(
            case.starts_with("pointer/resolve/"),
            "{case} is no kind of case this runner knows"
        );
        let options = input.options().expect("the vector's layout is one");
        let document = parse(&input.text, &options).expect("the vector's text is JSON");
        let pointer = Pointer::parse(written).expect("the vector's pointer is one");
        json!(document.pointed(&pointer).map(|node| {
            let span = node.span();
            [span.start, span.end]
        }))
    }

    fn read(document: &Document<'_>) -> Json {
        let values: Vec<Json> = document.nodes().map(|node| value(&node)).collect();
        let duplicates: Vec<Json> = document
            .duplicates()
            .map(|(earlier, later)| json!([key_span(&earlier), key_span(&later)]))
            .collect();
        json!({ "values": values, "duplicates": duplicates })
    }

    fn key_span(node: &Node<'_>) -> Json {
        let key = node.key().expect("a repeated key is a key");
        json!([key.span().start, key.span().end])
    }

    fn value(node: &Node<'_>) -> Json {
        let path: Vec<Json> = node
            .path()
            .into_iter()
            .map(|step| match step {
                Step::Key(key) => json!(key),
                Step::Index(index) => json!(index),
            })
            .collect();
        let (kind, said) = match node.value() {
            Value::Null => ("null", None),
            Value::Bool(value) => ("bool", Some(json!(value))),
            Value::Number(number) => ("number", Some(json!(number))),
            Value::String(text) => ("string", Some(json!(text))),
            Value::Array(_) => ("array", None),
            Value::Object(_) => ("object", None),
        };
        let mut answer = json!({
            "path": path,
            "kind": kind,
            "span": [node.span().start, node.span().end],
        });
        if let Some(key) = node.key() {
            answer["key"] =
                json!({ "span": [key.span().start, key.span().end], "name": key.name() });
        }
        if let Some(said) = said {
            answer["value"] = said;
        }
        if node.is_shadowed() {
            answer["shadowed"] = json!(true);
        }
        answer
    }

    fn edited(input: &Input) -> Result<Json, Error> {
        let document = parse(&input.text, &input.options()?)?;
        let path = input.path();
        let edits: Edits = match input.op.as_deref().expect("an edit names its op") {
            "set" => document.set(&path, &input.value()?)?,
            "put" => document.put(&path, &input.value()?)?,
            "insert" => document.insert(&path, input.key(), &input.value()?)?,
            "insert_at" => {
                let index = input.index.expect("insert_at names an index");
                document.insert_at(&path, index, input.key(), &input.value()?)?
            }
            "remove" => document.remove(&path)?,
            "rename" => document.rename(&path, input.key())?,
            other => panic!("{other} is no op"),
        };
        let text = edits.apply(&input.text)?;
        Ok(json!({ "edits": replacements(&edits), "text": text }))
    }

    /// Each replacement of `edits` as `[start, end, "text"]`.
    fn replacements(edits: &Edits) -> Vec<Json> {
        edits
            .replacements()
            .iter()
            .map(|edit| json!([edit.range().start, edit.range().end, edit.text()]))
            .collect()
    }

    fn session(input: &Input) -> Result<Json, Error> {
        let mut session = Session::new(&input.text, &input.options()?)?;
        let mut refused = Vec::new();
        let asked = input.edits.as_deref().expect("a session names its edits");
        for (place, edit) in asked.iter().enumerate() {
            let path = steps(&edit.path);
            let value = new(&edit.value)?;
            let made = match edit.op.as_str() {
                "set" => session.set(&path, &value),
                "put" => session.put(&path, &value),
                "insert" => session.insert(&path, edit.key(), &value),
                "insert_at" => {
                    let index = edit.index.expect("insert_at names an index");
                    session.insert_at(&path, index, edit.key(), &value)
                }
                "remove" => session.remove(&path),
                "rename" => session.rename(&path, edit.key()),
                other => panic!("{other} is no op"),
            };
            if let Err(error) = made {
                refused.push(json!({
                    "edit": place,
                    "error": error.kind(),
                    "at": error.at(),
                    "line": error.line(),
                }));
            }
        }
        let edits = session.edits();
        assert_eq!(edits.apply(&input.text)?, session.text());
        Ok(json!({
            "text": session.text(),
            "edits": replacements(&edits),
            "refused": refused,
        }))
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/json"),
            "json",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
