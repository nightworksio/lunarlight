//! The JSON event format: one event as an object, and a batch as an array
//! of them (CloudEvents' JSON format, sections 3 and 4).

use std::collections::BTreeMap;

use lunarlight_encoding::{decode_base64, encode_base64_onto};
use lunarlight_json::{Document, Node, parse_unique, quote_into};

use crate::event::{DATA, Data, Event, SPEC_VERSION, VERSION, is_json, unread};
use crate::value::{self, Value};
use crate::{Error, Kind, Limits};

/// The media type of one event in the JSON format.
pub const EVENT_JSON: &str = "application/cloudevents+json";

/// The media type of a batch of events in the JSON format.
pub const BATCH_JSON: &str = "application/cloudevents-batch+json";

/// The member a document holds data that is bytes in, as base64.
const DATA_BASE64: &str = "data_base64";

impl Event {
    /// The event the bytes of a JSON document write.
    ///
    /// A member that is `null` is an attribute that is not set, and `null`
    /// in `data` is the value of JSON. A member no attribute has the name
    /// of is an extension, and is kept.
    ///
    /// # Errors
    ///
    /// An [`Error`], which names the attribute it is about.
    pub fn from_json(document: &[u8], limits: &Limits) -> Result<Self, Error> {
        read(document, limits, |document| one(&document.root(), limits))
    }

    /// The events the bytes of a JSON document of a batch write, in their
    /// order. An array of none is a batch of none.
    ///
    /// # Errors
    ///
    /// An [`Error`], which names the attribute it is about and the place of
    /// its event. A batch is read whole or not at all.
    pub fn batch_from_json(document: &[u8], limits: &Limits) -> Result<Vec<Self>, Error> {
        read(document, limits, |document| {
            let root = document.root();
            let lunarlight_json::Value::Array(events) = root.value() else {
                return Err(Error::new(Kind::NotABatch));
            };
            if events.len() > limits.most_events() {
                return Err(Error::new(Kind::TooManyEvents));
            }
            events
                .items()
                .enumerate()
                .map(|(place, event)| one(&event, limits).map_err(|error| error.of_event(place)))
                .collect()
        })
    }

    /// The event as a JSON document, compact: the version, the
    /// specification's attributes that are set, the extensions by name, and
    /// the data, a value of JSON as its producer wrote it.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut json = String::new();
        self.write(&mut json);
        json
    }

    /// `events` as the JSON document of a batch, each as
    /// [`to_json`](Self::to_json) writes it.
    #[must_use]
    pub fn batch_to_json(events: &[Self]) -> String {
        let mut json = String::from("[");
        for (place, event) in events.iter().enumerate() {
            if place > 0 {
                json.push(',');
            }
            event.write(&mut json);
        }
        json.push(']');
        json
    }

    /// Writes the event at the end of `json`.
    fn write(&self, json: &mut String) {
        json.push('{');
        quote_into(json, VERSION);
        json.push(':');
        quote_into(json, SPEC_VERSION);
        for (name, value) in self.attributes() {
            member(name, json);
            match &value {
                Value::Text(text) => quote_into(json, text),
                Value::Boolean(_) | Value::Integer(_) => json.push_str(&value.text()),
            }
        }
        match self.data() {
            None => {}
            Some(Data::Json(text)) => {
                member(DATA, json);
                json.push_str(text);
            }
            Some(Data::Text(text)) => {
                member(DATA, json);
                quote_into(json, text);
            }
            Some(Data::Bytes(bytes)) => {
                member(DATA_BASE64, json);
                json.push('"');
                encode_base64_onto(bytes, json);
                json.push('"');
            }
        }
        json.push('}');
    }
}

/// Writes the comma before a member that is not the first, its `name` and
/// its colon.
fn member(name: &str, json: &mut String) {
    json.push(',');
    quote_into(json, name);
    json.push(':');
}

/// What `answer` reads in the document `bytes` write, each name in it once,
/// within `limits`.
fn read<T>(
    bytes: &[u8],
    limits: &Limits,
    answer: impl FnOnce(&Document<'_>) -> Result<T, Error>,
) -> Result<T, Error> {
    if bytes.len() > limits.most_bytes() {
        return Err(Error::new(Kind::TooLarge));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Error::new(Kind::Json))?;
    let document =
        parse_unique(text, &limits.json()).map_err(|error| Error::new(unread(error.reason())))?;
    answer(&document)
}

/// The event `node` writes.
fn one(node: &Node<'_>, limits: &Limits) -> Result<Event, Error> {
    let lunarlight_json::Value::Object(object) = node.value() else {
        return Err(Error::new(Kind::NotAnEvent));
    };
    let mut held = BTreeMap::new();
    let mut plain = None;
    let mut base64 = None;
    for member in object.members() {
        match member.name() {
            DATA => plain = Some(member),
            DATA_BASE64 => base64 = Some(member),
            name => {
                value::named(name)?;
                if let Some(value) = attribute(name, &member)? {
                    held.insert(name.to_owned(), value);
                }
            }
        }
    }
    Event::assembled(held, limits, |media| match (plain, base64) {
        (None, None) => Ok(None),
        (Some(_), Some(_)) => Err(Error::about(Kind::BothData, DATA)),
        (None, Some(node)) => {
            let text = node
                .as_str()
                .ok_or_else(|| Error::about(Kind::Base64, DATA_BASE64))?;
            decode_base64(text)
                .map(|bytes| Some(Data::Bytes(bytes)))
                .ok_or_else(|| Error::about(Kind::Base64, DATA_BASE64))
        }
        (Some(node), None) if is_json(media) => Ok(Some(Data::Json(node.raw().to_owned()))),
        (Some(node), None) => node
            .as_str()
            .map(|text| Some(Data::Text(text.to_owned())))
            .ok_or_else(|| Error::about(Kind::Data, DATA)),
    })
}

/// The value of the attribute `name` that `node` writes, or nothing for
/// `null`, which is an attribute that is not set.
fn attribute(name: &str, node: &Node<'_>) -> Result<Option<Value>, Error> {
    match node.value() {
        lunarlight_json::Value::Null => Ok(None),
        lunarlight_json::Value::Bool(boolean) => Ok(Some(boolean.into())),
        lunarlight_json::Value::String(text) => Ok(Some(text.into())),
        lunarlight_json::Value::Number(number) => value::integer(number)
            .map(|number| Some(number.into()))
            .ok_or_else(|| Error::about(Kind::Type, name)),
        lunarlight_json::Value::Array(_) | lunarlight_json::Value::Object(_) => {
            Err(Error::about(Kind::Type, name))
        }
    }
}

#[cfg(test)]
mod tests;
