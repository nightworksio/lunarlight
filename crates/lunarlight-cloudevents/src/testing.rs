//! What the tests of more than one module share: why an event was refused.

use std::fmt::Debug;

use crate::error::{Error, Kind};

/// Why `answer` is a refusal, and the attribute it is refused for.
pub(crate) fn refused<T: Debug>(answer: Result<T, Error>) -> (Kind, Option<String>) {
    let error = answer.expect_err("a refusal");
    (error.reason(), error.attribute().map(str::to_owned))
}

/// A refusal of `kind` for the attribute `name`.
pub(crate) fn about(kind: Kind, name: &str) -> (Kind, Option<String>) {
    (kind, Some(name.to_owned()))
}
