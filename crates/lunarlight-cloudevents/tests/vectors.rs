//! The shared vectors of `vectors/cloudevents/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is the directories its path begins with. An event is
//! written the same way in all of them, as an object of its parts:
//!
//! ```text
//! { "id", "source", "type", "datacontenttype", "dataschema", "subject",
//!   "time", "extensions": { "<name>": <boolean, whole number or text> },
//!   "data": { "json": "<text>" } | { "text": "<text>" } | { "base64": "<base64>" } }
//! ```
//!
//! Each but the first three is left out where the event has none. The data
//! is a value of JSON by the text that writes it, a text, or bytes.
//!
//! - `json/read/…`: `input` holds `document`, the text of a document, or
//!   `document_base64`, its bytes, and may hold `limits`, any of `bytes`,
//!   `depth`, `extensions` and `events`, the rest their defaults. `ok` is
//!   the event.
//! - `json/batch/…`: the same of a batch, and `ok` is the list of its
//!   events.
//! - `json/each/…`: the same of a batch, and `ok` is the list of what is
//!   answered for each of its events: `{ "ok": <event> }`, or an error as
//!   below.
//! - `json/write/…`: `input` holds `event`, whose parts are given one by
//!   one, and `ok` is its document as a text.
//! - `http/read/…`: `input` holds `headers`, each a name and its value, in
//!   order, and `body`, a text, or `body_base64`, and may hold `limits`.
//!   `ok` is `{ "mode", "events" }`.
//! - `http/write/…`: `input` holds `mode`, `binary`, `structured` or
//!   `batched`, and `events`, one unless the mode is `batched`. `ok` is
//!   `{ "headers", "body" }`, or `body_base64` where the body is no text.
//!
//! An error is its kind, and beside it `attribute`, the attribute it is
//! about, and `event`, the place of the event in its batch, each where it
//! names one.
//!
//! The cases named `spec-…` are the examples of the specification, its JSON
//! format and its HTTP binding, at version 1.0.2, with the data they leave
//! out put in.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_cloudevents::{Data, Error, Event, Limits, Message, Received, Value};
    use lunarlight_encoding::{decode_base64, encode_base64};
    use lunarlight_http::Headers;
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Map, Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        document: Option<String>,
        document_base64: Option<String>,
        limits: Option<Bounds>,
        event: Option<Parts>,
        headers: Option<Vec<(String, String)>>,
        body: Option<String>,
        body_base64: Option<String>,
        mode: Option<String>,
        events: Option<Vec<Parts>>,
    }

    /// The limits a vector sets, each its default where it sets none.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: Option<usize>,
        depth: Option<usize>,
        extensions: Option<usize>,
        events: Option<usize>,
    }

    /// An event as a vector writes it.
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

    /// The data of an event, as a vector writes it.
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Payload {
        Json(String),
        Text(String),
        Base64(String),
    }

    impl Bounds {
        fn limits(&self) -> Limits {
            let default = Limits::new();
            Limits::new()
                .bytes(self.bytes.unwrap_or(default.most_bytes()))
                .depth(self.depth.unwrap_or(default.most_depth()))
                .extensions(self.extensions.unwrap_or(default.most_extensions()))
                .events(self.events.unwrap_or(default.most_events()))
        }
    }

    impl Parts {
        /// The event, each of its parts given to it.
        fn event(self) -> Result<Event, Error> {
            let media = self.datacontenttype.as_deref();
            let mut event = Event::new(&self.id, &self.source, &self.r#type)?;
            event = match self.data {
                None => event.without_data(media)?,
                Some(Payload::Json(text)) => event.with_json(media, &text, &Limits::new())?,
                Some(Payload::Text(text)) => {
                    event.with_text(media.expect("a text is of a media type"), text)?
                }
                Some(Payload::Base64(bytes)) => event.with_bytes(media, bytes_of(&bytes))?,
            };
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
                event = event.with_extension(&name, value_of(&value))?;
            }
            Ok(event)
        }
    }

    /// The bytes `text` writes in base64.
    fn bytes_of(text: &str) -> Vec<u8> {
        decode_base64(text).expect("a vector's bytes are base64")
    }

    /// The value of an extension `written` in a vector.
    fn value_of(written: &Json) -> Value {
        if let Some(boolean) = written.as_bool() {
            return boolean.into();
        }
        if let Some(number) = written.as_i64() {
            return i32::try_from(number).expect("32 bits").into();
        }
        written.as_str().expect("a text").into()
    }

    /// `event` as a vector writes it.
    fn parts(event: &Event) -> Json {
        let mut parts = Map::new();
        for (name, text) in [
            ("id", Some(event.id())),
            ("source", Some(event.source())),
            ("type", Some(event.event_type())),
            ("datacontenttype", event.content_type()),
            ("dataschema", event.schema()),
            ("subject", event.subject()),
            ("time", event.time()),
        ] {
            if let Some(text) = text {
                parts.insert(name.to_owned(), text.into());
            }
        }
        let extensions: Map<String, Json> = event
            .extensions()
            .map(|(name, value)| {
                let written = match value {
                    Value::Boolean(boolean) => json!(boolean),
                    Value::Integer(number) => json!(number),
                    Value::Text(text) => json!(text),
                };
                (name.to_owned(), written)
            })
            .collect();
        if !extensions.is_empty() {
            parts.insert("extensions".to_owned(), Json::Object(extensions));
        }
        if let Some(data) = event.data() {
            let data = match data {
                Data::Json(text) => json!({ "json": text }),
                Data::Text(text) => json!({ "text": text }),
                Data::Bytes(bytes) => json!({ "base64": encode_base64(bytes) }),
            };
            parts.insert("data".to_owned(), data);
        }
        Json::Object(parts)
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: Input) -> Json {
        let limits = input
            .limits
            .as_ref()
            .map_or_else(Limits::new, Bounds::limits);
        let document = || either(input.document.as_deref(), input.document_base64.as_deref());
        let body = || either(input.body.as_deref(), input.body_base64.as_deref());
        let answered = if case.starts_with("json/read/") {
            Event::from_json(&document(), &limits).map(|event| parts(&event))
        } else if case.starts_with("json/batch/") {
            Event::batch_from_json(&document(), &limits)
                .map(|events| events.iter().map(parts).collect())
        } else if case.starts_with("json/each/") {
            Event::each_of_batch(&document(), &limits).map(|read| {
                read.into_iter()
                    .map(|read| told(read.map(|event| parts(&event))))
                    .collect()
            })
        } else if case.starts_with("json/write/") {
            input
                .event
                .expect("an event")
                .event()
                .map(|event| event.to_json().into())
        } else if case.starts_with("http/read/") {
            let headers = Headers::received(input.headers.clone().expect("headers"));
            Received::read(&headers, &body(), &limits).map(|received| {
                let events: Vec<Json> = received.events.iter().map(parts).collect();
                json!({ "mode": received.mode.name(), "events": events })
            })
        } else if case.starts_with("http/write/") {
            let mode = input.mode.expect("a mode");
            message(&mode, input.events.expect("events"))
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        told(answered)
    }

    /// `answered` as a vector holds it.
    fn told(answered: Result<Json, Error>) -> Json {
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => {
                let mut refused = json!({ "error": error.kind() });
                if let Some(attribute) = error.attribute() {
                    refused["attribute"] = json!(attribute);
                }
                if let Some(event) = error.event() {
                    refused["event"] = json!(event);
                }
                refused
            }
        }
    }

    /// The bytes of `text`, or those `base64` writes.
    fn either(text: Option<&str>, base64: Option<&str>) -> Vec<u8> {
        assert!(text.is_none() || base64.is_none(), "a text or bytes");
        text.map(|text| text.as_bytes().to_vec())
            .or_else(|| base64.map(bytes_of))
            .expect("a text or bytes")
    }

    /// The message that carries `events` in the mode `mode`, as a vector
    /// writes it.
    fn message(mode: &str, events: Vec<Parts>) -> Result<Json, Error> {
        let events = events
            .into_iter()
            .map(Parts::event)
            .collect::<Result<Vec<_>, _>>()?;
        let one = || {
            assert_eq!(events.len(), 1, "one event in the mode {mode}");
            &events[0]
        };
        let message = match mode {
            "binary" => Message::binary(one())?,
            "structured" => Message::structured(one()),
            "batched" => Message::batched(&events),
            _ => panic!("{mode} is no mode this runner knows"),
        };
        assert_eq!(message.headers.unsendable(), None);
        let headers: Vec<(String, String)> = message
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().to_string()))
            .collect();
        Ok(match std::str::from_utf8(&message.body) {
            Ok(text) => json!({ "headers": headers, "body": text }),
            Err(_) => json!({ "headers": headers, "body_base64": encode_base64(&message.body) }),
        })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/cloudevents"),
            "cloudevents",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
