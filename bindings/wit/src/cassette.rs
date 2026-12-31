//! Cassettes of HTTP exchanges.

use lunarlight_bridge::{Failure as Failed, Step, Task, cassette};
use serde_json::{Map, Value, json};

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::cassette::{
    Cassette, CassetteBorrow, Exchanges, Failure, Guest, GuestCassette, GuestRecorder, GuestReplay,
    GuestSent, Recorder, Refusal, Replay, Replaying, Request as Asked, Response, Scrub,
    SendFailure, SendRefusal, Sending, Sent, ToldBorrow, Unanswered,
};
use crate::crossing::{Request, answered, kind, quiet};
use crate::redact::{Clock, about};

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        let detail = &failure.detail;
        let about = match failure.kind {
            "leak" => detail.get("places").cloned(),
            // A name that is not misspelt is there, as none.
            "invalid" => Some(detail.get("meant").cloned().unwrap_or_default()),
            "strayed" => Some(detail.clone().into()),
            _ => about(&failure),
        };
        Self {
            kind: kind(&failure, about, Refusal::Other),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

impl From<Failed> for SendFailure {
    fn from(failure: Failed) -> Self {
        let unanswered = serde_json::from_value(failure.kind.into());
        Self {
            kind: unanswered.map_or_else(
                |_| kind(&failure, None, SendRefusal::Other),
                SendRefusal::Unanswered,
            ),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

/// The scrub `scrub`, as the bridge reads one.
fn scrubbing(scrub: &Scrub<'_>) -> Result<Request, Failed> {
    let mut request = Request::of(scrub)?;
    if let Value::Object(fields) = &mut request.json {
        // Rules that say nothing are none, and the scrub keeps its own.
        if fields.get("rules") == Some(&Value::Object(Map::new())) {
            fields.remove("rules");
        }
        if let Some(ids) = &scrub.renumbering {
            let ids = json!({ "digits": [ids.fewest, ids.most], "first": ids.first });
            fields.insert("renumbering".to_owned(), ids);
        }
    }
    Ok(request)
}

/// A cassette.
pub struct Recorded(cassette::Cassette);

impl GuestCassette for Recorded {
    fn read(text: String, bytes: Option<u32>) -> Result<Cassette, Failure> {
        quiet();
        let limits = bytes.map_or_else(|| json!({}), |bytes| json!({ "bytes": bytes }));
        let read = cassette::Cassette::read(&text, &limits.to_string())?;
        Ok(Cassette::new(Self(read)))
    }

    fn exchanges(&self) -> Exchanges {
        answered(&self.0.exchanges()).unwrap_or(Exchanges {
            recorded_at: None,
            exchanges: Vec::new(),
        })
    }

    fn written(&self) -> Result<String, Failure> {
        Ok(self.0.written()?)
    }

    fn scrubbed(&self, scrub: Scrub<'_>) -> Result<Cassette, Failure> {
        let scrub = scrubbing(&scrub)?;
        let scrubbed = self.0.scrubbed(&scrub.text(), &scrub.secrets())?;
        Ok(Cassette::new(Self(scrubbed)))
    }
}

/// A cassette played back.
pub struct Played(cassette::Replay);

impl GuestReplay for Played {
    fn new(cassette: CassetteBorrow<'_>, rules: Replaying) -> Result<Replay, Failure> {
        let rules = Request::of(&rules)?.text();
        let replay = cassette::Replay::new(&cassette.get::<Recorded>().0, &rules)?;
        Ok(Replay::new(Self(replay)))
    }

    fn send(&self, request: Asked<'_>) -> Result<Response, SendFailure> {
        let request = Request::of(&request)?;
        Ok(answered(
            &self.0.send(&request.text(), &request.secrets())?,
        )?)
    }

    fn finish(&self) -> Result<(), Failure> {
        Ok(self.0.finish()?)
    }
}

/// A send that waits for the host's client.
pub struct Waiting(Task<String>);

/// What `step` of a send comes to.
fn sending(step: Step<String>) -> Sending {
    match step {
        Step::Done(done) => {
            let response = done.and_then(|done| answered(&done));
            Sending::Done(response.map_err(SendFailure::from))
        }
        Step::Asks(task) => Sending::Asks(Sent::new(Waiting(task))),
    }
}

impl GuestSent for Waiting {
    fn answer(sent: Sent, response: Result<Response, Unanswered>) -> Sending {
        let answer = match response {
            Ok(response) => json!({ "ok": response }),
            Err(unanswered) => json!({ "error": unanswered }),
        };
        sending(sent.into_inner::<Self>().0.answer(&answer.to_string()))
    }
}

/// A recorder.
pub struct Recording(cassette::Recorder);

impl GuestRecorder for Recording {
    fn new(
        scrub: Scrub<'_>,
        timing: bool,
        naming: bool,
        told: ToldBorrow<'_>,
    ) -> Result<Recorder, Failure> {
        let scrub = scrubbing(&scrub)?;
        let recording = json!({ "scrub": &scrub.json, "timing": timing, "naming": naming });
        let told = told.get::<Clock>().0.clone();
        let recorder =
            cassette::Recorder::new(&recording.to_string(), &scrub.secrets(), move || told.now())?;
        Ok(Recorder::new(Self(recorder)))
    }

    fn send(&self, request: Asked<'_>) -> Sending {
        match Request::of(&request) {
            Ok(request) => sending(self.0.send(&request.text(), &request.secrets())),
            Err(failure) => Sending::Done(Err(failure.into())),
        }
    }

    fn cassette(&self) -> Result<Cassette, Failure> {
        Ok(Cassette::new(Recorded(self.0.cassette()?)))
    }
}

impl Guest for Component {
    type Cassette = Recorded;
    type Recorder = Recording;
    type Replay = Played;
    type Sent = Waiting;
}
