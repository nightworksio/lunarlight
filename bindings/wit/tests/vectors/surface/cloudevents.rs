//! `cloudevents`, over the component.

use lunarlight_encoding::encode_base64;
use serde_json::{Value, json};

use super::{Failure, failed, lean, typed};
use crate::caller::nightworksio::lunarlight::cloudevents as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        // A case holds what it is about, as the bridge's detail says it.
        failed(&failure.kind, failure.message, |about| about)
    }
}

/// The parts of `event`, as the bridge writes them.
fn parts(event: &wit::Event) -> Value {
    let mut parts = lean(serde_json::to_value(event).unwrap());
    if parts["extensions"] == json!({}) {
        parts.as_object_mut().unwrap().remove("extensions");
    }
    parts
}

pub fn received(headers: &str, body: &[u8], limits: &str) -> Result<String, Failure> {
    let headers: Vec<(String, String)> = serde_json::from_str(headers).unwrap();
    let limits: wit::Limits = typed(limits, &[]).unwrap();
    let arrived = wit::received(&headers, body, limits)?;
    let events: Vec<Value> = arrived.events.iter().map(parts).collect();
    Ok(json!({ "mode": arrived.mode, "events": events }).to_string())
}

pub fn each(document: &[u8], limits: &str) -> Result<String, Failure> {
    let limits: wit::Limits = typed(limits, &[]).unwrap();
    let judged: Vec<Value> = wit::each(document, limits)?
        .into_iter()
        .map(|event| match event {
            wit::Judged::Event(event) => json!({ "event": parts(&event) }),
            wit::Judged::Refused(refused) => {
                let refused: Value = serde_json::from_str(&Failure::from(refused).json()).unwrap();
                json!({ "refused": refused })
            }
        })
        .collect();
    Ok(json!({ "events": judged }).to_string())
}

pub fn message(mode: &str, events: &str) -> Result<String, Failure> {
    let mode: wit::Mode = serde_json::from_value(mode.into()).unwrap();
    let events: Vec<wit::Event> = typed(events, &[]).unwrap();
    let sent = wit::message(mode, &events)?;
    Ok(json!({ "headers": sent.headers, "body": encode_base64(&sent.body) }).to_string())
}

/// An event that is checked is answered as it was handed over, its data as
/// the text it was.
#[test]
fn an_event_is_checked() {
    let event =
        json!({ "id": "7f3a", "source": "/orders", "type": "placed", "data": { "json": "{ }" } });
    let event: wit::Event = typed(&event.to_string(), &[]).unwrap();
    let checked = wit::checked(&event).unwrap();
    assert!(matches!(checked.data, Some(wit::Data::Json(text)) if text == "{ }"));
    let nameless = wit::Event {
        id: String::new(),
        ..event
    };
    // The case it is refused for holds the attribute it is about.
    let refused = Failure::from(wit::checked(&nameless).unwrap_err());
    assert_eq!(refused.detail["attribute"], "id");
}
