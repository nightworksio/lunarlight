//! `session`: a cookie session's core, as the bridge's module writes it: an
//! id drawn from random bytes the package hands, the key the store keeps
//! it under, where a session stands against its limits, and the check that
//! a request which changes something came from the application's own
//! pages. A cookie's id and a form's tokens are handed as secrets beside
//! the request, and an id drawn is answered as a text beside its JSON.

use lunarlight_bridge::session as bridge;
use pyo3::prelude::*;

use crate::failure::{Result, guarded};
use crate::secrets::{Lent, held, lent, texts};

/// Adds the functions of `session` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> Result<()> {
    module.add_function(wrap_pyfunction!(session_draw, module)?)?;
    module.add_function(wrap_pyfunction!(session_key, module)?)?;
    module.add_function(wrap_pyfunction!(session_standing, module)?)?;
    module.add_function(wrap_pyfunction!(session_check, module)?)?;
    Ok(())
}

/// A new session's id drawn from `random`, and its key: the JSON, which
/// names the id by its place, and the id, in a list beside it.
#[pyfunction]
fn session_draw(random: &[u8]) -> Result<(String, Vec<String>)> {
    guarded(|| bridge::draw(random)).map(|drawn| (drawn.json().to_owned(), texts(drawn.secrets())))
}

/// The key of the id the JSON `request` names, or of the key it writes,
/// each secret the one at its place in `secrets`, as JSON.
#[pyfunction]
fn session_key(request: &str, secrets: Vec<Lent>) -> Result<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::key(request, &lent(&secrets)))
}

/// Where the session the JSON `request` describes stands, as JSON.
#[pyfunction]
fn session_standing(request: &str) -> Result<String> {
    guarded(|| bridge::standing(request))
}

/// Whether the request the JSON `request` describes may change something,
/// its form tokens the secrets at their places in `secrets`, as JSON.
#[pyfunction]
fn session_check(request: &str, secrets: Vec<Lent>) -> Result<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::check(request, &lent(&secrets)))
}
