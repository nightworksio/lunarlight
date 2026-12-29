//! The time zones PHP names, as the time zone database the extension
//! carries knows them.

use ext_php_rs::exception::PhpException;
use jiff::tz::TimeZone;

use crate::failure;

/// The zone the time zone database names `name`.
///
/// # Errors
///
/// A `ValueError` where it names none. It quotes no name, as it quotes
/// nothing PHP handed over.
pub(crate) fn zoned(name: &str) -> Result<TimeZone, PhpException> {
    let none = failure::value_error("the time zone database names no such zone");
    TimeZone::get(name).or(Err(none))
}
