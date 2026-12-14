//! What the tests of several modules share.

use crate::Error;

/// Its kind, document, place and keyword, as a vector writes them.
pub(crate) fn said(error: &Error) -> (&'static str, Option<&str>, &str, Option<&str>) {
    (error.kind(), error.document(), error.at(), error.keyword())
}
