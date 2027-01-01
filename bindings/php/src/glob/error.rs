//! `Lunarlight\Glob\GlobError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_glob::Error;

use crate::entries::runtime_exception;
use crate::enumeration;
use crate::failure;
use crate::number::whole;
use crate::thrown::{Made, thrown_by_factories};

enumeration::enumeration!(
    /// Why a glob is refused, why a path does not stay below its root, or why
    /// a glob cannot write a path back, by the name each has in every
    /// language. An object PHP makes with no constructor holds the first,
    /// which PHP never makes of a final class of an extension.
    Reason = "Lunarlight\\Glob\\Reason", default TooLong, [
        /// The glob is longer than its limits take.
        TooLong = "TooLong": "too_long",
        /// It starts at the root of a file system rather than below one.
        Absolute = "Absolute": "absolute",
        /// A segment of it is `..`, which climbs out of the directory it is in.
        Parent = "Parent": "parent",
        /// It holds a `\`, which one file system reads as a separator and
        /// another as a character of a name.
        Backslash = "Backslash": "backslash",
        /// Read strictly, a class that its segment never closes.
        Unclosed = "Unclosed": "unclosed",
        /// Read strictly, a range of a class whose end is below its start.
        Backward = "Backward": "backward",
        /// Read strictly with slots, a slot written with a form other than
        /// `word`.
        UnknownForm = "UnknownForm": "unknown_form",
        /// A `?`, a class or a word that no capture gives a text to be written
        /// back with.
        Unfilled = "Unfilled": "unfilled",
        /// A text given a wildcard within a segment holds a `/`.
        Slash = "Slash": "slash",
        /// A text given a named slot is longer than a slot takes.
        SlotTooLong = "SlotTooLong": "slot_too_long",
        /// A text given a wildcard is not one it takes.
        Untaken = "Untaken": "untaken",
    ]
);

/// Why a glob is refused, why a path does not stay below its root, or why
/// a glob cannot write a path back: the reason, and the numbers the crate
/// says it with. It holds nothing of the glob or the path.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Glob\\GlobError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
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
        self.reason.into()
    }
}

impl GlobError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    pub(crate) fn thrown(error: Error) -> PhpException {
        let unknown = error.kind();
        let (length, most, at) = match error {
            Error::TooLong { length, most } | Error::SlotTooLong { length, most } => {
                (Some(whole(length)), Some(whole(most)), None)
            }
            Error::UnknownForm { at } => (None, None, Some(whole(at))),
            _ => (None, None, None),
        };
        let made = Reason::try_from(unknown).ok().map(|reason| {
            let fields = Self {
                reason,
                length,
                most,
                at,
            };
            Made::of(fields, &error)
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}
