//! What PHP's integers are to the engines, and back: a count PHP sets,
//! such as a limit on what is read, and a count or an instant an engine
//! answers.

#[cfg(number_count)]
use crate::failure;

#[cfg(number_whole)]
/// `count` as PHP's integer. A count of what PHP holds, a string's bytes or
/// a bound PHP set, and an instant an engine holds to its bound, are never
/// past what one holds; past it, it is the most one holds.
pub(crate) fn whole(count: impl TryInto<i64>) -> i64 {
    count.try_into().unwrap_or(i64::MAX)
}

#[cfg(any(feature = "backoff", feature = "http"))]
/// `wait` in whole milliseconds, as every language writes a wait. A wait an
/// engine answers is held to its bound, which is far below the most PHP's
/// integer holds; one past it would be that most.
pub(crate) fn ms(wait: std::time::Duration) -> i64 {
    whole(wait.as_millis())
}

#[cfg(number_count)]
/// `given`, a count of `what` PHP set, such as a limit on what is read, as
/// the count it is.
///
/// # Errors
///
/// A `ValueError` that names `what` where it is below zero, which no count
/// is.
pub(crate) fn count<T: TryFrom<i64>>(
    given: i64,
    what: &str,
) -> Result<T, ext_php_rs::exception::PhpException> {
    let counted = T::try_from(given).ok();
    counted.ok_or((what, given)).map_err(below)
}

#[cfg(number_count)]
/// The `ValueError` of a count of `what` PHP set below zero, `given`. It is
/// cold and passed to the call by its name, so a count that holds makes
/// nothing of it.
#[cold]
pub(crate) fn below((what, given): (&str, i64)) -> ext_php_rs::exception::PhpException {
    failure::value_error(format!("{what} is a count from 0, not {given}"))
}

#[cfg(any(feature = "prose", feature = "redact"))]
/// `given`, a count PHP set that an engine holds in 32 bits: none below
/// zero, and the most 32 bits hold above that.
pub(crate) fn held(given: i64) -> u32 {
    u32::try_from(given.max(0)).unwrap_or(u32::MAX)
}

#[cfg(number_limit)]
/// `given`, a limit on what is read that PHP set, as the count it is: every
/// limit is refused below zero in the same words.
///
/// # Errors
///
/// A `ValueError` where it is below zero.
pub(crate) fn limit<T: TryFrom<i64>>(given: i64) -> Result<T, ext_php_rs::exception::PhpException> {
    count(given, "a limit")
}
