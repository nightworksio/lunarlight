//! A value in each way a text carries it, as the crate's `Spelling` writes
//! it. The value is a secret, lent as a handle, and each spelling of it is
//! answered as one made from it, under its name, bound to its hosts and
//! expiring when it does, so no credential crosses as text and none goes
//! where the value may not.

use lunarlight_redact::Spelling;

use crate::failure::Failure;
use crate::secret::Secret;

/// `value` in the spelling named `spelling`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for a spelling there is not, which
/// names the one it most likely meant where one is near it, or for a value
/// that is not UTF-8, which quotes nothing of it.
pub fn spelled(spelling: &str, value: &Secret) -> Result<Secret, Failure> {
    let named = Spelling::named(spelling).ok_or_else(|| unspelled(spelling))?;
    let text = value.as_text()?;
    Ok(value.derived(named.of(text)))
}

/// That there is no spelling `spelling`, naming the one it most likely
/// meant where one is near it.
#[cold]
fn unspelled(spelling: &str) -> Failure {
    match Spelling::nearest(spelling) {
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
    }
}

/// `value` in every spelling, each text once, and each also in lower case
/// and in upper case where `either_case`, each made from the value as
/// [`spelled`] makes one. A blank value has none.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where the value is not UTF-8, which
/// quotes nothing of it.
pub fn spellings(value: &Secret, either_case: bool) -> Result<Vec<Secret>, Failure> {
    let secret = value.text()?;
    let spelled = if either_case {
        lunarlight_redact::spellings_in_either_case(&secret)
    } else {
        lunarlight_redact::spellings(&secret)
    };
    Ok(spelled
        .iter()
        .map(|spelling| value.derived(spelling.expose().as_bytes()))
        .collect())
}
