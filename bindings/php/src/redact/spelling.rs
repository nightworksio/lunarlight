//! A known value in each way a text carries it.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_secret::Secret;

use crate::failure;

/// One way a text carries a value, by its name in every language.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Spelling")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Spelling;

#[php_impl]
impl Spelling {
    /// `value` in the spelling named `spelling`, as the crate's
    /// `Spelling::of` writes it.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a spelling there is not, which names the one it
    /// most likely meant where one is near it.
    #[php(sensitive(value))]
    pub fn of(spelling: &str, value: &str) -> Result<String, PhpException> {
        let named =
            lunarlight_redact::Spelling::named(spelling).ok_or_else(|| unspelled(spelling))?;
        Ok(named.of(value))
    }

    /// `value` in every spelling, each text once, and with each also in
    /// lower case and in upper case where `either_case`. A blank value has
    /// none.
    #[php(sensitive(value))]
    pub fn spellings(value: &str, either_case: bool) -> Vec<String> {
        let value: Secret<String> = Secret::new(value);
        let spelled = if either_case {
            lunarlight_redact::spellings_in_either_case(&value)
        } else {
            lunarlight_redact::spellings(&value)
        };
        // PHP takes each as a string of its own: the crate's copy is wiped
        // when its secret is dropped.
        spelled
            .iter()
            .map(|spelling| spelling.expose().clone())
            .collect()
    }
}

/// That there is no spelling `spelling`, naming the one it most likely
/// meant where one is near it, in the words every language refuses it in.
#[cold]
fn unspelled(spelling: &str) -> PhpException {
    failure::value_error(match lunarlight_redact::Spelling::nearest(spelling) {
        Some(meant) => format!(
            "there is no spelling {spelling}; did you mean {}?",
            meant.name()
        ),
        None => format!("there is no spelling {spelling}"),
    })
}
