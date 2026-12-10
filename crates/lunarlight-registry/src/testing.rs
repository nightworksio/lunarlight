//! What the tests of several readers share.

use crate::error::{Error, Kind};
use crate::release::Release;

/// The versions a reader found, each with when it was published as RFC
/// 3339 writes it, or the kind it failed with.
pub(crate) type Read = Result<Vec<(String, Option<String>)>, Kind>;

/// `found`, as a test compares it.
pub(crate) fn read(found: Result<Vec<Release>, Error>) -> Read {
    found
        .map(|found| {
            found
                .iter()
                .map(|release| {
                    let at = release.published().map(|at| at.to_string());
                    (release.version().to_owned(), at)
                })
                .collect()
        })
        .map_err(|error| error.reason())
}

/// `pairs` of a version and its time, as [`read`] gives them.
pub(crate) fn owned(pairs: &[(&str, Option<&str>)]) -> Vec<(String, Option<String>)> {
    pairs
        .iter()
        .map(|(version, at)| ((*version).to_owned(), at.map(ToOwned::to_owned)))
        .collect()
}
