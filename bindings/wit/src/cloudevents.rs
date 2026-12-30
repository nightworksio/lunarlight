//! An event as CloudEvents 1.0 writes one.

use lunarlight_bridge::{Failure as Failed, cloudevents};

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::cloudevents::{
    Arrived, Event, Failure, Guest, Limits, Mode, Refusal, Sent,
};
use crate::crossing::{Request, answered, kind};

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        // Every case an event is refused for holds what it is about, which
        // holds nothing where the detail says nothing.
        let about = failure.detail.clone().into();
        Self {
            kind: kind(&failure, Some(about), Refusal::Other),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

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
