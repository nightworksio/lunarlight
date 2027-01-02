//! `egress`, over the component.

use serde_json::{Value, json};

use super::secret::Secret;
use super::{Failure, Handle, Step, Task, failed, ported, typed, written, written_with};
use crate::caller::nightworksio::lunarlight::egress as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        failed(&failure.kind, failure.message, |about| about)
    }
}

pub fn internal_ranges() -> String {
    written(&wit::internal_ranges().unwrap())
}

/// The question the bridge asks for the addresses of `host`.
fn question(host: &str) -> Value {
    json!({ "port": "resolver", "call": "addresses", "host": host })
}

fn dialing(step: wit::Dialing) -> Step<String> {
    match step {
        wit::Dialing::Done(done) => {
            Step::Done(done.map(|dialled| written(&dialled)).map_err(Failure::from))
        }
        wit::Dialing::Asks(lookup) => Step::Asks(Task::new(&question(&lookup.host()), |answer| {
            let addresses = ported::<Vec<String>>(answer);
            let addresses = addresses.as_deref().map_err(String::as_str);
            dialing(wit::DialingLookup::answer(lookup, addresses))
        })),
    }
}

/// What a handshake comes to, its URL plain or in pieces that name `token`,
/// the one secret a vector's handshake holds, by its place.
fn opening(step: wit::Opening, token: &'static Secret) -> Step<String> {
    match step {
        wit::Opening::Done(done) => {
            let done = done.map(|opened| written_with(&opened, &[token]));
            Step::Done(done.map_err(Failure::from))
        }
        wit::Opening::Asks(lookup) => {
            Step::Asks(Task::new(&question(&lookup.host()), move |answer| {
                let addresses = ported::<Vec<String>>(answer);
                let addresses = addresses.as_deref().map_err(String::as_str);
                opening(wit::OpeningLookup::answer(lookup, addresses), token)
            }))
        }
    }
}

pub struct Egress(wit::Policy);

impl Egress {
    pub fn new(policy: &str) -> Result<Self, Failure> {
        let mut rules: Value = serde_json::from_str(policy).unwrap();
        for (name, default) in [
            ("outward", json!("only")),
            ("special_use", json!("refused")),
            ("one_label", json!([])),
            ("own", json!([])),
        ] {
            if rules[name].is_null() {
                rules[name] = default;
            }
        }
        let rules: wit::Rules = typed(&rules.to_string(), &[]).unwrap();
        Ok(Self(wit::Policy::new(&rules)?))
    }

    pub fn dialing(&self, dial: &str, secrets: &[&Secret]) -> Step<String> {
        let dial: wit::Dial = typed(dial, &[]).unwrap();
        let writes: Vec<&Handle> = secrets.iter().map(|secret| secret.handle).collect();
        dialing(self.0.dialing(&dial, &writes))
    }

    pub fn opening(&self, handshake: &str, secrets: &[&Secret]) -> Step<String> {
        let mut given: Value = serde_json::from_str(handshake).unwrap();
        given["cleartext"] = json!(given["cleartext"] == true);
        let handshake: wit::Handshake<'_> = typed(&given.to_string(), secrets).unwrap();
        let token: &'static Secret = Box::leak(Box::new(Secret {
            handle: secrets[0].handle,
            here: secrets[0].here.clone(),
        }));
        opening(self.0.opening(&handshake), token)
    }
}
