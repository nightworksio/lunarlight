//! What the script that runs a test tells it.

use std::ffi::OsString;

/// The variable `name` of the environment, where it says anything.
pub(crate) fn variable(name: &str) -> Option<OsString> {
    std::env::vars_os()
        .find_map(|(key, value)| (key == name).then_some(value))
        .filter(|value| !value.is_empty())
}
