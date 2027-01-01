//! `hls`: an HLS playlist read within limits, every address in it found and
//! resolved, and the playlist written again with addresses replaced, as the
//! bridge's module writes them. The address a playlist was fetched from,
//! and those it is rewritten with, name each secret they carry by its place
//! in the list handed beside.

use lunarlight_bridge::hls as bridge;
use pyo3::prelude::*;

use crate::failure::{answered, guarded_over};
use crate::secrets::{Lent, held, lent};

/// Adds the functions of `hls` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(hls_read, module)?)?;
    module.add_function(wrap_pyfunction!(hls_rewrite, module)?)?;
    module.add_function(wrap_pyfunction!(hls_every, module)?)?;
    module.add_function(wrap_pyfunction!(hls_rewrite_every, module)?)?;
    module.add_function(wrap_pyfunction!(hls_value, module)?)?;
    Ok(())
}

/// The playlist `data` is, read with what the JSON `options` writes, each
/// secret of its address the one at its place in `secrets`, as JSON.
#[pyfunction]
fn hls_read(data: &[u8], options: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded_over(data.len(), || bridge::read(data, options, &lent(&secrets)))
}

/// The same playlist written again, with every byte but its addresses as it
/// was: the JSON list `replace` has an entry for each address reading
/// answers, in their order, `null` for one that is kept.
#[pyfunction]
fn hls_rewrite(data: &[u8], options: &str, replace: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded_over(data.len(), || {
        bridge::rewrite(data, options, replace, &lent(&secrets))
    })
}

/// Every address a player might find in `data`, whether or not it is a
/// playlist, read with what the JSON `options` writes, as a JSON list.
#[pyfunction]
fn hls_every(data: &[u8], options: &str, secrets: Vec<Lent>) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded_over(data.len(), || bridge::every(data, options, &lent(&secrets)))
}

/// The same text written again, the JSON list `replace` an entry for each of
/// those addresses, in their order, `null` for one that is kept.
#[pyfunction]
fn hls_rewrite_every(
    data: &[u8],
    options: &str,
    replace: &str,
    secrets: Vec<Lent>,
) -> PyResult<String> {
    let secrets = held(secrets, &[]);
    guarded_over(data.len(), || {
        bridge::rewrite_every(data, options, replace, &lent(&secrets))
    })
}

/// The attribute's value the text `value` writes, by each type it reads as,
/// as JSON, or JSON's `null` where it is none.
#[pyfunction]
fn hls_value(value: &str) -> PyResult<String> {
    answered(|| bridge::value(value))
}
