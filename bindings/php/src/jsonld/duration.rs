//! `Lunarlight\JsonLd\Duration`, an ISO 8601 duration read and written as
//! the crate reads and writes it, and `DurationError` with its
//! `DurationReason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::entries::runtime_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};

/// Why a text is not read as a duration, by the name each has in every
/// language. An object PHP makes with no constructor holds the first,
/// which PHP never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\JsonLd\\DurationReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DurationReason {
    /// The text is not written as ISO 8601 writes a duration.
    #[default]
    #[php(value = "syntax")]
    Syntax,
    /// The duration counts years or months, which have no one length.
    #[php(value = "calendar")]
    Calendar,
    /// The duration is longer than `Duration::MOST_SECONDS`.
    #[php(value = "too_long")]
    TooLong,
}

/// Why a text is not read as a duration. It holds nothing of the text.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\JsonLd\\DurationError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct DurationError {
    reason: DurationReason,
    refusal: lunarlight_jsonld::DurationError,
}

/// A text not written as a duration, which PHP never makes of a final
/// class of an extension with no constructor.
impl Default for DurationError {
    fn default() -> Self {
        Self {
            reason: DurationReason::default(),
            refusal: lunarlight_jsonld::DurationError::Syntax,
        }
    }
}

#[php_impl]
impl DurationError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> DurationReason {
        self.reason
    }

    /// What is wrong.
    pub fn reason(&self) -> DurationReason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl DurationError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    fn thrown(error: lunarlight_jsonld::DurationError) -> PhpException {
        let unknown = error.kind();
        let made = DurationReason::try_from(error.kind()).ok().map(|reason| {
            let fields = Self {
                reason,
                refusal: error,
            };
            Made::of(fields, &error)
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for DurationError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}

/// A length of time, as an ISO 8601 duration counts it: whole seconds and
/// the nanoseconds past them. A recipe's cooking time and an episode's
/// length are written so.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Duration")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone, Copy)]
pub struct Duration(std::time::Duration);

#[php_impl]
impl Duration {
    /// The longest duration read, in seconds: the most an integer of PHP
    /// holds, so that every language holds it whole.
    const MOST_SECONDS: i64 = 9_223_372_036_854_775_807;

    /// `seconds` and `nanoseconds` past them, or none.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `seconds` is below 0, or `nanoseconds` is not
    /// from 0 to 999 999 999.
    pub fn __construct(seconds: i64, nanoseconds: Option<i64>) -> Result<Self, PhpException> {
        let counted = u64::try_from(seconds).ok();
        let seconds = counted.ok_or(seconds).map_err(seconds_below)?;
        let nanoseconds = nanoseconds.unwrap_or(0);
        let counted = u32::try_from(nanoseconds)
            .ok()
            .filter(|nanoseconds| *nanoseconds < 1_000_000_000);
        let nanoseconds = counted.ok_or(nanoseconds).map_err(nanoseconds_past)?;
        Ok(Self(std::time::Duration::new(seconds, nanoseconds)))
    }

    /// The length of time the ISO 8601 duration `text` says: `P`, then any
    /// of years, months, weeks and days in that order, then `T` and any of
    /// hours, minutes and seconds in that order, each a number and its
    /// letter, in either case. The last part may have a fraction, after
    /// `.` or `,`, read exactly, a part of a nanosecond taken as a whole
    /// one. A week is 7 days and a day 24 hours.
    ///
    /// # Errors
    ///
    /// A `DurationError` of `DurationReason::Syntax` for a text not written
    /// so, `DurationReason::Calendar` for years or months that are not
    /// zero, and `DurationReason::TooLong` for a duration longer than
    /// `MOST_SECONDS`. No trace shows `text`, which may be anything a
    /// caller was handed.
    #[php(sensitive(text))]
    pub fn read(text: &str) -> Result<Self, PhpException> {
        lunarlight_jsonld::read_duration(text)
            .map(Self)
            .map_err(DurationError::thrown)
    }

    /// Its whole seconds.
    #[php(getter)]
    pub fn get_seconds(&self) -> i64 {
        // A duration is made of an integer of PHP's, or read within one.
        i64::try_from(self.0.as_secs()).unwrap_or(i64::MAX)
    }

    /// The nanoseconds past its whole seconds.
    #[php(getter)]
    pub fn get_nanoseconds(&self) -> i64 {
        i64::from(self.0.subsec_nanos())
    }

    /// It, written as an ISO 8601 duration of hours, minutes and seconds:
    /// `PT1H2M3S`, the parts that are zero left out, a fraction of a second
    /// written to the nanosecond without the zeros it ends in, and `PT0S`
    /// for no time at all. Hours are not gathered into days.
    pub fn write(&self) -> String {
        lunarlight_jsonld::write_duration(self.0)
    }
}

/// The `ValueError` of `seconds` below 0. It is cold and passed by its
/// name, so seconds that are a count make nothing of it.
#[cold]
pub(crate) fn seconds_below(seconds: i64) -> PhpException {
    failure::value_error(format!("seconds are a count from 0, not {seconds}"))
}

/// The `ValueError` of `nanoseconds` that are not from 0 to 999 999 999.
/// It is cold and passed by its name, as `seconds_below` is.
#[cold]
pub(crate) fn nanoseconds_past(nanoseconds: i64) -> PhpException {
    failure::value_error(format!(
        "nanoseconds past a second are from 0 to 999999999, not {nanoseconds}"
    ))
}
