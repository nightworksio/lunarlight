//! `Lunarlight\Json\Limits`, `Layout`, `LineEnd` and `Integers`: how far a
//! reader goes, how what is added is laid out where a document shows no
//! layout of its own, and how a canonical form takes an integer.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_json::{Error, Indent, Kind, Options};

use super::JsonError;
use crate::failure;
use crate::number::{count, limit, whole};

/// The most a reader takes on: how many bytes, and how many arrays and
/// objects within each other. An edit is held to them too: one that would
/// make a text these refuse is refused instead.
///
/// By default 1 MiB, nested 128 deep: more than a file kept by hand or a
/// service's answer needs, and little enough that a hostile one costs
/// little. Nothing reads a text by a call for each level, so the depth is
/// there for whatever takes a value from here next.
#[php_class]
#[php(name = "Lunarlight\\Json\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(pub(crate) lunarlight_json::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a text that are read, unless the limits say
    /// otherwise: 1 MiB.
    const MOST_BYTES: i64 = 1_048_576;

    /// The most arrays and objects within each other, unless the limits
    /// say otherwise.
    const MOST_DEPTH: i64 = 128;

    /// The reader's own limits, `MOST_BYTES` and `MOST_DEPTH`.
    pub fn __construct() -> Self {
        Self(lunarlight_json::Limits::new())
    }

    /// The same limits, reading a text of at most `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, reading arrays and objects at most `depth` within
    /// each other: `{}` is one deep, `[{}]` two, and `1` none.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `depth` is below 0.
    pub fn depth(&self, depth: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.depth(limit(depth)?)))
    }

    /// The most bytes of a text that are read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The most arrays and objects within each other that are read.
    pub fn most_depth(&self) -> i64 {
        whole(self.0.most_depth())
    }
}

impl Limits {
    /// The limits PHP handed over, or the reader's own where it handed none.
    pub(crate) fn or_own(limits: Option<&Self>) -> lunarlight_json::Limits {
        limits.map_or_else(lunarlight_json::Limits::new, |limits| limits.0)
    }
}

/// How a line of what is added ends, where the document has no line end of
/// its own.
#[php_enum]
#[php(name = "Lunarlight\\Json\\LineEnd")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnd {
    /// `\n`, as most tools write JSON.
    #[default]
    #[php(value = "lf")]
    Lf,
    /// `\r\n`.
    #[php(value = "crlf")]
    CrLf,
}

impl LineEnd {
    /// The crate's line end this case is.
    pub(super) const fn read(self) -> lunarlight_json::LineEnd {
        match self {
            Self::Lf => lunarlight_json::LineEnd::Lf,
            Self::CrLf => lunarlight_json::LineEnd::CrLf,
        }
    }
}

/// How a canonical form takes an integer that no double holds.
#[php_enum]
#[php(name = "Lunarlight\\Json\\Integers")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Integers {
    /// Refused as `Reason::Inexact` where the canonical text would name
    /// another number: an identifier or an amount written as an integer is
    /// rarely meant as a double.
    #[default]
    #[php(value = "exact")]
    Exact,
    /// Read as the double nearest to it and written as that double, as RFC
    /// 8785 reads every number.
    #[php(value = "rounded")]
    Rounded,
}

impl Integers {
    /// The crate's way this case is, where PHP named one, and the default
    /// otherwise.
    pub(super) const fn or_exact(integers: Option<Self>) -> lunarlight_json::Integers {
        match integers {
            Some(Self::Rounded) => lunarlight_json::Integers::Rounded,
            Some(Self::Exact) | None => lunarlight_json::Integers::Exact,
        }
    }
}

/// The layout of what is added to a document that shows none of its own,
/// such as an object added to a file that is `{}`: a document's own layout
/// always wins.
#[php_class]
#[php(name = "Lunarlight\\Json\\Layout")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone, Copy)]
pub struct Layout {
    indent: Indent,
    line_end: LineEnd,
}

#[php_impl]
impl Layout {
    /// The most spaces an indent is: what a level of a file kept by hand
    /// is indented by is two, four or eight, and an indent read from a
    /// settings file or an editor's options is refused past it.
    const MOST_INDENT: i64 = 16;

    /// Each level indented by `indent`, a number of spaces or `'tab'`, two
    /// spaces where it is left out, and each line ended by `lineEnd`, `\n`
    /// where it is left out.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::TooWide` for more than `MOST_INDENT`
    /// spaces, a `ValueError` for a number below 0 or a text other than
    /// `'tab'`, and a `TypeError` for a value that is neither.
    pub fn __construct(
        indent: Option<&Zval>,
        line_end: Option<LineEnd>,
    ) -> Result<Self, PhpException> {
        Ok(Self {
            indent: indented(indent)?,
            line_end: line_end.unwrap_or_default(),
        })
    }

    /// What each level is indented by: a number of spaces, or `'tab'`.
    #[php(getter)]
    pub fn get_indent(&self) -> Result<Zval, PhpException> {
        let mut indent = Zval::new();
        match self.indent.width() {
            Some(spaces) => indent.set_long(whole(spaces)),
            None => indent.set_string(TAB, false)?,
        }
        Ok(indent)
    }

    /// How each line ends.
    #[php(getter)]
    pub fn get_line_end(&self) -> LineEnd {
        self.line_end
    }
}

/// What a tab is called where a number of spaces could stand.
const TAB: &str = "tab";

/// The indent `given` names: a number of spaces, `'tab'`, or two spaces
/// where it is left out or `null`.
///
/// # Errors
///
/// A `JsonError` of `Reason::TooWide` for more than `MOST_INDENT` spaces,
/// as the crate's `Indent::spaces` refuses them, a `ValueError` for a
/// number below 0 or a text other than `'tab'`, and a `TypeError` for a
/// value that is neither.
pub(super) fn indented(given: Option<&Zval>) -> Result<Indent, PhpException> {
    let Some(given) = given.filter(|given| !given.is_null()) else {
        return Ok(Indent::default());
    };
    if let Some(spaces) = given.long() {
        let spaces = count(spaces, "an indent in spaces")?;
        return Indent::spaces(spaces).map_err(JsonError::thrown);
    }
    match given.str() {
        Some(TAB) => Ok(Indent::TAB),
        Some(_) => Err(failure::value_error("an indent written as a text is 'tab'")),
        None => Err(failure::type_error(
            "an indent is a number of spaces or 'tab'",
        )),
    }
}

/// What a document is read and edited with: `limits`, or the reader's own,
/// and `layout`, or two spaces and `\n`.
pub(super) fn options(limits: Option<&Limits>, layout: Option<&Layout>) -> Options {
    let options = Options::new().limits(Limits::or_own(limits));
    match layout {
        Some(layout) => options
            .indent(layout.indent)
            .line_end(layout.line_end.read()),
        None => options,
    }
}

/// `bytes` as the text the crate reads, within `limits`, or the crate's
/// refusal where they are not UTF-8: `too_large` past the limits, which the
/// crate refuses before it reads a byte, and otherwise `unexpected` at the
/// first byte that is no part of a character.
pub(super) fn text<'t>(
    bytes: &'t [u8],
    limits: &lunarlight_json::Limits,
) -> Result<&'t str, Error> {
    std::str::from_utf8(bytes).map_err(|wrong| {
        let most = limits.most_bytes();
        if bytes.len() > most {
            Error::in_bytes(Kind::TooLarge { limit: most }, bytes, most)
        } else {
            Error::in_bytes(Kind::Unexpected, bytes, wrong.valid_up_to())
        }
    })
}
