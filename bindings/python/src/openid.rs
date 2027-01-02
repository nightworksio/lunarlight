//! `openid`: an ID token, or a bearer token, checked against the rules a
//! caller states, or held to them with no key. A request is JSON, as the
//! bridge's module writes it, and the token and each value it is held to
//! are handed beside it in `secrets`.

use lunarlight_bridge::openid as bridge;
use pyo3::prelude::*;

use crate::failure::{Result, answered, guarded_over};
use crate::secrets::{Lent, held, lent};

/// Adds the classes and functions of `openid` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> Result<()> {
    module.add_class::<IdToken>()?;
    module.add_function(wrap_pyfunction!(openid_check, module)?)?;
    module.add_function(wrap_pyfunction!(openid_screen, module)?)?;
    module.add_function(wrap_pyfunction!(openid_is_algorithm, module)?)?;
    Ok(())
}

/// An ID token that was checked. What it says is asked for, and never
/// shown.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct IdToken(pub(crate) bridge::IdToken);

#[pymethods]
impl IdToken {
    /// What it says, as JSON: `{ "issuer", "subject" }`.
    fn said(&self) -> Result<String> {
        answered(|| self.0.said())
    }

    /// Its claim `name` as text, where it carries one a pattern reads.
    fn claim(&self, name: &str) -> Result<Option<String>> {
        answered(|| self.0.claim(name))
    }

    /// Which token it is: `openid:` and the SHA-256 of what it signs, in
    /// hex, which a host that takes a token once keeps until `until`.
    fn id(&self) -> Result<String> {
        answered(|| self.0.id())
    }

    /// The instant it stops being accepted, its expiry with the leeway, in
    /// milliseconds since the Unix epoch.
    fn until(&self) -> Result<i64> {
        answered(|| self.0.until().milliseconds())
    }

    /// The token as a delivery presented under `openid`, which
    /// `Verified.once` accepts once.
    #[cfg(feature = "webhook-id-token")]
    fn verified(&self) -> Result<crate::webhook::Verified> {
        answered(|| crate::webhook::Verified(self.0.verified()))
    }
}

/// Checks the ID token the JSON `request` presents against the rules it
/// states, the token and each value it is held to the one at its place in
/// `secrets`.
#[pyfunction]
fn openid_check(request: &str, secrets: Vec<Lent>) -> Result<IdToken> {
    let secrets = held(secrets, &[]);
    guarded_over(request.len(), || {
        bridge::check(request, &lent(&secrets)).map(IdToken)
    })
}

/// The ID token the JSON `request` presents held to the rules it states
/// with no key, the token and each value it is held to the one at its
/// place in `secrets`: `{ "issuer", "key_id" }`, as JSON.
#[pyfunction]
fn openid_screen(request: &str, secrets: Vec<Lent>) -> Result<String> {
    let secrets = held(secrets, &[]);
    guarded_over(request.len(), || bridge::screen(request, &lent(&secrets)))
}

/// Whether `name` names an algorithm an ID token is checked with, as JWS
/// names it.
#[pyfunction]
fn openid_is_algorithm(name: &str) -> Result<bool> {
    answered(|| bridge::is_algorithm(name))
}
