//! The shared vectors of `vectors/signature/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A vector's case says what it does.
//!
//! - `message/base/…`: `input` is `{ "message", "input" }`. `input` is a
//!   signature's input as `Signature-Input` writes one member's value, such
//!   as `("@method");created=1`. `expect` is `{ "ok": "<the base>" }`.
//! - `message/presented/…`: `input` is `{ "message", "pick", "most",
//!   "demands", "now" }`. `pick` is `{ "label": "…" }` or `{ "tag": "…" }`,
//!   `most` the bytes of each signature field read, and `now` seconds since
//!   the Unix epoch. `demands` is `{ "components", "alg", "nonce",
//!   "created", "expires", "skew", "longest" }`, each of which may be left
//!   out for its default: the components as identifiers, such as
//!   `"\"@method\";req"`, and `skew` and `longest` in seconds. `expect` is
//!   `{ "ok": { "label", "keyid", "signature", "base" } }`, the signature in
//!   base64 and `keyid` `null` where there is none.
//! - `digest/check/…`: `input` is `{ "field", "body", "most" }`, and
//!   `expect` is `{ "ok": "<the algorithm's key>" }`.
//! - `digest/write/…`: `input` is `{ "hash", "body" }`, and `expect` is
//!   `{ "ok": "<the field's value>" }`.
//! - `multibase/encode/…`: `input` is `{ "hex" }`, and `expect` is
//!   `{ "ok": "<the text>" }`.
//! - `multibase/decode/…`: `input` is `{ "text", "most" }`, and `expect`
//!   is `{ "ok": "<the bytes in hex>" }`, or the error `unreadable`.
//!
//! A message is `{ "method", "target", "headers" }` for a request, and
//! `{ "status", "headers", "request" }` for a response, `request` being a
//! request or left out. `headers` is a list of `[name, value]`. An error is
//! its kind's name.

#[cfg(test)]
mod embedded {
    //! `vectors/signature/`, as it was when the test was built.

    use include_dir::{Dir, DirEntry, include_dir};

    static DIRECTORY: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/signature");

    /// Every `.json` file under `directory`, as its case and its text.
    fn files(directory: &'static Dir) -> Vec<(String, &'static str)> {
        directory
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                DirEntry::Dir(directory) => files(directory),
                DirEntry::File(file) => vec![(
                    file.path().with_extension("").display().to_string(),
                    file.contents_utf8().unwrap(),
                )],
            })
            .collect()
    }

    /// Every vector of `vectors/signature/`.
    pub(crate) fn vectors() -> Vec<(String, &'static str)> {
        files(&DIRECTORY)
    }
}

#[cfg(test)]
mod runner {
    use std::fmt::Write as _;

    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use jiff::{SignedDuration, Timestamp};
    use lunarlight_http::Headers;
    use lunarlight_http::structured::{Member, parse_item, parse_list};
    use lunarlight_signature::digest::{self, Hash};
    use lunarlight_signature::message::{
        Component, Demands, Input, Message, Pick, Presented, Request,
    };
    use lunarlight_signature::multibase;
    use lunarlight_testkit::vectors::answer_every;
    use serde_json::{Value, json};

    use super::embedded;

    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    fn headers(value: &Value) -> Headers {
        Headers::received(value.as_array().unwrap().iter().map(|pair| {
            let pair = pair.as_array().unwrap();
            (text(&pair[0]).to_owned(), text(&pair[1]).to_owned())
        }))
    }

    /// The fields of a message and of the request it answers, held while
    /// the message borrows them.
    struct Held {
        own: Headers,
        answered: Option<Headers>,
    }

    fn held(message: &Value) -> Held {
        Held {
            own: headers(&message["headers"]),
            answered: message
                .get("request")
                .map(|request| headers(&request["headers"])),
        }
    }

    fn message<'a>(value: &'a Value, held: &'a Held) -> Message<'a> {
        let request = |value: &'a Value, headers: &'a Headers| Request {
            method: text(&value["method"]),
            target: text(&value["target"]),
            headers,
        };
        match value.get("status") {
            Some(status) => Message::Response {
                status: u16::try_from(status.as_u64().unwrap()).unwrap(),
                headers: &held.own,
                request: value
                    .get("request")
                    .zip(held.answered.as_ref())
                    .map(|(value, headers)| request(value, headers)),
            },
            None => Message::Request(request(value, &held.own)),
        }
    }

    fn base(input: &Value) -> Result<Value, &'static str> {
        let held = held(&input["message"]);
        let message = message(&input["message"], &held);
        let Some(Member::InnerList(list)) = parse_list(text(&input["input"])).unwrap().pop() else {
            panic!("an input is an inner list");
        };
        let input = Input::from_inner_list(list).ok_or("component")?;
        let base = input.base(&message).map_err(|error| error.name())?;
        Ok(json!(String::from_utf8(base.expose().clone()).unwrap()))
    }

    fn seconds(value: &Value) -> SignedDuration {
        SignedDuration::from_secs(value.as_i64().unwrap())
    }

    fn presented(input: &Value) -> Result<Value, &'static str> {
        let held = held(&input["message"]);
        let message = message(&input["message"], &held);
        let pick = match (input["pick"].get("label"), input["pick"].get("tag")) {
            (Some(label), None) => Pick::Label(text(label)),
            (None, Some(tag)) => Pick::Tag(text(tag)),
            _ => panic!("a pick is a label or a tag"),
        };
        let most = usize::try_from(input["most"].as_u64().unwrap()).unwrap();
        let shown = Presented::find(message.headers(), pick, most).map_err(|why| why.name())?;
        let wanted = &input["demands"];
        let components: Vec<Component> = wanted
            .get("components")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|identifier| {
                Component::from_identifier(&parse_item(text(identifier)).unwrap()).unwrap()
            })
            .collect();
        let mut demands = Demands::new(&components);
        demands.alg = wanted.get("alg").map(text);
        let flag =
            |name: &str, default: bool| wanted.get(name).map_or(default, |v| v.as_bool().unwrap());
        demands.nonce = flag("nonce", demands.nonce);
        demands.created = flag("created", demands.created);
        demands.expires = flag("expires", demands.expires);
        demands.skew = wanted.get("skew").map_or(demands.skew, seconds);
        demands.longest = wanted.get("longest").map(seconds).or(demands.longest);
        let now = Timestamp::from_second(input["now"].as_i64().unwrap()).unwrap();
        shown.meets(&demands, now).map_err(|why| why.name())?;
        let base = shown.base(&message).map_err(|error| error.name())?;
        Ok(json!({
            "label": shown.label(),
            "keyid": shown.input().keyid(),
            "signature": STANDARD.encode(shown.signature()),
            "base": String::from_utf8(base.expose().clone()).unwrap(),
        }))
    }

    fn hash(name: &str) -> Hash {
        Hash::from_key(name).unwrap_or_else(|| panic!("{name} is no algorithm"))
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
    }

    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
            .collect()
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Value) -> Value {
        let most = || usize::try_from(input["most"].as_u64().unwrap()).unwrap();
        let answered = if case.starts_with("message/base/") {
            base(input)
        } else if case.starts_with("message/presented/") {
            presented(input)
        } else if case.starts_with("digest/check/") {
            digest::check(
                text(&input["field"]),
                text(&input["body"]).as_bytes(),
                most(),
            )
            .map(|hash| json!(hash.key()))
            .map_err(digest::Unnamed::name)
        } else if case.starts_with("digest/write/") {
            Ok(json!(
                hash(text(&input["hash"])).field(text(&input["body"]).as_bytes())
            ))
        } else if case.starts_with("multibase/encode/") {
            Ok(json!(multibase::encode(&unhex(text(&input["hex"])))))
        } else if case.starts_with("multibase/decode/") {
            multibase::decode(text(&input["text"]), most())
                .map(|bytes| json!(hex(&bytes)))
                .ok_or("unreadable")
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(kind) => json!({ "error": kind }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = embedded::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Value = serde_json::from_str(text).unwrap();
            assert_eq!(vector["component"], "signature");
            assert_eq!(vector["case"], path.as_str());
            (vector["expect"].clone(), answer(&path, &vector["input"]))
        })
        .unwrap();
    }
}
