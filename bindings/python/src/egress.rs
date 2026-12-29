//! `egress`: the bridge's policy of where a connection may be made, a class
//! holding it, with the host's resolver asked through the question loop.
//! A policy, a dial and a handshake are JSON, as the bridge's module writes
//! them, and each secret one carries is handed beside it, with its name and
//! the hosts it is bound to.

use lunarlight_bridge::egress as bridge;
use pyo3::prelude::*;

use crate::failure::{answered, guarded};
use crate::secrets::{Bounds, bound, lent};
use crate::task::written;

/// Adds the class and the function of `egress` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Egress>()?;
    module.add_function(wrap_pyfunction!(egress_internal_ranges, module)?)?;
    Ok(())
}

/// A policy of where a connection may be made.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Egress(bridge::Egress);

#[pymethods]
impl Egress {
    /// The policy the JSON `policy` writes.
    #[new]
    fn new(policy: &str) -> PyResult<Self> {
        guarded(|| bridge::Egress::new(policy).map(Self))
    }

    /// The dial the JSON `dial` writes, as the policy lets it be made, as
    /// JSON, or a `Task` where a name is to be looked up. Its protocol writes
    /// each of `values` once it is open, each under the name at the same place
    /// in `names` and bound as `bounds` says there.
    fn dialing(
        &self,
        py: Python<'_>,
        dial: &str,
        values: Vec<Vec<u8>>,
        names: Vec<Option<String>>,
        bounds: Bounds,
    ) -> PyResult<Py<PyAny>> {
        let secrets = guarded(|| bound(values, names, bounds))?;
        written(py, answered(|| self.0.dialing(dial, &lent(&secrets)))?)
    }

    /// The WebSocket's handshake the JSON `handshake` writes, each secret it
    /// names the one at its place in `values`, named and bound as a dial's
    /// are, as the policy lets it be sent, as JSON, or a `Task` where a name
    /// is to be looked up.
    fn opening(
        &self,
        py: Python<'_>,
        handshake: &str,
        values: Vec<Vec<u8>>,
        names: Vec<Option<String>>,
        bounds: Bounds,
    ) -> PyResult<Py<PyAny>> {
        let secrets = guarded(|| bound(values, names, bounds))?;
        written(py, answered(|| self.0.opening(handshake, &lent(&secrets)))?)
    }
}

/// The ranges a policy refuses as internal, as a JSON list.
#[pyfunction]
fn egress_internal_ranges() -> PyResult<String> {
    answered(bridge::internal_ranges)
}
