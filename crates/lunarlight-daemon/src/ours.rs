//! Whose a definition is: the first line of a file this crate writes.

use lunarlight_config::Marker;

use crate::daemon::Name;
use crate::error::Error;

/// The mark of a unit of `owner`'s, in a comment of a unit.
pub(crate) fn unit(owner: &Name) -> Result<Marker, Error> {
    marker(&format!("# Written by {owner}; sha256 "))
}

/// The mark of a property list of `owner`'s, in a comment of XML that ends
/// on the line after it.
pub(crate) fn list(owner: &Name) -> Result<Marker, Error> {
    marker(&format!("<!-- Written by {owner}; sha256 "))
}

fn marker(prefix: &str) -> Result<Marker, Error> {
    Marker::new(prefix).map_err(|_| Error::Name)
}
