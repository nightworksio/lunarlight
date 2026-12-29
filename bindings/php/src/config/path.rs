//! `Lunarlight\Config\Path`: a value at a path of a file in any `Format`,
//! read and set.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::steps::Steps;
use super::{ConfigError, Limits};
use crate::thrown::made_by_factories;

/// The format of a file a value is reached in.
#[php_enum]
#[php(name = "Lunarlight\\Config\\Format")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// YAML.
    #[php(value = "yaml")]
    Yaml,
    /// An INI file, as `Ini` reads it.
    #[php(value = "ini")]
    Ini,
    /// An environment file, as `Dotenv` reads it.
    #[php(value = "dotenv")]
    Dotenv,
    /// TOML.
    #[php(value = "toml")]
    Toml,
    /// A PHP file that returns an array, as `Php` reads it.
    #[php(value = "php")]
    Php,
    /// JSON.
    #[php(value = "json")]
    Json,
    /// XML: the text of an element, or the value of an attribute, `@name`.
    #[php(value = "xml")]
    Xml,
}

impl Format {
    /// The crate's format this case is.
    const fn read(self) -> lunarlight_config::Format {
        match self {
            Self::Yaml => lunarlight_config::Format::Yaml,
            Self::Ini => lunarlight_config::Format::Ini,
            Self::Dotenv => lunarlight_config::Format::Dotenv,
            Self::Toml => lunarlight_config::Format::Toml,
            Self::Php => lunarlight_config::Format::Php,
            Self::Json => lunarlight_config::Format::Json,
            Self::Xml => lunarlight_config::Format::Xml,
        }
    }
}

/// A value at a path of a file, reached alike in every format: the steps of
/// `server.auth.token` are `server`, `auth` and `token`. Of static methods
/// alone.
#[php_class]
#[php(name = "Lunarlight\\Config\\Path")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Path;

#[php_impl]
impl Path {
    /// The steps of the dotted path `path`, where `\.` is a `.` within a step
    /// and `\\` a `\`.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `path` for an empty step, and for a `\` before
    /// anything else.
    pub fn dotted(path: &str) -> Result<Vec<String>, PhpException> {
        lunarlight_config::path::dotted(path).map_err(ConfigError::thrown)
    }

    /// The value at `path` of `text`, a file in `format`, as text, or nothing
    /// where the file holds no value of one spelling there.
    ///
    /// # Errors
    ///
    /// A `ConfigError` for a path the format cannot name, and for a file it
    /// refuses or that is past `limits`.
    #[php(sensitive(text))]
    pub fn get(
        format: Format,
        text: &str,
        path: Steps<'_>,
        limits: Option<&Limits>,
    ) -> Result<Option<String>, PhpException> {
        let limits = Limits::or_own(limits);
        lunarlight_config::path::get(format.read(), text, &path.all(), &limits)
            .map_err(ConfigError::thrown)
    }

    /// `text`, a file in `format`, with the value at `path` set to the text
    /// `value`, and every other byte as it was.
    ///
    /// # Errors
    ///
    /// As `get()`, and a `ConfigError` where the value there is one that would
    /// be lost.
    #[php(sensitive(text, value))]
    pub fn set(
        format: Format,
        text: &str,
        path: Steps<'_>,
        value: &str,
        limits: Option<&Limits>,
    ) -> Result<String, PhpException> {
        let limits = Limits::or_own(limits);
        lunarlight_config::path::set(format.read(), text, &path.all(), value, &limits)
            .map_err(ConfigError::thrown)
    }
}
