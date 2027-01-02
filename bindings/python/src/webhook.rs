//! `webhook`: verifying a delivery or a pushed token, accepting either once
//! through the question loop, and, as the bridge's features carry them,
//! checking the token of a bot's activity and signing a delivery. A request
//! is JSON and a body bytes, as the bridge's module writes them, and each
//! credential a request names, a key, a token or a header that carries one,
//! is handed beside it in `secrets`.

use lunarlight_bridge::Instant;
use lunarlight_bridge::webhook as bridge;
use pyo3::prelude::*;

use crate::failure::{Result, answered, guarded, guarded_over};
#[cfg(feature = "webhook-id-token")]
use crate::openid::IdToken;
use crate::secrets::{Lent, held, lent};
use crate::task::{Asked, stepped};

/// Adds the classes and functions of `webhook` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> Result<()> {
    module.add_class::<Verified>()?;
    module.add_function(wrap_pyfunction!(webhook_vendors, module)?)?;
    module.add_function(wrap_pyfunction!(webhook_verify, module)?)?;
    module.add_function(wrap_pyfunction!(webhook_verify_token, module)?)?;
    module.add_function(wrap_pyfunction!(webhook_check_jwks, module)?)?;
    #[cfg(feature = "webhook-id-token")]
    {
        module.add_function(wrap_pyfunction!(webhook_check_bot_framework, module)?)?;
        module.add_function(wrap_pyfunction!(webhook_bot_framework_endorsement, module)?)?;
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
    fn proven(&self) -> Result<String> {
        answered(|| self.0.proven())
    }

    /// The delivery, unless the host's store was told of it before, which
    /// is asked through the question loop: the delivery, or a `Task`. It is
    /// remembered until `until`, in milliseconds since the Unix epoch.
    fn once(&self, py: Python<'_>, until: i64) -> Result<Py<PyAny>> {
        let step = guarded(|| Instant::of(until).map(|until| self.0.once(until)))?;
        stepped(py, step, Asked::Accepted, accepted)
    }

    /// Forgets the delivery in the host's store, which `once` remembered,
    /// so that its sender's next attempt is accepted, asking it through the
    /// question loop: `None` once it is forgotten, or a `Task`.
    fn release(&self, py: Python<'_>) -> Result<Py<PyAny>> {
        let step = answered(|| self.0.release())?;
        stepped(py, step, Asked::Released, |py, ()| Ok(py.None()))
    }
}

/// The delivery `verified` as Python is handed it.
pub(crate) fn accepted(py: Python<'_>, verified: bridge::Verified) -> Result<Py<PyAny>> {
    Ok(Bound::new(py, Verified(verified))?.into_any().unbind())
}

/// The names of the vendors in the catalogue, as JSON.
#[pyfunction]
fn webhook_vendors() -> Result<String> {
    answered(bridge::vendors)
}

/// Verifies the delivery the JSON `request` describes, whose body is
/// `body`, each key and each secret of a header it names the one at its
/// place in `secrets`.
#[pyfunction]
fn webhook_verify(request: &str, body: &[u8], secrets: Vec<Lent>) -> Result<Verified> {
    let secrets = held(secrets, &[]);
    guarded_over(body.len(), || {
        bridge::verify(request, body, &lent(&secrets)).map(Verified)
    })
}

/// Verifies the token pushed with the delivery the JSON `request`
/// describes, each secret of a header it names the one at its place in
/// `secrets`.
#[pyfunction]
fn webhook_verify_token(request: &str, secrets: Vec<Lent>) -> Result<Verified> {
    let secrets = held(secrets, &[]);
    guarded_over(request.len(), || {
        bridge::verify_token(request, &lent(&secrets)).map(Verified)
    })
}

/// Checks the issuer's keys `jwks`, as they are published.
#[pyfunction]
fn webhook_check_jwks(jwks: &[u8]) -> Result<()> {
    guarded_over(jwks.len(), || bridge::check_jwks(jwks))
}

/// Checks the token Microsoft's Bot Framework sent with the delivery the
/// JSON `request` describes, each secret of a header it names the one at
/// its place in `secrets`, under the rules of its cloud for its bot, with
/// the keys of its set endorsed for its channel: openid's `IdToken`.
#[cfg(feature = "webhook-id-token")]
#[pyfunction]
fn webhook_check_bot_framework(request: &str, secrets: Vec<Lent>) -> Result<IdToken> {
    let secrets = held(secrets, &[]);
    guarded_over(request.len(), || {
        bridge::check_bot_framework(request, &lent(&secrets)).map(IdToken)
    })
}

/// The ids of the keys of the Bot Framework's key set `jwks`, as it
/// publishes them, endorsed for `channel`, and of those passed over, as
/// JSON: `{ "endorsed", "passed_over" }`.
#[cfg(feature = "webhook-id-token")]
#[pyfunction]
fn webhook_bot_framework_endorsement(jwks: &[u8], channel: &str) -> Result<String> {
    guarded_over(jwks.len(), || {
        bridge::bot_framework_endorsement(jwks, channel)
    })
}

/// The headers that sign the delivery the JSON `request` describes, whose
/// body is `body`, with the key it names the one at its place in
/// `secrets`, as a JSON list of `[name, value]`.
#[cfg(feature = "webhook-sign")]
#[pyfunction]
fn webhook_sign(request: &str, body: &[u8], secrets: Vec<Lent>) -> Result<String> {
    let secrets = held(secrets, &[]);
    guarded_over(body.len(), || bridge::sign(request, body, &lent(&secrets)))
}
