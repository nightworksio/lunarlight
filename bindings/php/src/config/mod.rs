//! `Lunarlight\Config\…`: files other programs own, edited a value at a time
//! with every other byte as it was, over the crate.
//!
//! A file of settings holds credentials. So what a value says is behind a
//! method, no dump shows it, no trace shows a file or a value handed over,
//! and a `ConfigError` says where and never what.

mod dotenv;
mod error;
mod ini;
mod limits;
mod path;
mod php;
mod region;
mod steps;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use dotenv::{Dotenv, DotenvValue};
pub(crate) use error::ConfigError;
pub(crate) use ini::{Ini, IniKind, IniValue};
pub(crate) use limits::Limits;
pub(crate) use path::{Format, Path};
pub(crate) use php::{Php, PhpKind, PhpValue};
pub(crate) use region::{Checked, Marker, Regions, Standing};

use crate::cases;
use crate::thrown::never_made;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Format>()
        .enumeration::<Standing>()
        .class::<ConfigError>()
        .class::<Limits>()
        .class::<DotenvValue>()
        .class::<Dotenv>()
        .class::<IniValue>()
        .class::<Ini>()
        .class::<PhpValue>()
        .class::<Php>()
        .class::<Path>()
        .class::<Regions>()
        .class::<Checked>()
        .class::<Marker>()
}

/// Registers the enums with a case named as a word or a type of PHP's.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::plain::<IniKind>()?;
    cases::plain::<PhpKind>()
}
