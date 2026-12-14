//! The secrets a package hands beside a request: Python's `Secret` is a
//! value of its own package, which no handle of this module's stands for,
//! so its value crosses as text in a list beside the request, whose JSON
//! names it by its place, and is held as the bridge's secret handle from
//! there. No credential is written into JSON.
//!
//! The list is the copy of each value this module made reading it from
//! Python, and each handle takes its text's own bytes and wipes them when
//! it is dropped: a credential is left in no memory the allocator hands
//! out again.

use lunarlight_bridge::secret::Secret;
pub(crate) use lunarlight_bridge::secret::{held, lent};
use pyo3::prelude::*;
use pyo3::types::PyList;

/// The secrets `values`, each named as the list `names` names it at its
/// place, a text or `None`, where a package hands names. A name is no
/// secret, so the list is read where it lies in Python, and only the
/// bridge's handles keep a copy of each.
pub(crate) fn named(
    values: Vec<String>,
    names: Option<&Bound<'_, PyList>>,
) -> PyResult<Vec<Secret>> {
    let names = match names {
        Some(names) => names
            .iter()
            .map(|name| name.extract::<Option<String>>())
            .collect::<PyResult<Vec<_>>>()?,
        None => Vec::new(),
    };
    Ok(held(values, &names))
}
