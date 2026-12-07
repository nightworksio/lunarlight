//! A known value in each way a text carries it.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::zend::ce;
use lunarlight_redact::Spelling as Engine;
use lunarlight_secret::Secret;

/// One way a text carries a value, by its name in every language.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Spelling")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Spelling;

#[php_impl]
impl Spelling {
    /// `value` in the spelling named `spelling`, as the package's
    /// `Spelling::of` writes it.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a spelling there is not.
    #[php(sensitive(value))]
    pub fn of(spelling: &str, value: &str) -> PhpResult<String> {
        Engine::ALL
            .into_iter()
            .find(|each| each.name() == spelling)
            .map(|each| each.of(value))
            .ok_or_else(|| {
                PhpException::new(
                    format!("there is no spelling {spelling}"),
                    0,
                    ce::value_error(),
                )
            })
    }

    /// `value` in every spelling, each text once, and with each also in
    /// lower case and in upper case where `either_case`. A blank value has
    /// none.
    #[php(sensitive(value))]
    pub fn spellings(value: &str, either_case: bool) -> Vec<String> {
        let secret = Secret::new(value.to_owned());
        let spelled = if either_case {
            lunarlight_redact::spellings_in_either_case(&secret)
        } else {
            lunarlight_redact::spellings(&secret)
        };
        spelled
            .iter()
            .map(|spelling| spelling.expose().clone())
            .collect()
    }
}
