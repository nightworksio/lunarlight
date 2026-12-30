//! `openid`, over the component.

use serde_json::{Value, json};

use super::secret::Secret;
use super::{Failure, failed, typed, written};
use crate::caller::nightworksio::lunarlight::openid as wit;
use crate::caller::nightworksio::lunarlight::webhook;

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

pub struct IdToken(pub wit::IdToken);

impl IdToken {
    pub fn id(&self) -> String {
        self.0.id()
    }

    pub fn verified(&self) -> super::webhook::Verified {
        super::webhook::Verified(webhook::id_token_verified(&self.0))
    }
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
        assert!(wit::is_algorithm(name.as_str().unwrap()));
    }
    let place = usize::try_from(given["token"].as_u64().unwrap()).unwrap();
    let rules = typed(&given.to_string(), secrets).unwrap();
    (secrets[place].handle, given["jwks"].to_string(), rules)
}

pub fn check(request: &str, secrets: &[&Secret]) -> Result<IdToken, Failure> {
    let (token, jwks, rules) = stated(request, secrets);
    Ok(IdToken(wit::check(token, &jwks, &rules)?))
}

pub fn screen(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let (token, _, rules) = stated(request, secrets);
    Ok(written(&wit::screen(token, &rules)?))
}
