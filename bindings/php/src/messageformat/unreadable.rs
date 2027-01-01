//! `Lunarlight\MessageFormat\Unreadable`: a message, or a `Plural-Forms`
//! header, that cannot be read, with every error of it.

use std::ops::Range;

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_messageformat::{MessageError, PluralFormsError, PseudoError};
use lunarlight_said::Says as _;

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
    errors: Vec<Placed>,
    /// The crate's error the refusal is explained with, where there is one.
    refusal: Option<Refusal>,
}

/// An error's kind, the line its first byte is on, and its place.
type Placed = (&'static str, usize, Range<usize>);

/// The crate's error a message or a header could not be read for.
enum Refusal {
    /// The first error of a message.
    Message(MessageError),
    /// The one error of a header: reading stops at it.
    Forms(PluralFormsError),
    /// A message that is not written as a pseudo-localised one, as it
    /// cannot be read.
    Pseudo(PseudoError),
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
        for (kind, line, span) in &self.errors {
            errors.push(super::place(kind, *line, span)?)?;
        }
        errors.into_zval(false).map_err(PhpException::from)
    }

    /// The kind of the first error, in `snake_case`: the name it has in
    /// every language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.errors
            .first()
            .map(|(kind, ..)| *kind)
            .unwrap_or_default()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unreadable {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        let explained = self.refusal.as_ref().map(|refusal| match refusal {
            Refusal::Message(error) => explained(error, code),
            Refusal::Forms(error) => explained(error, code),
            Refusal::Pseudo(error) => explained(error, code),
        });
        // A message with no error to name was refused for none, and PHP
        // makes no `Unreadable` with no constructor of a final class.
        explained
            .ok_or(("the engine explained nothing", "the error is no engine's"))
            .map_err(unmet)
    }
}

/// Each of `errors`, by its kind, its line and its place.
fn placed(errors: &[MessageError]) -> Vec<Placed> {
    let errors = errors.iter();
    errors
        .map(|error| (error.kind(), error.place().line(), error.span()))
        .collect()
}

impl Unreadable {
    /// The `Unreadable` of a message that has `errors`, which names the
    /// first, to be thrown.
    pub(super) fn message(errors: Vec<MessageError>) -> PhpException {
        let placed = placed(&errors);
        let first = errors.into_iter().next();
        let message = first.as_ref().map(ToString::to_string).unwrap_or_default();
        let said = first.as_ref().map(|first| first.said().into_owned());
        let fields = Self {
            errors: placed,
            refusal: first.map(Refusal::Message),
        };
        Made {
            said,
            ..Made::new(fields, message)
        }
        .thrown()
    }

    /// The `Unreadable` of a header that cannot be read, with its one
    /// error, to be thrown.
    pub(super) fn forms(error: PluralFormsError) -> PhpException {
        let errors = vec![(error.kind(), error.place().line(), error.span())];
        let message = error.to_string();
        let said = error.said().into_owned();
        let fields = Self {
            errors,
            refusal: Some(Refusal::Forms(error)),
        };
        Made {
            said: Some(said),
            ..Made::new(fields, message)
        }
        .thrown()
    }

    /// The `Unreadable` of a message that is not written as a
    /// pseudo-localised one as it cannot be read, with every error, to be
    /// thrown.
    pub(super) fn pseudo(error: PseudoError) -> PhpException {
        let message = error.to_string();
        let said = error.said().into_owned();
        let fields = Self {
            errors: placed(error.errors()),
            refusal: Some(Refusal::Pseudo(error)),
        };
        Made {
            said: Some(said),
            ..Made::new(fields, message)
        }
        .thrown()
    }
}
