//! `Lunarlight\Glob\GlobError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_glob::Error;

use crate::entries::runtime_exception;
use crate::enumeration;
use crate::failure;
use crate::php::whole;
use crate::thrown::{Made, made_by_factories};

/// Why a glob is refused, why a path does not stay below its root, or why
/// a glob cannot write a path back, by the name each has in every
/// language. An object PHP makes with no constructor holds the first,
/// which PHP never makes of a final class of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The glob is longer than its limits take.
    #[default]
    TooLong,
    /// It starts at the root of a file system rather than below one.
    Absolute,
    /// A segment of it is `..`, which climbs out of the directory it is in.
    Parent,
    /// It holds a `\`, which one file system reads as a separator and
    /// another as a character of a name.
    Backslash,
    /// Read strictly, a class that its segment never closes.
    Unclosed,
    /// Read strictly, a range of a class whose end is below its start.
    Backward,
    /// Read strictly with slots, a slot written with a form other than
    /// `word`.
    UnknownForm,
    /// A `?`, a class or a word that no capture gives a text to be written
    /// back with.
    Unfilled,
    /// A text given a wildcard within a segment holds a `/`.
    Slash,
    /// A text given a named slot is longer than a slot takes.
    SlotTooLong,
    /// A text given a wildcard is not one it takes.
    Untaken,
}

impl Reason {
    /// Every case, in the order they are declared.
    const ALL: [Self; 11] = [
        Self::TooLong,
        Self::Absolute,
        Self::Parent,
        Self::Backslash,
        Self::Unclosed,
        Self::Backward,
        Self::UnknownForm,
        Self::Unfilled,
        Self::Slash,
        Self::SlotTooLong,
        Self::Untaken,
    ];

    /// The name of the reason, in `snake_case`: the crate's kind, the same
    /// in every language.
    const fn kind(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::Absolute => "absolute",
            Self::Parent => "parent",
            Self::Backslash => "backslash",
            Self::Unclosed => "unclosed",
            Self::Backward => "backward",
            Self::UnknownForm => "unknown_form",
            Self::Unfilled => "unfilled",
            Self::Slash => "slash",
            Self::SlotTooLong => "slot_too_long",
            Self::Untaken => "untaken",
        }
    }

    /// The case of the crate's `error`, or none where the crate refuses for
    /// a reason PHP has no case for yet.
    fn of(error: Error) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|case| case.kind() == error.kind())
    }
}

enumeration::enumeration!(Reason, "Lunarlight\\Glob\\Reason", [
    TooLong = "TooLong": "too_long",
    Absolute = "Absolute": "absolute",
    Parent = "Parent": "parent",
    Backslash = "Backslash": "backslash",
    Unclosed = "Unclosed": "unclosed",
    Backward = "Backward": "backward",
    UnknownForm = "UnknownForm": "unknown_form",
    Unfilled = "Unfilled": "unfilled",
    Slash = "Slash": "slash",
    SlotTooLong = "SlotTooLong": "slot_too_long",
    Untaken = "Untaken": "untaken",
]);

/// Why a glob is refused, why a path does not stay below its root, or why
/// a glob cannot write a path back: the reason, and the numbers the crate
/// says it with. It holds nothing of the glob or the path.
#[php_class]
#[php(name = "Lunarlight\\Glob\\GlobError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct GlobError {
    reason: Reason,
    length: Option<i64>,
    most: Option<i64>,
    at: Option<i64>,
}

#[php_impl]
impl GlobError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// How long the glob, or the text given a slot, is, in bytes: for
    /// `Reason::TooLong` and `Reason::SlotTooLong` alone.
    #[php(getter)]
    pub fn get_length(&self) -> Option<i64> {
        self.length
    }

    /// The most bytes that are read of a glob, or that a slot takes: for
    /// `Reason::TooLong` and `Reason::SlotTooLong` alone.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        self.most
    }

    /// Where the `{` of a slot of an unknown form is in the glob, in bytes:
    /// for `Reason::UnknownForm` alone.
    #[php(getter)]
    pub fn get_at(&self) -> Option<i64> {
        self.at
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.kind()
    }
}

impl GlobError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's
    /// own crate makes: it is made before it is known to be needed, as a
    /// closure for it would be code no refusal runs.
    pub(crate) fn thrown(error: Error) -> PhpException {
        let unknown = failure::failed(
            "the crate refused for a reason PHP has no case for",
            error.kind(),
        );
        let (length, most, at) = match error {
            Error::TooLong { length, most } | Error::SlotTooLong { length, most } => {
                (Some(whole(length)), Some(whole(most)), None)
            }
            Error::UnknownForm { at } => (None, None, Some(whole(at))),
            _ => (None, None, None),
        };
        let made = Reason::of(error).map(|reason| {
            let fields = Self {
                reason,
                length,
                most,
                at,
            };
            Made::new(fields, error.to_string())
        });
        made.map_or(unknown, Made::thrown)
    }
}
