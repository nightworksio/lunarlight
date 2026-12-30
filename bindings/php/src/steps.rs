//! The steps of a path PHP hands over, `['server', 'port']`, to a file of
//! settings `config` or `toml` reads, or of a claim `oauth` reads, and the
//! path of the setting such a file's error is about, handed back. A list of
//! names `oauth` takes, of scopes or of an order, is handed over the same
//! way.

use ext_php_rs::convert::FromZval;
use ext_php_rs::flags::DataType;
use ext_php_rs::types::{ZendHashTable, Zval};

/// The steps of a path, a list of texts. An index of an array is written in
/// decimal, as the crate reads it.
///
/// It is as public as the methods of PHP's classes that take it, which the
/// extension's module hands to PHP.
#[derive(Clone, Copy)]
pub struct Steps<'a>(&'a ZendHashTable);

impl<'a> Steps<'a> {
    /// The steps, as the crate takes them: each is a text, as `from_zval`
    /// takes no other list.
    pub(crate) fn all(self) -> Vec<&'a str> {
        self.0.values().filter_map(Zval::str).collect()
    }
}

impl<'a> FromZval<'a> for Steps<'a> {
    const TYPE: DataType = DataType::Array;

    fn from_zval(value: &'a Zval) -> Option<Self> {
        let steps = value.array()?;
        let texts = steps.values().all(|step| step.str().is_some());
        texts.then_some(Self(steps))
    }
}

/// The key path of the setting an error of a file is about, as PHP holds
/// it, where it is about one.
#[cfg(any(feature = "config", feature = "toml"))]
pub(crate) fn path(path: Option<&[String]>) -> Option<Vec<String>> {
    path.map(<[String]>::to_vec)
}

/// The message of `refusal`, an error of a file, with the key path of the
/// setting it is about as `said` writes it, for the file's author, or
/// nothing where PHP made the error with no constructor, which it never does
/// of a final class of an extension.
#[cfg(any(feature = "config", feature = "toml"))]
pub(crate) fn with_path<E, D: std::fmt::Display>(
    refusal: Option<&E>,
    said: impl FnOnce(&E) -> D,
) -> String {
    refusal.map_or_else(String::new, |refusal| said(refusal).to_string())
}
