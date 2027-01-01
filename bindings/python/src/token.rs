//! `token`: short signed tokens for a purpose, minted and read under a ring
//! of keys, a token of random bytes alone and its hash, one-time codes
//! minted and held to their kept form, and TOTP codes, as the bridge's
//! module writes them. Every key, token and code is handed as a secret
//! beside the request, and one a call makes is answered as a text beside
//! its JSON, or alone where it is the whole answer.

use lunarlight_bridge::secret::Answer;
use lunarlight_bridge::token as bridge;
use pyo3::prelude::*;

use crate::failure::guarded;
use crate::secrets::{Lent, held, lent, text, texts};

/// Adds the functions of `token` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(token_mint, module)?)?;
    module.add_function(wrap_pyfunction!(token_read, module)?)?;
    module.add_function(wrap_pyfunction!(token_random, module)?)?;
    module.add_function(wrap_pyfunction!(token_hash, module)?)?;
    module.add_function(wrap_pyfunction!(token_code_mint, module)?)?;
    module.add_function(wrap_pyfunction!(token_code_kept, module)?)?;
    module.add_function(wrap_pyfunction!(token_code_holds, module)?)?;
    module.add_function(wrap_pyfunction!(token_totp_code, module)?)?;
    module.add_function(wrap_pyfunction!(token_totp_check, module)?)?;
    Ok(())
}

/// `answer` as Python takes it: its JSON, which names each secret by its
/// place, and the text of each, in a list beside it.
fn made(answer: &Answer) -> (String, Vec<String>) {
    (answer.json().to_owned(), texts(answer.secrets()))
}

/// The token the JSON `request` asks for, its `jti` drawn from `random`,
/// each key the secret at its place in `secrets`: the JSON, which names the
/// token by its place, and the token beside it.
#[pyfunction]
fn token_mint(request: &str, random: &[u8], secrets: Vec<Lent>) -> PyResult<(String, Vec<String>)> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::mint(request, random, &lent(&secrets))).map(|minted| made(&minted))
}

/// The claims of the token the JSON `request` presents, read under the keys
/// it names, as JSON.
#[pyfunction]
fn token_read(request: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::read_token(request, &lent(&secrets)))
}

/// A token of `random` alone, and its hash: the JSON, which names the token
/// by its place, and the token beside it.
#[pyfunction]
fn token_random(random: &[u8]) -> PyResult<(String, Vec<String>)> {
    guarded(|| bridge::random(random)).map(|drawn| made(&drawn))
}

/// The hash of the token the JSON `request` names, or whether it is the one
/// a kept hash is of, `written` with its prefix or `hex` without it, as
/// JSON.
#[pyfunction]
fn token_hash(request: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::hash(request, &lent(&secrets)))
}

/// A one-time code minted as the JSON `request` asks, drawn from `random`:
/// the JSON, which names the code by its place, and the code beside it.
#[pyfunction]
fn token_code_mint(
    request: &str,
    random: &[u8],
    secrets: Vec<Lent>,
) -> PyResult<(String, Vec<String>)> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::code_mint(request, random, &lent(&secrets))).map(|minted| made(&minted))
}

/// The kept form of the code the JSON `request` names, as JSON.
#[pyfunction]
fn token_code_kept(request: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::code_kept(request, &lent(&secrets)))
}

/// Whether the code the JSON `request` presents is the one kept, as JSON.
#[pyfunction]
fn token_code_holds(request: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::code_holds(request, &lent(&secrets)))
}

/// The TOTP code of the step the JSON `request` names, as its text alone.
#[pyfunction]
fn token_totp_code(request: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::totp_code(request, &lent(&secrets))).map(|code| text(&code))
}

/// The step the TOTP code the JSON `request` presents holds at, or JSON's
/// `null`.
#[pyfunction]
fn token_totp_check(request: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded(|| bridge::totp_check(request, &lent(&secrets)))
}
