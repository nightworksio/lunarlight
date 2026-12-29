//! What an error of a component explains itself with where it holds its
//! crate's refusal as an option: one PHP made with no constructor holds
//! none.

use ext_php_rs::exception::PhpException;

use super::{Code, Problem, explained};
use crate::thrown::unmade_object;

/// `error` explained as [`explained`] explains it, where the exception
/// holds one: one PHP made with no constructor holds none, which PHP never
/// makes of a final class of an extension, and is told it was not made.
///
/// # Errors
///
/// That the object was not made, where it holds no error. It is made
/// before it is known to be needed, as a closure for it would be code no
/// exception runs.
pub(crate) fn explained_if_made(
    error: Option<&impl lunarlight_problem::Explain>,
    code: &Code,
) -> Result<Problem, PhpException> {
    let unmade = unmade_object();
    error.map(|error| explained(error, code)).ok_or(unmade)
}
