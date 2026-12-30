//! `webauthn`: passkeys on the server, as the bridge's module writes them:
//! a registration and an authentication, each begun with a challenge drawn
//! from random bytes the package hands and finished against the ceremony it
//! began. A configuration, a ceremony, a credential record and a browser's
//! response each cross as the JSON text the crate reads and writes, and no
//! secret crosses: a passkey's private half never leaves its authenticator.

use lunarlight_bridge::webauthn as bridge;
use pyo3::prelude::*;

use crate::failure::guarded;

/// Adds the functions of `webauthn` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(webauthn_configuration, module)?)?;
    module.add_function(wrap_pyfunction!(webauthn_begin_registration, module)?)?;
    module.add_function(wrap_pyfunction!(webauthn_begin_authentication, module)?)?;
    module.add_function(wrap_pyfunction!(webauthn_finish_registration, module)?)?;
    module.add_function(wrap_pyfunction!(webauthn_finish_authentication, module)?)?;
    module.add_function(wrap_pyfunction!(webauthn_record, module)?)?;
    module.add_function(wrap_pyfunction!(webauthn_ceremony, module)?)?;
    Ok(())
}

/// Raises the kind of the first setting of the configuration's JSON text
/// that cannot hold, and answers nothing where every one holds.
#[pyfunction]
fn webauthn_configuration(configuration: &str) -> PyResult<()> {
    guarded(|| bridge::configuration(configuration))
}

/// The registration the JSON `request` describes begun, its challenge drawn
/// from `random`, as `{ "options", "ceremony" }`.
#[pyfunction]
fn webauthn_begin_registration(request: &str, random: &[u8]) -> PyResult<String> {
    guarded(|| bridge::begin_registration(request, random))
}

/// The authentication the JSON `request` describes begun, its challenge
/// drawn from `random`, as `{ "options", "ceremony" }`.
#[pyfunction]
fn webauthn_begin_authentication(request: &str, random: &[u8]) -> PyResult<String> {
    guarded(|| bridge::begin_authentication(request, random))
}

/// The browser's response to the registration the JSON `request` names,
/// checked against its ceremony, as JSON.
#[pyfunction]
fn webauthn_finish_registration(request: &str) -> PyResult<String> {
    guarded(|| bridge::finish_registration(request))
}

/// The browser's response to the authentication the JSON `request` names,
/// checked against its ceremony with the passkey of its record, as JSON.
#[pyfunction]
fn webauthn_finish_authentication(request: &str) -> PyResult<String> {
    guarded(|| bridge::finish_authentication(request))
}

/// The credential record `json` writes, written again as the crate writes
/// it.
#[pyfunction]
fn webauthn_record(json: &str) -> PyResult<String> {
    guarded(|| bridge::record(json))
}

/// The ceremony `json` writes, written again as the crate writes it.
#[pyfunction]
fn webauthn_ceremony(json: &str) -> PyResult<String> {
    guarded(|| bridge::ceremony(json))
}
