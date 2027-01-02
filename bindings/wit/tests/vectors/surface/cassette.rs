//! `cassette`, over the component.

use serde_json::{Value, json};

use super::secret::Secret;
use super::{Failure, failed, typed};
use crate::caller::nightworksio::lunarlight::cassette as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        let name = match failure.kind {
            wit::Refusal::Leak(_) => "places",
            wit::Refusal::Invalid(_) => "meant",
            _ => "",
        };
        let kind = match &failure.kind {
            // The world has a path template's own kinds by their name alone.
            wit::Refusal::Other(kind) => json!(kind),
            kind => json!(kind),
        };
        failed(&kind, failure.message, |about| match name {
            "" => about,
            name => json!({ name: about }),
        })
    }
}

impl From<wit::SendFailure> for Failure {
    fn from(failure: wit::SendFailure) -> Self {
        let kind = match failure.kind {
            wit::SendRefusal::Request => json!("request"),
            wit::SendRefusal::Unanswered(why) => json!(why),
            wit::SendRefusal::Other(kind) => json!({ "other": kind }),
        };
        failed(&kind, failure.message, |_| Value::Null)
    }
}

/// `body` as the bridge writes one: its text, or its bytes in base64 where
/// it is none.
fn body(bytes: &[u8]) -> Value {
    match std::str::from_utf8(bytes) {
        Ok(text) => json!({ "text": text }),
        Err(_) => json!({ "base64": lunarlight_encoding::encode_base64(bytes) }),
    }
}

/// A held body, as the bridge writes one.
fn held(body: &wit::HeldBody) -> Value {
    serde_json::to_value(body).unwrap()
}

pub struct Cassette(pub wit::Cassette);

impl Cassette {
    pub fn read(text: &str, limits: &str) -> Result<Self, Failure> {
        let limits: Value = serde_json::from_str(limits).unwrap();
        let bytes = limits["bytes"].as_u64();
        let bytes = bytes.map(|bytes| u32::try_from(bytes).unwrap());
        Ok(Self(wit::Cassette::read(text, bytes)?))
    }

    pub fn exchanges(&self) -> String {
        let held_all = self.0.exchanges().unwrap();
        let exchanges = held_all.exchanges.iter().map(|exchange| {
            let request = &exchange.request;
            let (name, outcome) = match &exchange.outcome {
                wit::Outcome::Response(response) => (
                    "response",
                    json!({
                        "status": response.status,
                        "headers": response.headers,
                        "body": held(&response.body),
                    }),
                ),
                wit::Outcome::Failure(why) => ("failure", json!(why)),
            };
            let mut written = json!({
                "request": {
                    "method": request.method,
                    "url": request.url,
                    "headers": request.headers,
                    "body": held(&request.body),
                },
                name: outcome,
                "latency_ms": exchange.latency_ms,
            });
            if let Some(why) = &exchange.unconnected {
                written["unconnected"] = json!(why);
            }
            written
        });
        let exchanges: Vec<Value> = exchanges.collect();
        json!({ "recorded_at": held_all.recorded_at, "exchanges": exchanges }).to_string()
    }

    pub fn written(&self) -> Result<String, Failure> {
        Ok(self.0.written()?)
    }

    pub fn scrubbed(&self, scrub: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let mut given: Value = serde_json::from_str(scrub).unwrap();
        if given["rules"].is_null() {
            given["rules"] = json!({});
        }
        let ids = given["renumbering"].take();
        if !ids.is_null() {
            let digits = &ids["digits"];
            let (fewest, most) = (&digits[0], &digits[1]);
            given["renumbering"] = json!({ "fewest": fewest, "most": most, "first": ids["first"] });
        }
        let scrub: wit::Scrub<'_> = typed(&given.to_string(), secrets).unwrap();
        Ok(Self(self.0.scrubbed(&scrub)?))
    }
}

pub struct Replay(wit::Replay);

impl Replay {
    pub fn new(cassette: &Cassette, rules: &str) -> Result<Self, Failure> {
        let rules: wit::Replaying = typed(rules, &[]).unwrap();
        Ok(Self(wit::Replay::new(&cassette.0, &rules)?))
    }

    pub fn send(&self, request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
        let request: wit::Request<'_> = typed(request, secrets).unwrap();
        let response = self.0.send(&request)?;
        Ok(json!({
            "status": response.status,
            "headers": response.headers,
            "body": response.body.as_deref().map(body),
        })
        .to_string())
    }

    pub fn finish(&self) -> Result<(), Failure> {
        Ok(self.0.finish()?)
    }
}
