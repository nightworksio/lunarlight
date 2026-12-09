//! A known value in each way a text carries it.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_bridge::redact as bridge;

use crate::failure::refused;
use crate::json;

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
        bridge::spelled(spelling, value).map_err(|failure| refused(&failure))
    }

    /// `value` in every spelling, each text once, and with each also in
    /// lower case and in upper case where `either_case`. A blank value has
    /// none.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers a list of texts.
    #[php(sensitive(value))]
    pub fn spellings(value: &str, either_case: bool) -> PhpResult<Vec<String>> {
        serde_json::from_str(&bridge::spellings(value, either_case)).map_err(json::unreadable)
    }
}
