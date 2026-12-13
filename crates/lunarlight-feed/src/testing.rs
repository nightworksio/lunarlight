//! What the tests of more than one module share.

use crate::{Markup, Text};

/// A text read, as its markup and what it says, for a test to compare.
pub(crate) fn shown(found: Option<&Text>) -> Option<(Markup, &str)> {
    found.map(|text| (text.markup(), text.as_str()))
}
