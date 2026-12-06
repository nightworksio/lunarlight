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
//! - `cavage/presented/…`: `input` is `{ "request" }`, a request as below,
//!   and may hold `bounds`, which is `{ "most", "covered" }`, and `demands`
//!   and `now` where the signature is held to them: `demands` is
//!   `{ "covered", "skew", "longest" }`, the last two in seconds and left
//!   out for their default, and `now` is seconds since the Unix epoch.
//!   `expect` is `{ "ok": { "key_id", "algorithm", "covered", "created",
//!   "expires", "signature", "string" } }`: the algorithm's name or `null`,
//!   the times in seconds or `null`, the signature in base64, and the
//!   signing string.
//! - `cavage/header/…`: `input` is `{ "key_id", "algorithm", "covered",
//!   "created", "expires", "signature" }`, the algorithm's name and the
//!   times in seconds each left out where there is none, and the signature
//!   in base64. `expect` is `{ "ok": "<the header's value>" }`.
//! - `cavage/digest/check/…` and `cavage/digest/write/…`: as the two of
//!   `digest/`, for the `Digest` header.
//! - `proof/unproved/…`: `input` is `{ "document", "options", "signature" }`
//!   and may hold `bytes` and `depth`, the limits the document is read
//!   within. `document` is the document's text, `options` is `{ "method",
//!   "purpose", "created", "expires", "others" }`, the times as RFC 3339
//!   writes them and `others` a list of `[name, value]`, each of the last
//!   three left out where there is none, and `signature` the signature the
//!   proof is completed with, in base64. `expect` is `{ "ok": { "message",
//!   "proved" } }`: the bytes to sign, in base64, and the document's text
//!   with its proof.
//! - `proof/shown/…`: `input` is `{ "document" }` and may hold `bytes` and
//!   `depth`, and `demands` and `now` where the proof is held to them:
//!   `demands` is `{ "purpose", "created", "skew" }`, the last two of which
//!   may be left out for their default, `skew` in seconds, and `now` is a
//!   time as RFC 3339 writes it. `expect` is `{ "ok": { "method",
//!   "purpose", "created", "expires", "signature", "message" } }`, the
//!   times as written or `null`, and the signature and the bytes it must
//!   be of in base64.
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
                DirEntry::File(file) if file.path().extension().is_some_and(|it| it == "json") => {
                    vec![(
                        file.path().with_extension("").display().to_string(),
                        file.contents_utf8().unwrap(),
                    )]
                }
                // A licence beside the vectors it covers is no vector.
                DirEntry::File(_) => Vec::new(),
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
    use lunarlight_json::Limits;
    use lunarlight_signature::cavage;
    use lunarlight_signature::digest::{self, Hash};
    use lunarlight_signature::message::{
        Component, Demands, Input, Message, Pick, Presented, Request,
    };
    use lunarlight_signature::multibase;
    use lunarlight_signature::proof;
    use lunarlight_testkit::FakeClock;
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

    fn stamp(value: &Value) -> Timestamp {
        Timestamp::from_second(value.as_i64().unwrap()).unwrap()
    }

    fn count(value: &Value) -> usize {
        usize::try_from(value.as_u64().unwrap()).unwrap()
    }

    fn older(input: &Value) -> Result<Value, &'static str> {
        let held = held(&input["request"]);
        let Message::Request(request) = message(&input["request"], &held) else {
            panic!("the older signatures sign a request");
        };
        let mut bounds = cavage::Bounds::new();
        if let Some(wanted) = input.get("bounds") {
            bounds.most = wanted.get("most").map_or(bounds.most, count);
            bounds.covered = wanted.get("covered").map_or(bounds.covered, count);
        }
        let shown = cavage::Presented::find(request.headers, bounds).map_err(|why| why.name())?;
        if let Some(wanted) = input.get("demands") {
            let covered: Vec<&str> = wanted["covered"]
                .as_array()
                .unwrap()
                .iter()
                .map(text)
                .collect();
            let mut demands = cavage::Demands::new(&covered);
            demands.skew = wanted.get("skew").map_or(demands.skew, seconds);
            demands.longest = wanted.get("longest").map_or(demands.longest, seconds);
            shown
                .meets(&demands, &request, &FakeClock::at(stamp(&input["now"])))
                .map_err(|why| why.name())?;
        }
        let string = shown.signing_string(&request).map_err(|why| why.name())?;
        let at = |at: Option<Timestamp>| at.map(Timestamp::as_second);
        Ok(json!({
            "key_id": shown.input().key_id(),
            "algorithm": shown.input().algorithm().map(cavage::Named::name),
            "covered": shown.input().covered(),
            "created": at(shown.input().created()),
            "expires": at(shown.input().expires()),
            "signature": STANDARD.encode(shown.signature()),
            "string": String::from_utf8(string.expose().clone()).unwrap(),
        }))
    }

    /// The input of an older signature a vector describes.
    fn older_input(input: &Value) -> cavage::Input {
        let covered = input["covered"].as_array().unwrap().iter().map(text);
        let mut made = cavage::Input::new(text(&input["key_id"]), covered);
        if let Some(name) = input.get("algorithm") {
            made = made.with_algorithm(cavage::Named::from_name(text(name)).unwrap());
        }
        if let Some(at) = input.get("created") {
            made = made.with_created(stamp(at));
        }
        if let Some(at) = input.get("expires") {
            made = made.with_expires(stamp(at));
        }
        made
    }

    fn older_header(input: &Value) -> Result<Value, &'static str> {
        let signature = STANDARD.decode(text(&input["signature"])).unwrap();
        older_input(input)
            .header(&signature)
            .map(|header| json!(header))
            .map_err(|why| why.name())
    }

    /// The limits a document of `input` is read within.
    fn limits(input: &Value) -> Limits {
        let limit = |name: &str, default: usize| {
            input.get(name).map_or(default, |limit| {
                usize::try_from(limit.as_u64().unwrap()).unwrap()
            })
        };
        let default = Limits::default();
        Limits::new(
            limit("bytes", default.bytes()),
            limit("depth", default.depth()),
        )
    }

    fn time(value: &Value) -> Timestamp {
        text(value).parse().unwrap()
    }

    fn unproved(input: &Value) -> Result<Value, &'static str> {
        let wanted = &input["options"];
        let others: Vec<(&str, &str)> = wanted
            .get("others")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|pair| (text(&pair[0]), text(&pair[1])))
            .collect();
        let options = proof::Options {
            created: wanted.get("created").map(time),
            expires: wanted.get("expires").map(time),
            others: &others,
            ..proof::Options::new(text(&wanted["method"]), text(&wanted["purpose"]))
        };
        let ready = proof::unproved(text(&input["document"]), &options, limits(input))
            .map_err(|why| why.name())?;
        let signature = STANDARD.decode(text(&input["signature"])).unwrap();
        Ok(json!({
            "message": STANDARD.encode(ready.message()),
            "proved": ready.proved(&signature),
        }))
    }

    fn shown(input: &Value) -> Result<Value, &'static str> {
        let shown =
            proof::shown(text(&input["document"]), limits(input)).map_err(|why| why.name())?;
        if let Some(wanted) = input.get("demands") {
            let mut demands = proof::Demands::new(text(&wanted["purpose"]));
            demands.created = wanted
                .get("created")
                .map_or(demands.created, |flag| flag.as_bool().unwrap());
            demands.skew = wanted.get("skew").map_or(demands.skew, seconds);
            shown
                .meets(&demands, &FakeClock::at(time(&input["now"])))
                .map_err(|why| why.name())?;
        }
        Ok(json!({
            "method": shown.method(),
            "purpose": shown.purpose(),
            "created": shown.created(),
            "expires": shown.expires(),
            "signature": STANDARD.encode(shown.signature()),
            "message": STANDARD.encode(shown.message()),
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
        } else if case.starts_with("cavage/presented/") {
            older(input)
        } else if case.starts_with("cavage/header/") {
            older_header(input)
        } else if case.starts_with("cavage/digest/check/") {
            cavage::digest::check(
                text(&input["field"]),
                text(&input["body"]).as_bytes(),
                most(),
            )
            .map(|hash| json!(hash.key()))
            .map_err(digest::Unnamed::name)
        } else if case.starts_with("cavage/digest/write/") {
            Ok(json!(cavage::digest::field(
                hash(text(&input["hash"])),
                text(&input["body"]).as_bytes()
            )))
        } else if case.starts_with("proof/unproved/") {
            unproved(input)
        } else if case.starts_with("proof/shown/") {
            shown(input)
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
