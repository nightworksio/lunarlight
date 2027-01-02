//! Reading a text from its first character to its last.

use std::str::Chars;

use crate::place::Starts;
use crate::{ErrorKind, Expected, MessageError, Span};

pub(crate) struct Reader<'t> {
    length: usize,
    pub(crate) rest: Chars<'t>,
    pub(crate) errors: Vec<MessageError>,
    /// Where the lines of the text start, for the place of an error.
    starts: &'t Starts,
}

impl<'t> Reader<'t> {
    pub(crate) fn new(text: &'t str, starts: &'t Starts) -> Self {
        Self {
            length: text.len(),
            rest: text.chars(),
            errors: Vec::new(),
            starts,
        }
    }

    /// Where the next character is.
    pub(crate) fn at(&self) -> usize {
        self.length.saturating_sub(self.rest.as_str().len())
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.rest.clone().next()
    }

    /// Passes over `wanted` when it is next.
    pub(crate) fn eat(&mut self, wanted: &str) -> bool {
        let after = self.rest.as_str().strip_prefix(wanted);
        if let Some(after) = after {
            self.rest = after.chars();
        }
        after.is_some()
    }

    /// The characters that are next for as long as they are `wanted`.
    pub(crate) fn take(&mut self, wanted: impl Fn(char) -> bool) -> &'t str {
        let rest = self.rest.as_str();
        let end = rest.find(|next| !wanted(next)).unwrap_or(rest.len());
        let (taken, after) = rest.split_at(end);
        self.rest = after.chars();
        taken
    }

    /// Goes on reading at the next of `marks`, or at the end.
    pub(crate) fn resume(&mut self, marks: &[&str]) {
        while !marks
            .iter()
            .any(|mark| self.rest.as_str().starts_with(mark))
        {
            if self.rest.next().is_none() {
                break;
            }
        }
    }

    pub(crate) fn since(&self, start: usize) -> Span {
        start..self.at()
    }

    /// Adds an error, unless it is the last one again: a message that ends too
    /// soon ends too soon for all that was open.
    pub(crate) fn fail(&mut self, error: MessageError) {
        if self.errors.last() != Some(&error) {
            self.errors.push(error);
        }
    }

    /// The error `reason` about the bytes `span`.
    pub(crate) fn error(&self, reason: ErrorKind, span: &Span) -> MessageError {
        MessageError::new(reason, span, self.starts)
    }

    /// The error that something else should be next.
    pub(crate) fn expected(&self, expected: Expected) -> MessageError {
        let mut after = self.rest.clone();
        after.next();
        let span = self.at()..self.length.saturating_sub(after.as_str().len());
        self.error(ErrorKind::Syntax { expected }, &span)
    }

    /// Passes over `wanted`, which must be next.
    pub(crate) fn need(&mut self, wanted: &str, expected: Expected) -> Result<(), MessageError> {
        if self.eat(wanted) {
            return Ok(());
        }
        Err(self.expected(expected))
    }

    /// `read`, unless something was wrong.
    pub(crate) fn finish<T>(self, read: T) -> Result<T, Vec<MessageError>> {
        if self.errors.is_empty() {
            Ok(read)
        } else {
            Err(self.errors)
        }
    }
}
