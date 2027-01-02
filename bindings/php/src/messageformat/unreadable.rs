//! `Lunarlight\MessageFormat\Unreadable`: a message, or a `Plural-Forms`
//! header, that cannot be read, with every error of it.

use std::ops::Range;

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_messageformat::{MessageError, PluralFormsError, PseudoError};
use lunarlight_said::{Said, Says as _};

use crate::entries::invalid_argument_exception;
#[cfg(feature = "problem")]
use crate::failure::unmet;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};

/// A message that cannot be read. Its message names the first error, and
/// its `errors` every one. Only the extension makes one.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\MessageFormat\\Unreadable")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct Unreadable {
    /// Why it was refused, or nothing where PHP made the exception with no
    /// constructor, which PHP never does of a final class of an extension.
    refusal: Option<Refusal>,
}

/// An error's kind, the line its first byte is on, and its place.
type Placed = (&'static str, usize, Range<usize>);

/// The crate's error a message or a header could not be read for.
enum Refusal {
    /// The errors of a message.
    Message(Vec<MessageError>),
    /// The one error of a header: reading stops at it.
    Forms(PluralFormsError),
    /// A message that is not written as a pseudo-localised one, as it
    /// cannot be read.
    Pseudo(PseudoError),
}

impl Refusal {
    /// Every error of it, by its kind, its line and its place.
    fn placed(&self) -> Vec<Placed> {
        let errors = match self {
            Self::Message(errors) => errors.as_slice(),
            Self::Forms(error) => {
                return vec![(error.kind(), error.place().line(), error.span())];
            }
            Self::Pseudo(error) => error.errors(),
        };
        let errors = errors.iter();
        errors
            .map(|error| (error.kind(), error.place().line(), error.span()))
            .collect()
    }
}

#[php_impl]
impl Unreadable {
    /// Every error, each `['kind' => …, 'line' => …, 'start' => …, 'end' =>
    /// …]`, its place the first byte of the message in UTF-8, the line that
    /// byte is on, from 1, and the byte after the last.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    #[php(getter)]
    pub fn get_errors(&self) -> Result<Zval, PhpException> {
        let mut errors = ZendHashTable::new();
        for (kind, line, span) in self.placed() {
            errors.push(super::place(kind, line, &span)?)?;
        }
        errors.into_zval(false).map_err(PhpException::from)
    }

    /// The kind of the first error, in `snake_case`: the name it has in
    /// every language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        let first = self.placed().into_iter().next();
        first.map(|(kind, ..)| kind).unwrap_or_default()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unreadable {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        let explained = self.refusal.as_ref().and_then(|refusal| match refusal {
            Refusal::Message(errors) => errors.first().map(|error| explained(error, code)),
            Refusal::Forms(error) => Some(explained(error, code)),
            Refusal::Pseudo(error) => Some(explained(error, code)),
        });
        // A message with no error to name was refused for none, and PHP
        // makes no `Unreadable` with no constructor of a final class.
        explained
            .ok_or(("the engine explained nothing", "the error is no engine's"))
            .map_err(unmet)
    }
}

impl Unreadable {
    /// Every error of it, by its kind, its line and its place.
    fn placed(&self) -> Vec<Placed> {
        self.refusal.as_ref().map_or_else(Vec::new, Refusal::placed)
    }

    /// The `Unreadable` of `refusal`, in the words of its first error,
    /// `message` and `said`, to be thrown.
    fn saying(refusal: Refusal, message: String, said: Option<Said<'static>>) -> PhpException {
        let fields = Self {
            refusal: Some(refusal),
        };
        Made {
            said,
            ..Made::new(fields, message)
        }
        .thrown()
    }

    /// The `Unreadable` of a message that has `errors`, which names the
    /// first, to be thrown.
    pub(super) fn message(errors: Vec<MessageError>) -> PhpException {
        let first = errors.first();
        let message = first.map(ToString::to_string).unwrap_or_default();
        let said = first.map(|first| first.said().into_owned());
        Self::saying(Refusal::Message(errors), message, said)
    }

    /// The `Unreadable` of a header that cannot be read, with its one
    /// error, to be thrown.
    pub(super) fn forms(error: PluralFormsError) -> PhpException {
        let (message, said) = (error.to_string(), error.said().into_owned());
        Self::saying(Refusal::Forms(error), message, Some(said))
    }

    /// The `Unreadable` of a message that is not written as a
    /// pseudo-localised one as it cannot be read, with every error, to be
    /// thrown.
    pub(super) fn pseudo(error: PseudoError) -> PhpException {
        let (message, said) = (error.to_string(), error.said().into_owned());
        Self::saying(Refusal::Pseudo(error), message, Some(said))
    }
}
