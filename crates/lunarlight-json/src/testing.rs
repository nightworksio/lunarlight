//! What the tests of several modules share.

use crate::Step;

/// The path of the keys `path` names, one after another.
pub(crate) fn keys<'p>(path: &[&'p str]) -> Vec<Step<'p>> {
    path.iter().map(|key| Step::Key(key)).collect()
}
