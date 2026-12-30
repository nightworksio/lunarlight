//! `webhook`: verifying a delivery or a pushed token, accepting either once
//! through the question loop, and, as the bridge's features carry them,
//! checking an ID token and signing a delivery. A request is JSON and a body
//! bytes, as the bridge's module writes them, and each credential a request
//! names, a key, a token or a header that carries one, is handed beside it
//! in `secrets`.

use lunarlight_bridge::webhook as bridge;
use pyo3::prelude::*;

use crate::failure::{answered, guarded};
use crate::secrets::{Lent, held, lent};
use crate::task::{Asked, stepped};

/// Adds the classes and functions of `webhook` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Verified>()?;
    module.add_function(wrap_pyfunction!(webhook_vendors, module)?)?;
    module.add_function(wrap_pyfunction!(webhook_verify, module)?)?;
    module.add_function(wrap_pyfunction!(webhook_verify_token, module)?)?;
    module.add_function(wrap_pyfunction!(webhook_check_jwks, module)?)?;
    #[cfg(feature = "webhook-id-token")]
    {
        module.add_class::<IdToken>()?;
        module.add_function(wrap_pyfunction!(webhook_check_id_token, module)?)?;
        module.add_function(wrap_pyfunction!(webhook_screen_id_token, module)?)?;
        module.add_function(wrap_pyfunction!(webhook_check_bot_framework, module)?)?;
        module.add_function(wrap_pyfunction!(webhook_bot_framework_endorsement, module)?)?;
        module.add_function(wrap_pyfunction!(webhook_is_token_algorithm, module)?)?;
    }
    #[cfg(feature = "webhook-sign")]
    module.add_function(wrap_pyfunction!(webhook_sign, module)?)?;
    Ok(())
}

/// A delivery that is its vendor's.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Verified(pub(crate) bridge::Verified);

#[pymethods]
impl Verified {
    /// What was proven, as JSON: `{ "scheme", "proof", "id", "until", "key",
    /// "digest" }`, as the bridge writes it.
    fn proven(&self) -> PyResult<String> {
        answered(|| self.0.proven())
    }

    /// The delivery, unless the host's store was told of it before, which
    /// is asked through the question loop: the delivery, or a `Task`. It is
    /// remembered until `until`, an instant in RFC 3339.
    fn once(&self, py: Python<'_>, until: &str) -> PyResult<Py<PyAny>> {
        let step = answered(|| self.0.once(until))?;
        stepped(py, step, Asked::Accepted, |py, verified| {
            Ok(Bound::new(py, Self(verified))?.into_any().unbind())
        })
    }

    /// Forgets the delivery in the host's store, which `once` remembered,
    /// so that its sender's next attempt is accepted, asking it through the
    /// question loop: `None` once it is forgotten, or a `Task`.
    fn release(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let step = answered(|| self.0.release())?;
        stepped(py, step, Asked::Released, |py, ()| Ok(py.None()))
    }
}

/// The names of the vendors in the catalogue, as JSON.
#[pyfunction]
fn webhook_vendors() -> PyResult<String> {
    answered(bridge::vendors)
}

/// Verifies the delivery the JSON `request` describes, whose body is
/// `body`, each key and each secret of a header it names the one at its
/// place in `secrets`.
#[pyfunction]
fn webhook_verify(request: &str, body: &[u8], secrets: Vec<Lent>) -> PyResult<Verified> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::verify(request, body, &lent(&secrets)).map(Verified))
}

/// Verifies the token pushed with the delivery the JSON `request`
/// describes, each secret of a header it names the one at its place in
/// `secrets`.
#[pyfunction]
fn webhook_verify_token(request: &str, secrets: Vec<Lent>) -> PyResult<Verified> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::verify_token(request, &lent(&secrets)).map(Verified))
}

/// Checks the issuer's keys `jwks`, as they are published.
#[pyfunction]
fn webhook_check_jwks(jwks: &[u8]) -> PyResult<()> {
    guarded(|| bridge::check_jwks(jwks))
}

/// An ID token that was checked. What it says is asked for, and never
/// shown.
#[cfg(feature = "webhook-id-token")]
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct IdToken(bridge::IdToken);

#[cfg(feature = "webhook-id-token")]
#[pymethods]
impl IdToken {
    /// What it says, as JSON: `{ "issuer", "subject", "proven" }`.
    fn said(&self) -> PyResult<String> {
        answered(|| self.0.said())
    }

    /// Its claim `name` as text, where it carries one a pattern reads.
    fn claim(&self, name: &str) -> PyResult<Option<String>> {
        answered(|| self.0.claim(name))
    }

    /// What was proven, which `Verified.once` accepts once.
    fn verified(&self) -> PyResult<Verified> {
        answered(|| Verified(self.0.verified()))
    }
}

/// Checks the ID token the JSON `request` presents against the rules it
/// states, the token and each value it is held to the one at its place in
/// `secrets`.
#[cfg(feature = "webhook-id-token")]
#[pyfunction]
fn webhook_check_id_token(request: &str, secrets: Vec<Lent>) -> PyResult<IdToken> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::check_id_token(request, &lent(&secrets)).map(IdToken))
}

/// The ID token the JSON `request` presents held to the rules it states
/// with no key, the token and each value it is held to the one at its
/// place in `secrets`: `{ "issuer", "key_id" }`, as JSON.
#[cfg(feature = "webhook-id-token")]
#[pyfunction]
fn webhook_screen_id_token(request: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::screen_id_token(request, &lent(&secrets)))
}

/// Checks the token Microsoft's Bot Framework sent with the delivery the
/// JSON `request` describes, each secret of a header it names the one at
/// its place in `secrets`, under the rules of its cloud for its bot, with
/// the keys of its set endorsed for its channel.
#[cfg(feature = "webhook-id-token")]
#[pyfunction]
fn webhook_check_bot_framework(request: &str, secrets: Vec<Lent>) -> PyResult<IdToken> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::check_bot_framework(request, &lent(&secrets)).map(IdToken))
}

/// The ids of the keys of the Bot Framework's key set `jwks`, as it
/// publishes them, endorsed for `channel`, and of those passed over, as
/// JSON: `{ "endorsed", "passed_over" }`.
#[cfg(feature = "webhook-id-token")]
#[pyfunction]
fn webhook_bot_framework_endorsement(jwks: &[u8], channel: &str) -> PyResult<String> {
    guarded(|| bridge::bot_framework_endorsement(jwks, channel))
}

/// Whether `name` names an algorithm an ID token is checked with, as JWS
/// names it.
#[cfg(feature = "webhook-id-token")]
#[pyfunction]
fn webhook_is_token_algorithm(name: &str) -> PyResult<bool> {
    answered(|| bridge::is_token_algorithm(name))
}

/// The headers that sign the delivery the JSON `request` describes, whose
/// body is `body`, with the key it names the one at its place in
/// `secrets`, as a JSON list of `[name, value]`.
#[cfg(feature = "webhook-sign")]
#[pyfunction]
fn webhook_sign(request: &str, body: &[u8], secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::sign(request, body, &lent(&secrets)))
}
