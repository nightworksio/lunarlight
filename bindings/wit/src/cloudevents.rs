//! An event as CloudEvents 1.0 writes one.

use lunarlight_bridge::cloudevents;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::cloudevents::{
    Arrived, Event, Failure, Guest, Judged, Limits, Mode, Refusal, Sent,
};
use crate::crossing::{Request, answered, whole};

refused!(Failure, Refusal, whole);

/// The name of `mode`, as the bridge takes it.
const fn name(mode: Mode) -> &'static str {
    match mode {
        Mode::Binary => "binary",
        Mode::Structured => "structured",
        Mode::Batched => "batched",
    }
}

impl Guest for Component {
    fn received(
        headers: Vec<(String, String)>,
        body: Vec<u8>,
        limits: Limits,
    ) -> Result<Arrived, Failure> {
        let headers = Request::of(&headers)?.text();
        let limits = Request::of(&limits)?.text();
        Ok(answered(&cloudevents::received(&headers, &body, &limits)?)?)
    }

    fn each(document: Vec<u8>, limits: Limits) -> Result<Vec<Judged>, Failure> {
        let limits = Request::of(&limits)?.text();
        cloudevents::judged(&document, &limits)?
            .into_iter()
            .map(|event| match event {
                Ok(parts) => Ok(Judged::Event(answered(&parts.to_string())?)),
                Err(refused) => Ok(Judged::Refused(refused.into())),
            })
            .collect()
    }

    fn checked(event: Event) -> Result<Event, Failure> {
        Ok(answered(&cloudevents::checked(
            &Request::of(&event)?.text(),
        )?)?)
    }

    fn message(mode: Mode, events: Vec<Event>) -> Result<Sent, Failure> {
        let events = Request::of(&events)?.text();
        Ok(answered(&cloudevents::message(name(mode), &events)?)?)
    }
}
