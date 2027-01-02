//! `Lunarlight\Ical\IcalError` and its `Reason`.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_ical::{Error, Kind};

use crate::entries::runtime_exception;
use crate::enumeration;
use crate::failure;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::refused::refused;
use crate::thrown::{Made, thrown_by_factories};

// `Empty` is a word of PHP's, which `#[php_enum]` refuses as the name of a
// case.
enumeration::enumeration!(
    /// Why a calendar is not read or not written, by the name each has in every
    /// language.
    Reason = "Lunarlight\\Ical\\Reason", default TooLarge, [
        /// The file has more bytes than are read.
        TooLarge = "TooLarge": "too_large",
        /// A line, once its folds are joined, is longer than is read.
        LineTooLong = "LineTooLong": "line_too_long",
        /// The file has more components than are read.
        TooManyComponents = "TooManyComponents": "too_many_components",
        /// The file has more properties than are read.
        TooManyProperties = "TooManyProperties": "too_many_properties",
        /// The file has more parameter values than are read.
        TooManyParams = "TooManyParams": "too_many_params",
        /// Components nest deeper than is read.
        TooDeep = "TooDeep": "too_deep",
        /// A line is not UTF-8, once its folds are joined.
        NotText = "NotText": "not_text",
        /// A line is not a content line.
        Syntax = "Syntax": "syntax",
        /// A component is not ended before the file is.
        Unclosed = "Unclosed": "unclosed",
        /// An `END` ends no component, or another one than the last begun.
        Mismatched = "Mismatched": "mismatched",
        /// A property stands outside every component.
        Outside = "Outside": "outside",
        /// The file holds no calendar at all.
        Empty = "Empty": "empty",
        /// A component outside every other is not a `VCALENDAR`.
        NotCalendar = "NotCalendar": "not_calendar",
        /// The file holds more than the one calendar asked for.
        Several = "Several": "several",
        /// A value an event is placed by cannot be read as its type, or is given
        /// twice.
        Value = "Value": "value",
        /// An event has both a `DTEND` and a `DURATION`.
        EndAndDuration = "EndAndDuration": "end_and_duration",
        /// A `TZID` names a zone the file does not define and the lookup does not
        /// know.
        Zone = "Zone": "zone",
        /// A time to be written is outside the years 0 to 9999.
        Year = "Year": "year",
        /// A name to be written is not letters, digits and `-`.
        Name = "Name": "name",
        /// A value to be written as it is holds a control character.
        Control = "Control": "control",
        /// An event to be written has a rule but no start, or a time it recurs
        /// at that is not of its start's kind.
        Recurrence = "Recurrence": "recurrence",
        /// The calendar has more times than are worked out, so what is known of
        /// when it is busy may not be all.
        CutShort = "CutShort": "cut_short",
    ]
);

/// Why a calendar is not read or not written: the reason, where it is and
/// the limit it passed. It holds nothing of the calendar, as a value in
/// one may be anything its author wrote.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Ical\\IcalError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct IcalError {
    reason: Reason,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl IcalError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// Where it is, in bytes from the start of the file, a byte order mark
    /// counted: the first byte of the content line that is refused. Nothing
    /// for what is about the whole file, and for a refusal to write.
    #[php(getter)]
    pub fn get_at(&self) -> Option<i64> {
        self.refusal?.place().map(|place| whole(place.offset()))
    }

    /// The line of the file it is on, counted from 1: where the content line
    /// that is refused starts. Nothing for what is about the whole file, and
    /// for a refusal to write. It is no `$line`, which an exception holds for
    /// the line of PHP it was made on.
    #[php(getter)]
    pub fn get_file_line(&self) -> Option<i64> {
        self.refusal?.line().map(whole)
    }

    /// The limit passed, for a reason that is one.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        match self.refusal?.reason() {
            Kind::TooLarge { most }
            | Kind::LineTooLong { most }
            | Kind::TooManyComponents { most }
            | Kind::TooManyProperties { most }
            | Kind::TooManyParams { most }
            | Kind::TooDeep { most } => Some(whole(most)),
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
        self.reason.into()
    }
}

impl IcalError {
    /// The crate's refusal, to be thrown, as `refused` makes it.
    pub(super) fn thrown(refusal: Error) -> PhpException {
        refused(&refusal, |reason| Self {
            reason,
            refusal: Some(refusal),
        })
    }

    /// Why each event of a calendar that is passed over cannot be read, a
    /// list of the errors that `strict` throws the first of.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the list, and a reason PHP has no case
    /// for yet, which no build of the extension's own crate makes.
    pub(super) fn listed(unread: &[Error]) -> Result<Zval, PhpException> {
        let mut list = ZendHashTable::new();
        for error in unread {
            let reason = failure::cased(error.kind())?;
            let fields = Self {
                reason,
                refusal: Some(*error),
            };
            list.push(Made::of(fields, error).object()?.into_zval(false)?)?;
        }
        list.into_zval(false).map_err(PhpException::from)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for IcalError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
