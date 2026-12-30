//! `webhook`, over the component.

use serde_json::{Value, json};

use super::secret::Secret;
use super::{Failure, Step, Task, failed, ported, typed, written};
use crate::caller::nightworksio::lunarlight::webhook as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        let timed = matches!(failure.kind, wit::Refusal::OutsideTolerance(_));
        let name = if timed { "timing" } else { "what" };
        failed(
            &failure.kind,
            failure.message,
            |about| json!({ name: about }),
        )
    }
}

refused!(wit::SigningFailure);

pub struct Verified(wit::Verified);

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

    pub fn once(&self, until: &str) -> Step<Self> {
        once(self.0.once(until))
    }
}

pub struct IdToken(wit::IdToken);

impl IdToken {
    pub fn verified(&self) -> Verified {
        Verified(self.0.verified())
    }
}

pub fn vendors() -> String {
    written(&wit::vendors().unwrap())
}

pub fn verify(request: &str, body: &[u8], secrets: &[&Secret]) -> Result<Verified, Failure> {
    let delivery: wit::Delivery<'_> = typed(request, secrets).unwrap();
    Ok(Verified(wit::verify(&delivery, body)?))
}

pub fn verify_token(request: &str, secrets: &[&Secret]) -> Result<Verified, Failure> {
    let pushed: wit::Pushed<'_> = typed(request, secrets).unwrap();
    wit::check_jwks(pushed.jwks.as_bytes())?;
    Ok(Verified(wit::verify_token(&pushed)?))
}

/// The rules `request` states, with the profile it may leave out, its token
/// and the issuer's keys, `null` where it has none.
fn stated<'a>(
    request: &str,
    secrets: &[&'a Secret],
) -> (
    &'a crate::caller::nightworksio::lunarlight::secret::Secret,
    String,
    wit::Rules<'a>,
) {
    let mut given: Value = serde_json::from_str(request).unwrap();
    if given["profile"].is_null() {
        given["profile"] = json!("id_token");
    }
    for name in given["algorithms"].as_array().into_iter().flatten() {
        assert!(wit::is_token_algorithm(name.as_str().unwrap()));
    }
    let place = usize::try_from(given["token"].as_u64().unwrap()).unwrap();
    let rules = typed(&given.to_string(), secrets).unwrap();
    (secrets[place].handle, given["jwks"].to_string(), rules)
}

pub fn check_id_token(request: &str, secrets: &[&Secret]) -> Result<IdToken, Failure> {
    let (token, jwks, rules) = stated(request, secrets);
    Ok(IdToken(wit::check_id_token(token, &jwks, &rules)?))
}

pub fn screen_id_token(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let (token, _, rules) = stated(request, secrets);
    Ok(written(&wit::screen_id_token(token, &rules)?))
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
