//! A value in each way a text carries it, as the crate's `Spelling` writes
//! it.

use lunarlight_redact::Spelling;

use crate::failure::{Failure, written};

/// `value` in the spelling named `spelling`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for a spelling there is not, which
/// names the one it most likely meant where one is near it.
pub fn spelled(spelling: &str, value: &str) -> Result<String, Failure> {
    Spelling::named(spelling)
        .map(|named| named.of(value))
        .ok_or_else(|| match Spelling::nearest(spelling) {
            Some(meant) => Failure::new(
                Failure::REQUEST,
                format_args!(
                    "there is no spelling {spelling}; did you mean {}?",
                    meant.name()
                ),
            ),
            None => Failure::new(
                Failure::REQUEST,
                format_args!("there is no spelling {spelling}"),
            ),
        })
}

/// `value` in every spelling, each text once, and each also in lower case
/// and in upper case where `either_case`, as a JSON list. A blank value has
/// none.
#[must_use]
pub fn spellings(value: &str, either_case: bool) -> String {
    let secret = lunarlight_secret::Secret::new(value.to_owned());
    let spelled = if either_case {
        lunarlight_redact::spellings_in_either_case(&secret)
    } else {
        lunarlight_redact::spellings(&secret)
    };
    let texts: Vec<&String> = spelled
        .iter()
        .map(lunarlight_secret::Secret::expose)
        .collect();
    written(&texts)
}
