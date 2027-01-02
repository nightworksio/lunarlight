//! `webhook`, over the component.

use serde_json::{Value, json};

use super::openid::IdToken;
use super::secret::Secret;
use super::{Failure, Instant, Step, Task, handed, ported, refused, typed, unsaid, written};
use crate::caller::nightworksio::lunarlight::webhook as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        refused(&failure.kind, failure.message)
    }
}

refused!(wit::SigningFailure);

pub struct Verified(pub wit::Verified);

impl std::fmt::Debug for Verified {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.proven())
    }
}

fn once(step: wit::Once) -> Step<Verified> {
    match step {
        wit::Once::Done(done) => Step::Done(done.map(Verified).map_err(Failure::from)),
        wit::Once::Asks(insertion) => {
            let question = json!({
                "port": "seen",
                "call": "insert",
                "id": insertion.id(),
                "until": insertion.until(),
            });
            Step::Asks(Task::new(&question, |answer| {
                let new = ported::<bool>(answer);
                once(wit::Insertion::answer(
                    insertion,
                    new.as_ref().copied().map_err(String::as_str),
                ))
            }))
        }
    }
}

impl Verified {
    pub fn proven(&self) -> String {
        written(&self.0.proven().unwrap())
    }

    pub fn once(&self, until: Instant) -> Step<Self> {
        once(self.0.once(handed(until)))
    }
}

pub fn vendors() -> String {
    written(&wit::vendors().unwrap())
}

pub fn verify(request: &str, body: &[u8], secrets: &[&Secret]) -> Result<Verified, Failure> {
    let mut given: Value = serde_json::from_str(request).unwrap();
    // A tolerance is a whole number of seconds here, where JSON may say any:
    // what the engine makes of another is what is handed over.
    if let Some(tolerance) = given.get("tolerance").filter(|given| !given.is_u64()) {
        unsaid("webhook.tolerance");
        let tolerance = tolerance.as_f64().unwrap();
        let most = u32::try_from(lunarlight_bridge::webhook::MOST_TOLERANCE).unwrap();
        let bound = (0..=most)
            .rev()
            .find(|bound| f64::from(*bound) <= tolerance);
        given["tolerance"] = json!(bound.unwrap_or(0));
    }
    let delivery: wit::Delivery<'_> = typed(&given.to_string(), secrets).unwrap();
    Ok(Verified(wit::verify(&delivery, body)?))
}

pub fn verify_token(request: &str, secrets: &[&Secret]) -> Result<Verified, Failure> {
    let pushed: wit::Pushed<'_> = typed(request, secrets).unwrap();
    wit::check_jwks(pushed.jwks.as_bytes())?;
    Ok(Verified(wit::verify_token(&pushed)?))
}

pub fn check_bot_framework(request: &str, secrets: &[&Secret]) -> Result<IdToken, Failure> {
    let mut given: Value = serde_json::from_str(request).unwrap();
    if given["cloud"].is_null() {
        given["cloud"] = json!("public");
    }
    let activity: wit::Activity<'_> = typed(&given.to_string(), secrets).unwrap();
    Ok(IdToken(wit::check_bot_framework(&activity)?))
}

pub fn bot_framework_endorsement(jwks: &[u8], channel: &str) -> Result<String, Failure> {
    Ok(written(&wit::bot_framework_endorsement(jwks, channel)?))
}

pub fn sign(request: &str, body: &[u8], secrets: &[&Secret]) -> Result<String, Failure> {
    let mut given: Value = serde_json::from_str(request).unwrap();
    let id = given["key"].as_object_mut().unwrap().remove("id");
    given["key_id"] = id.unwrap_or_default();
    let signing: wit::Signing<'_> = typed(&given.to_string(), secrets).unwrap();
    Ok(written(&wit::sign(&signing, body)?))
}
