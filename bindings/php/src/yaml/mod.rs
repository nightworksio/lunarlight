//! `Lunarlight\Yaml\…`: YAML a stranger wrote, read within bounds into
//! the values the core schema of YAML 1.2 says it holds, and a value of a
//! file of settings set with every other byte of it as it was, over the
//! crate.
//!
//! A text is UTF-8, as the crate reads one: a text that is not is refused
//! as `Reason::Syntax` at the first byte that is no part of a character,
//! on the line an editor shows it on. A refusal holds the reason, the byte
//! and its line and the bound passed, and nothing of the text.

mod edit;
mod error;
mod node;
mod options;
mod tree;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_yaml::{Error, Kind};

pub(crate) use edit::Edit;
pub(crate) use error::{Reason, YamlError};
pub(crate) use node::{Document, Key, Mapping, Node, Sequence};
pub(crate) use options::{Limits, MergeKeys, Options, Quoting};
pub(crate) use tree::Tree;

use crate::identity::Classes;
use crate::thrown::made_by_factories;

/// How a text value is written, by the word every language spells it
/// with.
#[php_enum]
#[php(name = "Lunarlight\\Yaml\\Style")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Without quotes.
    #[php(value = "plain")]
    Plain,
    /// Between `'`.
    #[php(value = "single")]
    Single,
    /// Between `"`.
    #[php(value = "double")]
    Double,
    /// A block that keeps its line ends, after `|`.
    #[php(value = "literal")]
    Literal,
    /// A block that folds its lines, after `>`.
    #[php(value = "folded")]
    Folded,
}

impl Style {
    /// The case of the crate's style, or none for one PHP has no case for
    /// yet: the crate's styles may grow.
    fn of(style: lunarlight_yaml::Style) -> Option<Self> {
        let cases = [
            (lunarlight_yaml::Style::Plain, Self::Plain),
            (lunarlight_yaml::Style::Single, Self::Single),
            (lunarlight_yaml::Style::Double, Self::Double),
            (lunarlight_yaml::Style::Literal, Self::Literal),
            (lunarlight_yaml::Style::Folded, Self::Folded),
        ];
        let case = cases.into_iter().find(|(read, _)| *read == style);
        case.map(|(_, case)| case)
    }
}

/// YAML read as the crate reads it: the same values, at the same bytes,
/// and the same refusals by the same names. Its methods are static, and
/// nothing makes one.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Yaml")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Yaml;

#[php_impl]
impl Yaml {
    /// The one document `text` holds, read within `options`, or the
    /// reader's own.
    ///
    /// # Errors
    ///
    /// A `YamlError`: `Reason::TooLarge` for a text longer than the
    /// options allow, before anything is read; `Reason::Syntax` for one
    /// that is not YAML, `Reason::Empty` for one that holds no document
    /// and `Reason::Documents` at the second document of one that holds
    /// more; and the reason of the first value or key it does not take, or
    /// that passes a bound, each alias counted as the value it names.
    #[php(sensitive(text))]
    pub fn read(
        text: BinarySlice<u8>,
        options: Option<&Options>,
    ) -> Result<Document, PhpException> {
        let text = utf8(text.into())?;
        let read = lunarlight_yaml::read(text, &Options::read(options));
        read.map(Document::of).map_err(YamlError::thrown)
    }

    /// Every document `text` holds, in order: none for a text that is
    /// empty, or comments alone. The bounds are those of the whole text.
    ///
    /// # Errors
    ///
    /// As `read()`, but for `Reason::Empty` and `Reason::Documents`, which
    /// a stream is never refused with.
    #[php(sensitive(text))]
    pub fn read_all(
        text: BinarySlice<u8>,
        options: Option<&Options>,
    ) -> Result<Vec<Document>, PhpException> {
        let text = utf8(text.into())?;
        let read = lunarlight_yaml::read_all(text, &Options::read(options));
        let documents = read.map_err(YamlError::thrown)?;
        Ok(documents.into_iter().map(Document::of).collect())
    }
}

/// `bytes` as the text they are.
///
/// # Errors
///
/// A `YamlError` of `Reason::Syntax` at the first byte that is no part of
/// a character.
fn utf8(bytes: &[u8]) -> Result<&str, PhpException> {
    std::str::from_utf8(bytes).map_err(|error| {
        YamlError::thrown(Error::in_bytes(Kind::Syntax, bytes, error.valid_up_to()))
    })
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Style>()
        .enumeration::<MergeKeys>()
        .enumeration::<Quoting>()
        .identity_class::<YamlError>()
        .identity_class::<Limits>()
        .identity_class::<Options>()
        .identity_class::<Document>()
        .identity_class::<Node>()
        .identity_class::<Sequence>()
        .identity_class::<Mapping>()
        .identity_class::<Key>()
        .identity_class::<Tree>()
        .identity_class::<Yaml>()
        .identity_class::<Edit>()
}
