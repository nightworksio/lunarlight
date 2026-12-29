//! `Lunarlight\Toml\…`: a TOML file a person wrote, read within bounds and
//! edited a value at a time with every other byte of it as it was, over the
//! crate.
//!
//! A file of settings holds credentials. So a file and a value are reached
//! through a method, no dump shows either, no trace shows a file or a value
//! handed over, and a `TomlError` says where and never what: the key path
//! of the setting it is about is behind a method of its own.

mod error;
mod file;
mod limits;
mod value;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use error::{Reason, TomlError};
pub(crate) use file::Toml;
pub(crate) use limits::Limits;
pub(crate) use value::{Spelt, Value, ValueKind};

use crate::cases;
use crate::identity::Classes;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Reason>()
        .identity_class::<TomlError>()
        .identity_class::<Limits>()
        .identity_class::<Value>()
        .identity_class::<Toml>()
}

/// Registers the enums with a case named as a type of PHP's, `Bool` and
/// `Float`.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::plain::<ValueKind>()?;
    cases::plain::<Spelt>()
}
