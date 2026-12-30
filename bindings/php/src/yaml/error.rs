//! `Lunarlight\Yaml\YamlError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_yaml::{Error, Kind};

use crate::entries::runtime_exception;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};
use crate::{enumeration, failure};

/// Why a text was not read, or an edit not made, by the name each has in
/// every language. An object PHP makes with no constructor holds the
/// first, which PHP never makes of a final class of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The text is not YAML, or an alias names an anchor its document does
    /// not set.
    #[default]
    Syntax,
    /// The text holds no document, and one is asked for.
    Empty,
    /// The text holds a second document, and one is asked for.
    Documents,
    /// A value is written with a tag, which is not taken.
    Tag,
    /// A mapping has a merge key, `<<` without quotes, which is not read.
    MergeKey,
    /// A key is a sequence, a mapping or an alias.
    Key,
    /// A mapping has a key twice.
    DuplicateKey,
    /// An alias names the value it is inside.
    Alias,
    /// A plain integer is larger than 64 bits hold.
    Overflow,
    /// The text is longer than the limits allow.
    TooLarge,
    /// The text nests deeper than the limits allow, aliases expanded.
    TooDeep,
    /// The text holds more values than the options allow, aliases
    /// expanded.
    TooMany,
    /// The values say more text than the limits allow bytes, aliases
    /// expanded.
    TooLong,
    /// A path to edit names a key or an index the text does not have.
    NoPath,
    /// A path to edit steps into a scalar, or names an item by what is no
    /// index.
    Mismatch,
    /// A path to edit names a sequence or a mapping.
    NotScalar,
    /// A path to edit reaches its value through an alias or an anchor.
    Shared,
    /// A key would be added to a flow mapping.
    Flow,
    /// An item cannot be added to a sequence, or taken out of it, with
    /// every other value as it is.
    Layout,
    /// A key added would be written in more than 1024 characters, which a
    /// reader takes for no key on its line.
    LongKey,
}

impl Reason {
    /// Every case, in the order they are declared.
    const ALL: [Self; 20] = [
        Self::Syntax,
        Self::Empty,
        Self::Documents,
        Self::Tag,
        Self::MergeKey,
        Self::Key,
        Self::DuplicateKey,
        Self::Alias,
        Self::Overflow,
        Self::TooLarge,
        Self::TooDeep,
        Self::TooMany,
        Self::TooLong,
        Self::NoPath,
        Self::Mismatch,
        Self::NotScalar,
        Self::Shared,
        Self::Flow,
        Self::Layout,
        Self::LongKey,
    ];

    /// The name of the case, the crate's kind.
    const fn name(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Empty => "empty",
            Self::Documents => "documents",
            Self::Tag => "tag",
            Self::MergeKey => "merge_key",
            Self::Key => "key",
            Self::DuplicateKey => "duplicate_key",
            Self::Alias => "alias",
            Self::Overflow => "overflow",
            Self::TooLarge => "too_large",
            Self::TooDeep => "too_deep",
            Self::TooMany => "too_many",
            Self::TooLong => "too_long",
            Self::NoPath => "no_path",
            Self::Mismatch => "mismatch",
            Self::NotScalar => "not_scalar",
            Self::Shared => "shared",
            Self::Flow => "flow",
            Self::Layout => "layout",
            Self::LongKey => "long_key",
        }
    }

    /// The case of the crate's kind, or none where the crate refuses for a
    /// reason PHP has no case for yet.
    fn of(kind: &str) -> Option<Self> {
        enumeration::case_of(&Self::ALL, Self::name, &kind)
    }
}

enumeration::enumeration!(Reason, "Lunarlight\\Yaml\\Reason", [
    Syntax = "Syntax": "syntax",
    Empty = "Empty": "empty",
    Documents = "Documents": "documents",
    Tag = "Tag": "tag",
    MergeKey = "MergeKey": "merge_key",
    Key = "Key": "key",
    DuplicateKey = "DuplicateKey": "duplicate_key",
    Alias = "Alias": "alias",
    Overflow = "Overflow": "overflow",
    TooLarge = "TooLarge": "too_large",
    TooDeep = "TooDeep": "too_deep",
    TooMany = "TooMany": "too_many",
    TooLong = "TooLong": "too_long",
    NoPath = "NoPath": "no_path",
    Mismatch = "Mismatch": "mismatch",
    NotScalar = "NotScalar": "not_scalar",
    Shared = "Shared": "shared",
    Flow = "Flow": "flow",
    Layout = "Layout": "layout",
    LongKey = "LongKey": "long_key",
]);

/// Why a text was not read, or an edit not made: the reason, the byte and
/// its line, and the bound the text passed. It never quotes the text, as
/// a document may hold a credential, so it may be printed.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Yaml\\YamlError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct YamlError {
    reason: Reason,
    refusal: Error,
}

/// A refusal of no text, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for YamlError {
    fn default() -> Self {
        Self {
            reason: Reason::default(),
            refusal: Error::new(Kind::Syntax, "", 0),
        }
    }
}

#[php_impl]
impl YamlError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The byte it is at, from the start of the text: the start of the
    /// value, the key, the alias or the document that is refused, the end
    /// of a text that holds no document, or where the text passes its
    /// size; for a text that is not YAML, where the parser stopped.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.refusal.at())
    }

    /// The line of the text the byte is on, from 1. It is no `$line`,
    /// which an exception holds for the line of PHP it was made on.
    #[php(getter)]
    pub fn get_text_line(&self) -> i64 {
        whole(self.refusal.line())
    }

    /// The bound the text passed: for `Reason::TooLarge`,
    /// `Reason::TooDeep`, `Reason::TooMany` and `Reason::TooLong` alone.
    #[php(getter)]
    pub fn get_limit(&self) -> Option<i64> {
        match self.refusal.reason() {
            Kind::TooLarge { limit }
            | Kind::TooDeep { limit }
            | Kind::TooMany { limit }
            | Kind::TooLong { limit } => Some(whole(limit)),
            _ => None,
        }
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.refusal.kind()
    }
}

impl YamlError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    pub(crate) fn thrown(refusal: Error) -> PhpException {
        let unknown = refusal.kind();
        let made = Reason::of(refusal.kind()).map(|reason| {
            let fields = Self { reason, refusal };
            Made::of(fields, &refusal)
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it, with its line as the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for YamlError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
