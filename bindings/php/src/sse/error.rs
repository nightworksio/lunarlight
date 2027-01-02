//! `Lunarlight\Sse\SseError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_sse::Error;

use crate::entries::runtime_exception;
use crate::failure;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};

/// Why a stream was not read on, or an event not written, by the name each
/// has in every language. An object PHP makes with no constructor holds
/// the first, which PHP never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Sse\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// A line of the stream is longer than the limit, its end not counted.
    #[default]
    #[php(value = "line_too_long")]
    LineTooLong,
    /// An event's data, its lines joined, is longer than the limit.
    #[php(value = "event_too_large")]
    EventTooLarge,
    /// The line being read and the event being gathered hold more than the
    /// limit between them.
    #[php(value = "held_too_much")]
    HeldTooMuch,
    /// An id holds a line break, which would end its line and start
    /// another field.
    #[php(value = "id_breaks_line")]
    IdBreaksLine,
    /// An id holds NUL, which a reader ignores the whole id for.
    #[php(value = "id_holds_null")]
    IdHoldsNull,
    /// An id to resume from cannot be sent back in a `Last-Event-ID`
    /// header: it holds a control character, a space or a tab at either
    /// end, or a character past ASCII.
    #[php(value = "id_unsendable")]
    IdUnsendable,
    /// An event name holds a line break, which would end its line and start
    /// another field.
    #[php(value = "name_breaks_line")]
    NameBreaksLine,
    /// A `retry` is longer than a reader takes.
    #[php(value = "retry_too_long")]
    RetryTooLong,
}

/// Why a stream was not read on, or an event not written: the reason, and
/// the limit a stream passed. It holds nothing of the stream or the event,
/// so it may be printed.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Sse\\SseError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct SseError {
    reason: Reason,
    limit: Option<usize>,
}

#[php_impl]
impl SseError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The limit the stream passed, in bytes: for `Reason::LineTooLong`,
    /// `Reason::EventTooLarge` and `Reason::HeldTooMuch` alone.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        self.limit.map(whole)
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

impl SseError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    pub(crate) fn thrown(error: Error) -> PhpException {
        let unknown = error.kind();
        let limit = match error {
            Error::LineTooLong { most: limit }
            | Error::EventTooLarge { most: limit }
            | Error::HeldTooMuch { most: limit } => Some(limit),
            _ => None,
        };
        let made = Reason::try_from(error.kind()).ok().map(|reason| {
            let fields = Self { reason, limit };
            Made::of(fields, &error)
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

#[cfg(feature = "problem")]
impl SseError {
    /// The crate's refusal this is, made again from its reason and its
    /// limit, which are all it holds.
    const fn error(&self) -> Error {
        let limit = match self.limit {
            Some(limit) => limit,
            None => 0,
        };
        match self.reason {
            Reason::LineTooLong => Error::LineTooLong { most: limit },
            Reason::EventTooLarge => Error::EventTooLarge { most: limit },
            Reason::HeldTooMuch => Error::HeldTooMuch { most: limit },
            Reason::IdBreaksLine => Error::IdBreaksLine,
            Reason::IdHoldsNull => Error::IdHoldsNull,
            Reason::IdUnsendable => Error::IdUnsendable,
            Reason::NameBreaksLine => Error::NameBreaksLine,
            Reason::RetryTooLong => Error::RetryTooLong,
        }
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for SseError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.error(), code))
    }
}
