//! The secrets a package hands beside a request: Python's `Secret` is a
//! value of its own package, which no handle of this module's stands for,
//! so its value crosses as text in a list beside the request, whose JSON
//! names it by its place, and is held as the bridge's secret handle from
//! there. No credential is written into JSON.

use lunarlight_bridge::secret::Secret;

/// The secrets of `values`, each with the name at its place in `names`,
/// where it is given one, held as the bridge's handles.
pub(crate) fn held(values: &[String], names: &[Option<String>]) -> Vec<Secret> {
    let mut held = Vec::with_capacity(values.len());
    for (place, value) in values.iter().enumerate() {
        let name = names.get(place).and_then(Option::as_deref);
        held.push(Secret::new(value.as_bytes(), name));
    }
    held
}

/// `held`, lent to a call.
pub(crate) fn lent(held: &[Secret]) -> Vec<&Secret> {
    held.iter().collect()
}
