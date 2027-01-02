//! `openid`: what the module exports of the engine that holds an ID token,
//! or a bearer token, to the rules a caller states, each a thin turn of what
//! the bridge answers.

use lunarlight_bridge::openid;
use wasm_bindgen::prelude::*;

use super::{held, lent, thrown};

/// The ID token `request` presents, as JSON, checked against the rules it
/// states, the token and each value it is held to the value at its place
/// in `secrets`.
///
/// # Errors
///
/// An `Error` of the kind of the refusal, or of kind `request`.
#[wasm_bindgen(js_name = openidCheck)]
pub fn check(request: &str, secrets: Vec<String>) -> Result<IdToken, JsValue> {
    let secrets = held(secrets, Vec::new());
    let token = openid::check(request, &lent(&secrets));
    Ok(IdToken(token.map_err(thrown)?))
}

/// The ID token `request` presents, as JSON with no keys, held to the rules
/// it states with no key, the token and each value it is held to the value
/// at its place in `secrets`: `{ "issuer", "key_id" }`, as JSON, which says
/// which keys check it. Nothing is proven by it.
///
/// # Errors
///
/// An `Error` of the kind of the refusal, or of kind `request`.
#[wasm_bindgen(js_name = openidScreen)]
pub fn screen(request: &str, secrets: Vec<String>) -> Result<String, JsValue> {
    let secrets = held(secrets, Vec::new());
    openid::screen(request, &lent(&secrets)).map_err(thrown)
}

/// Whether `name` is an algorithm a token may be signed with, as JWS names
/// it.
#[wasm_bindgen(js_name = openidIsAlgorithm)]
#[must_use]
pub fn is_algorithm(name: &str) -> bool {
    openid::is_algorithm(name)
}

/// An ID token that was checked. What it says is asked for, and never
/// shown.
#[wasm_bindgen]
pub struct IdToken(pub(super) openid::IdToken);

#[wasm_bindgen]
impl IdToken {
    /// `{ "issuer", "subject" }`, as JSON.
    #[must_use]
    pub fn said(&self) -> String {
        self.0.said()
    }

    /// Its claim `name` as text, where it carries one a pattern reads.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<String> {
        self.0.claim(name)
    }

    /// Which token it is: `openid:` and the SHA-256 of what it signs, in
    /// hex, which a host that takes a token once keeps until `until`.
    #[must_use]
    pub fn id(&self) -> String {
        self.0.id()
    }

    /// The instant it stops being accepted, its expiry with the leeway, in
    /// milliseconds since the Unix epoch.
    #[must_use]
    pub fn until(&self) -> f64 {
        crate::time::milliseconds(self.0.until())
    }

    /// The token as a delivery presented under `openid`, which `once`
    /// accepts once. A build without `webhook-id-token` has no `once` to
    /// take it.
    #[cfg(feature = "webhook-id-token")]
    #[must_use]
    pub fn verified(&self) -> super::webhook::Verified {
        super::webhook::Verified(self.0.verified())
    }
}
