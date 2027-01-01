//! An event as CloudEvents 1.0 writes one, read from JSON and from HTTP
//! and written as both.
//!
//! An event crosses as its parts, a JSON object, whichever way it goes:
//!
//! ```text
//! { "id": "7f3a", "source": "/orders", "type": "com.example.order.placed",
//!   "datacontenttype": "…", "dataschema": "…", "subject": "…", "time": "…",
//!   "extensions": { "tenant": "acme", "tries": 2, "test": false },
//!   "data": { "json": "{\"total\":1250}" } }
//! ```
//!
//! Each but the first three is left out where the event has none. `data` is
//! `{ "json" }`, the text of a value of JSON, `{ "text" }`, or
//! `{ "base64" }`, bytes.
//!
//! [`received`] is every way in: a document of one event or of a batch is
//! the body of a message whose one header is its media type,
//! [`EVENT_JSON`] or [`BATCH_JSON`]. [`message`] is every way out: a
//! document is the body it answers. [`each`] reads a batch event by event.
//! [`checked`] holds parts a host wrote to
//! the rules, for a package whose events are made in its own language.
//!
//! A message's headers cross as text, so a package hands over those of the
//! event alone, each that starts with [`HEADER_PREFIX`] and `Content-Type`:
//! any other is passed over here, and may carry a credential.
//!
//! A failure is of the kind of the engine's error, with `attribute`, the
//! attribute it is about, and `event`, the place of its event in a batch,
//! in its detail where it names them.

use std::collections::BTreeMap;

use lunarlight_cloudevents::{Data, Error, Event, Kind, Limits, Message, Received, Value};
use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_http::Headers;
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

use crate::failure::{Failure, read, written};
use crate::given::never_null;
use crate::object::{Object, read_object};

pub use lunarlight_cloudevents::{BATCH_JSON, EVENT_JSON, HEADER_PREFIX};

/// An event as a host hands it over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Parts {
    id: String,
    source: String,
    r#type: String,
    datacontenttype: Option<String>,
    dataschema: Option<String>,
    subject: Option<String>,
    time: Option<String>,
    #[serde(default)]
    extensions: BTreeMap<String, Json>,
    data: Option<Payload>,
}

/// The data of an event, under the name of what it is.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Payload {
    Json(String),
    Text(String),
    Base64(String),
}

/// How much is read, each bound its default where it is left out.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    #[serde(default, deserialize_with = "never_null")]
    bytes: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    depth: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    extensions: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    events: Option<usize>,
}

impl Bounds {
    /// The limits `limits`, JSON, sets.
    fn read(limits: &str) -> Result<Limits, Failure> {
        let set: Self = read_object(limits)?;
        let default = Limits::new();
        Ok(default
            .bytes(set.bytes.unwrap_or(default.most_bytes()))
            .depth(set.depth.unwrap_or(default.most_depth()))
            .extensions(set.extensions.unwrap_or(default.most_extensions()))
            .events(set.events.unwrap_or(default.most_events())))
    }
}

impl Parts {
    /// The event, each part held to its rule, and data that is JSON to
    /// `limits`.
    fn event(self, limits: &Limits) -> Result<Event, Failure> {
        let media = self.datacontenttype.as_deref();
        let event = Event::new(&self.id, &self.source, &self.r#type)?;
        let mut event = match self.data {
            None => event.without_data(media),
            Some(Payload::Json(text)) => event.with_json(media, &text, limits),
            // A text of no media type is told so by the engine, which reads
            // the lack of one as JSON's.
            Some(Payload::Text(text)) => event.with_text(media.unwrap_or(JSON), text),
            Some(Payload::Base64(text)) => {
                let bytes = decode_base64(&text).ok_or_else(|| {
                    Failure::new(Failure::REQUEST, "the data of the event is not base64")
                })?;
                event.with_bytes(media, bytes)
            }
        }?;
        if let Some(schema) = &self.dataschema {
            event = event.with_schema(schema)?;
        }
        if let Some(subject) = &self.subject {
            event = event.with_subject(subject)?;
        }
        if let Some(time) = &self.time {
            event = event.with_time(time)?;
        }
        for (name, value) in self.extensions {
            event = match scalar(value) {
                Some(value) => event.with_extension(&name, value)?,
                None => return Err(untyped(event, &name)),
            };
        }
        Ok(event)
    }
}

/// The value of an extension `written` in a request, where it is of a type
/// an attribute has: a boolean, a whole number of 32 bits or a text.
fn scalar(written: Json) -> Option<Value> {
    match written {
        Json::Bool(boolean) => Some(boolean.into()),
        Json::Number(number) => Some(i32::try_from(number.as_i64()?).ok()?.into()),
        Json::String(text) => Some(text.into()),
        Json::Null | Json::Array(_) | Json::Object(_) => None,
    }
}

/// Why the extension `name`, whose value is of no type an attribute has, is
/// not one of `event`: its name, where that is none, and else its type, as
/// the engine refuses one it reads.
fn untyped(event: Event, name: &str) -> Failure {
    event
        .with_extension(name, false)
        .map_or_else(Failure::from, |_| {
            let kind = Kind::Type;
            Failure::new(kind.name(), format_args!("{name}: {kind}")).with("attribute", name)
        })
}

/// The media type data has where an event names none.
const JSON: &str = "application/json";

/// The limits of a value of JSON its own application wrote: its depth, and
/// no length, since the application holds it already.
const fn unbounded() -> Limits {
    Limits::new().bytes(usize::MAX)
}

/// The engine's refusal, as a host is told it.
impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let mut failure = Self::new(error.kind(), &error);
        if let Some(attribute) = error.attribute() {
            failure = failure.with("attribute", attribute);
        }
        if let Some(event) = error.event() {
            failure = failure.with("event", event);
        }
        failure
    }
}

/// `event` as its parts.
fn parts(event: &Event) -> Json {
    let mut parts: Map<String, Json> = [
        ("id", Some(event.id())),
        ("source", Some(event.source())),
        ("type", Some(event.event_type())),
        ("datacontenttype", event.content_type()),
        ("dataschema", event.schema()),
        ("subject", event.subject()),
        ("time", event.time()),
    ]
    .into_iter()
    .filter_map(|(name, text)| Some((name.to_owned(), text?.into())))
    .collect();
    let extensions: Map<String, Json> = event
        .extensions()
        .map(|(name, value)| {
            let value = match value {
                Value::Boolean(boolean) => (*boolean).into(),
                Value::Integer(number) => (*number).into(),
                Value::Text(text) => text.as_str().into(),
            };
            (name.to_owned(), value)
        })
        .collect();
    if !extensions.is_empty() {
        parts.insert("extensions".to_owned(), extensions.into());
    }
    if let Some(data) = event.data() {
        let data = match data {
            Data::Json(text) => json!({ "json": text }),
            Data::Text(text) => json!({ "text": text }),
            Data::Bytes(bytes) => json!({ "base64": encode_base64(bytes) }),
        };
        parts.insert("data".to_owned(), data);
    }
    parts.into()
}

/// The events of the message whose headers are `headers`, a JSON list of
/// `[name, value]`, and whose body is `body`, read within `limits`, a JSON
/// object of any of `bytes`, `depth`, `extensions` and `events`.
///
/// It answers `{ "mode", "events" }`: `binary`, `structured` or `batched`,
/// and the parts of each event, one unless the mode is `batched`.
///
/// # Errors
///
/// A [`Failure`] of the kind of the engine's error, and of kind `request`
/// where `headers` or `limits` is not JSON of that shape.
pub fn received(headers: &str, body: &[u8], limits: &str) -> Result<String, Failure> {
    let headers: Vec<(String, String)> = read(headers)?;
    let limits = Bounds::read(limits)?;
    let received = Received::read(&Headers::received(headers), body, &limits)?;
    let events: Vec<Json> = received.events.iter().map(parts).collect();
    Ok(written(
        &json!({ "mode": received.mode.name(), "events": events }),
    ))
}

/// What is answered for each event of the batch `document` writes in JSON,
/// read within `limits` as [`received`] reads them, in their order: the
/// parts of the event, or why it is none.
///
/// # Errors
///
/// A [`Failure`] of the kind of the engine's error where there is no batch to
/// read events from, and of kind `request` where `limits` is not JSON of that
/// shape.
pub fn judged(document: &[u8], limits: &str) -> Result<Vec<Result<Json, Failure>>, Failure> {
    let read = Event::each_of_batch(document, &Bounds::read(limits)?)?;
    Ok(read
        .into_iter()
        .map(|event| event.map(|event| parts(&event)).map_err(Failure::from))
        .collect())
}

/// The same as JSON, `{ "events" }`, each `{ "event" }`, its parts, or `{
/// "refused" }`, the failure as [`Failure::json`] writes one.
///
/// # Errors
///
/// As [`judged`]'s.
pub fn each(document: &[u8], limits: &str) -> Result<String, Failure> {
    let events: Vec<Json> = judged(document, limits)?
        .into_iter()
        .map(|event| match event {
            Ok(parts) => json!({ "event": parts }),
            Err(Failure {
                kind,
                message,
                detail,
                ..
            }) => json!({ "refused": { "kind": kind, "message": message, "detail": detail } }),
        })
        .collect();
    Ok(written(&json!({ "events": events })))
}

/// The parts of the event `event`, its parts as JSON, each held to its rule:
/// what is answered is what was handed over, a value of JSON without the
/// space around it.
///
/// # Errors
///
/// A [`Failure`] of the kind of the engine's error, and of kind `request`
/// where `event` is not JSON of the shape of the parts.
pub fn checked(event: &str) -> Result<String, Failure> {
    Ok(written(&parts(
        &read_object::<Parts>(event)?.event(&unbounded())?,
    )))
}

/// The message that carries `events`, a JSON list of their parts, in the
/// mode `mode`: `binary` or `structured`, which carry one, or `batched`.
///
/// It answers `{ "headers", "body" }`: each header a list of its name and
/// its value, and the body in base64.
///
/// # Errors
///
/// As [`checked`], but for the depth of the data, which is any. Of kind
/// `mode` where the binary mode would have the data read as the event, of
/// kind `charset` where it cannot carry a text, and of kind `request` where
/// `mode` is none, or carries one event and is handed another number of
/// them.
pub fn message(mode: &str, events: &str) -> Result<String, Failure> {
    // An event that is there was held to a depth as it was made or read, and
    // its reader may have named a deeper one than an application's own is.
    let limits = unbounded().depth(usize::MAX);
    let events = read::<Vec<Object<Parts>>>(events)?
        .into_iter()
        .map(|Object(parts)| parts.event(&limits))
        .collect::<Result<Vec<_>, _>>()?;
    let message = match (mode, events.as_slice()) {
        ("binary", [event]) => Message::binary(event)?,
        ("structured", [event]) => Message::structured(event),
        ("batched", events) => Message::batched(events),
        _ => {
            return Err(Failure::new(
                Failure::REQUEST,
                "a message is binary or structured and carries one event, or is batched",
            ));
        }
    };
    let headers: Vec<Json> = message
        .headers
        .iter()
        .map(|(name, value)| json!([name, value.expose().as_str()]))
        .collect();
    Ok(written(
        &json!({ "headers": headers, "body": encode_base64(&message.body) }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(text: &str) -> Json {
        serde_json::from_str(text).unwrap()
    }

    fn least() -> Json {
        json!({ "id": "1", "source": "/s", "type": "t" })
    }

    /// Why the least event with `more` is refused, and its detail.
    fn refused(name: &str, value: &Json) -> (&'static str, Json) {
        let mut event = least();
        event[name] = value.clone();
        let failure = checked(&event.to_string()).unwrap_err();
        (failure.kind, failure.detail.into())
    }

    #[test]
    fn parts_are_answered_as_they_were_handed_over() {
        let whole = json!({
            "id": "1",
            "source": "/s",
            "type": "t",
            "datacontenttype": "text/plain",
            "dataschema": "https://example.com/s",
            "subject": "x",
            "time": "2018-04-05T17:31:00Z",
            "extensions": { "a": true, "b": -5, "c": "d" },
            "data": { "text": "words" },
        });
        for event in [least(), whole] {
            assert_eq!(answer(&checked(&event.to_string()).unwrap()), event);
        }
        let mut event = least();
        event["data"] = json!({ "json": " [1] " });
        let answered = answer(&checked(&event.to_string()).unwrap());
        assert_eq!(answered["data"], json!({ "json": "[1]" }));
    }

    #[test]
    fn a_part_off_its_rule_is_told_by_its_attribute() {
        let about = |name: &str| json!({ "attribute": name });
        for (name, value, kind) in [
            ("id", json!(""), "empty"),
            ("dataschema", json!("/s"), "uri"),
            ("subject", json!(""), "empty"),
            ("time", json!("noon"), "time"),
            ("datacontenttype", json!("text"), "media_type"),
        ] {
            assert_eq!(refused(name, &value), (kind, about(name)));
        }
        let extension = refused("extensions", &json!({ "id": "x" }));
        assert_eq!(extension, ("name", about("id")));
        for value in [json!(1.5), json!(2_147_483_648_i64), json!([]), json!(null)] {
            let extension = refused("extensions", &json!({ "a": value }));
            assert_eq!(extension, ("type", about("a")), "{value}");
        }
        let unnamed = refused("extensions", &json!({ "A": null }));
        assert_eq!(unnamed, ("name", json!({})));
        let mut event = least();
        event["extensions"] = json!({ "a": null });
        assert_eq!(
            checked(&event.to_string()).unwrap_err().message,
            "a: the attribute is of a type it does not have"
        );
        for data in [json!({ "text": "x" }), json!({ "json": "{" })] {
            assert_eq!(refused("data", &data), ("data", about("data")));
        }
    }

    #[test]
    fn parts_of_another_shape_are_no_request() {
        for (name, value) in [
            ("more", json!(1)),
            ("id", json!(1)),
            ("extensions", json!(["a"])),
            ("data", json!({ "base64": "AA" })),
        ] {
            assert_eq!(refused(name, &value), ("request", json!({})), "{value}");
        }
        let kind = |failed: Result<String, Failure>| failed.unwrap_err().kind;
        // The parts of an event in the order the package names them, which
        // no host is told, and a part named twice.
        let listed = r#"["1","/s","t",null,null,null,null,{},null]"#;
        let twice = r#"{"id":"1","source":"/s","type":"t","id":"2"}"#;
        for parts in [listed, twice] {
            assert_eq!(kind(checked(parts)), "request", "{parts}");
            let events = format!("[{parts}]");
            assert_eq!(kind(message("batched", &events)), "request", "{parts}");
        }
        assert_eq!(kind(received("{}", b"", "{}")), "request");
        assert_eq!(kind(received("[]", b"", "[]")), "request");
        assert_eq!(kind(received("[]", b"", r#"{"lines":1}"#)), "request");
    }

    #[test]
    fn a_value_of_json_is_held_to_no_length_and_one_that_was_read_to_no_depth() {
        let own = |text: String| {
            let mut event = least();
            event["data"] = json!({ "json": text });
            event.to_string()
        };
        let long = own(format!("\"{}\"", "a".repeat(Limits::new().most_bytes())));
        assert!(checked(&long).is_ok());
        let most = Limits::new().most_depth();
        let nested = |depth: usize| own(format!("{}{}", "[".repeat(depth), "]".repeat(depth)));
        assert!(checked(&nested(most)).is_ok());
        let deeper = nested(most + 1);
        assert_eq!(checked(&deeper).unwrap_err().kind, "too_deep");
        for mode in ["binary", "structured", "batched"] {
            assert!(message(mode, &format!("[{deeper}]")).is_ok(), "{mode}");
        }
    }

    #[test]
    fn a_message_carries_one_event_unless_it_is_a_batch() {
        let one = json!([least()]).to_string();
        let two = json!([least(), least()]).to_string();
        for (mode, events) in [
            ("binary", "[]"),
            ("binary", two.as_str()),
            ("structured", two.as_str()),
            ("whole", one.as_str()),
        ] {
            let failure = message(mode, events).unwrap_err();
            assert_eq!(failure.kind, "request", "{mode}");
        }
        let batch = answer(&message("batched", &two).unwrap());
        assert_eq!(batch["headers"], json!([["content-type", BATCH_JSON]]));
        let body = decode_base64(batch["body"].as_str().unwrap()).unwrap();
        let headers = batch["headers"].to_string();
        let read = answer(&received(&headers, &body, "{}").unwrap());
        assert_eq!(
            read,
            json!({ "mode": "batched", "events": [least(), least()] })
        );

        // The event a batch is refused for is told by its place.
        let failure = received(&headers, b"[1]", "{}").unwrap_err();
        assert_eq!(failure.kind, "not_an_event");
        assert_eq!(Json::from(failure.detail), json!({ "event": 0 }));
        let bounded = received(&headers, &body, r#"{"events":1}"#).unwrap_err();
        assert_eq!(bounded.kind, "too_many_events");
    }
    #[test]
    fn each_event_of_a_batch_is_answered_or_refused_by_itself() {
        let batch = br#"[{"specversion":"1.0","id":"1","source":"/s","type":"t"},{"specversion":"1.0","id":"2","source":"/s","type":"t","time":"noon"}]"#;
        let read = answer(&each(batch, "{}").unwrap());
        let refused = Failure::from(
            Event::each_of_batch(batch, &Limits::new())
                .unwrap()
                .pop()
                .unwrap()
                .unwrap_err(),
        );
        assert_eq!(
            read,
            json!({ "events": [{ "event": least() }, { "refused": answer(&refused.json()) }] })
        );
        assert_eq!(refused.detail["event"], 1);
        assert_eq!(refused.detail["attribute"], "time");
        assert_eq!(each(b"{}", "{}").unwrap_err().kind, "not_a_batch");
        assert_eq!(
            each(batch, r#"{"events":1}"#).unwrap_err().kind,
            "too_many_events"
        );
        assert_eq!(each(batch, "[]").unwrap_err().kind, "request");
    }
}
