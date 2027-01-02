//! `secret`: the hosts a secret is bound to, read as the bridge reads
//! them. A secret is a value of Python's own, and so is what it is bound
//! to; a host is no secret, and crosses as text, so the package asks here
//! what a list of hosts says and which host a request goes to, and takes
//! and refuses the entries every language does.

use lunarlight_bridge::secret as bridge;
use pyo3::prelude::*;

use crate::failure::{Result, answered, guarded};

/// Adds the functions of `secret` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> Result<()> {
    module.add_function(wrap_pyfunction!(secret_hosts, module)?)?;
    module.add_function(wrap_pyfunction!(secret_host, module)?)?;
    Ok(())
}

/// The hosts `hosts` write, each once in the form it is matched in, the
/// names and then the addresses. An entry that is no host on its own
/// raises a failure of kind `not_a_host`, which says where it stands and
/// what is wrong with it, and nothing of the entry.
#[pyfunction]
fn secret_hosts(hosts: Vec<String>) -> Result<Vec<String>> {
    guarded(move || bridge::hosts(&hosts))
}

/// The host `text` names, in the form it is matched in, or `None` where
/// it is written neither as a host name nor as an address is.
#[pyfunction]
fn secret_host(text: &str) -> Result<Option<String>> {
    answered(|| bridge::host(text))
}
