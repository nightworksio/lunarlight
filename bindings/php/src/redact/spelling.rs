//! A known value in each way a text carries it.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_bridge::redact as bridge;
use lunarlight_bridge::secret::Secret;

use crate::failure::refused;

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
    /// A `ValueError` for a spelling there is not.
    #[php(sensitive(value))]
    pub fn of(spelling: &str, value: &str) -> Result<String, PhpException> {
        let value = Secret::new(value.as_bytes(), None);
        let spelled = bridge::spelled(spelling, &value).map_err(|failure| refused(&failure))?;
        Ok(text(&spelled))
    }

    /// `value` in every spelling, each text once, and with each also in
    /// lower case and in upper case where `either_case`. A blank value has
    /// none.
    ///
    /// # Errors
    ///
    /// None in practice: a text is always one.
    #[php(sensitive(value))]
    pub fn spellings(value: &str, either_case: bool) -> Result<Vec<String>, PhpException> {
        let value = Secret::new(value.as_bytes(), None);
        let spelled =
            bridge::spellings(&value, either_case).map_err(|failure| refused(&failure))?;
        Ok(spelled.iter().map(text).collect())
    }
}

/// The text a spelling the bridge made holds, which PHP takes as a string of
/// its own: the bridge's copy is wiped when its handle is dropped.
fn text(spelled: &Secret) -> String {
    String::from_utf8_lossy(spelled.expose()).into_owned()
}
