//! What an operation declines a request with that its caller reads: an
//! answer of a type on an error's status.

use lunarlight_typed::{Described, Typed};

use crate::operation::Operation;

/// What an operation answers a request with that it declines, on one status
/// of an error, `4xx`: JSON of a type, which its caller reads as it reads a
/// success.
///
/// A save that comes after another's is one: answered `409` with the text
/// that is there, which its caller shows beside the one it sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declined {
    pub(crate) status: u16,
    pub(crate) answer: String,
}

impl Declined {
    /// The status it is answered on.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// The name of the type of its body.
    #[must_use]
    pub fn answer(&self) -> &str {
        &self.answer
    }
}

impl Operation {
    /// The operation, answering `status`, a `4xx`, with a JSON body of `T`
    /// where it declines a request, beside its successes and in place of
    /// what it declined with on `status`. Each client answers with it as
    /// with a success of its own status, and not with an error.
    ///
    /// A problem on `status` is an error still: one the operation
    /// [`refuses`](Self::refuses) with, or one its key or its body is
    /// refused with. A client tells the two apart by the content type,
    /// `application/problem+json`, and not by what the body holds.
    ///
    /// ```
    /// use lunarlight_moth_contract::{Contract, Operation, Typed};
    ///
    /// struct Note;
    ///
    /// impl Typed for Note {
    ///     const NAME: &str = "Note";
    ///     const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]}"#;
    /// }
    ///
    /// // The note as it is saved, or as another saved it before.
    /// let save = Operation::put("save note", "/notes/{id}")
    ///     .body::<Note>()
    ///     .answers::<Note>(200)
    ///     .declines::<Note>(409);
    /// let contract = Contract::new().with(save)?;
    /// let declined = &contract.operations()[0].declined()[0];
    /// assert_eq!((declined.status(), declined.answer()), (409, "Note"));
    /// # Ok::<(), lunarlight_moth_contract::Error>(())
    /// ```
    #[must_use]
    pub fn declines<T: Typed + ?Sized>(self, status: u16) -> Self {
        self.declines_with(status, &Described::of::<T>())
    }

    /// The operation, declining on `status` with a JSON body of `described`,
    /// whose schema is made when the program runs, as
    /// [`declines`](Self::declines) does.
    #[must_use]
    pub fn declines_with(mut self, status: u16, described: &Described) -> Self {
        self.types.extend(described.types());
        self.declining(status, described.name().to_owned())
    }

    /// The operation, declining on `status` with the type named `answer`.
    pub(crate) fn declining(mut self, status: u16, answer: String) -> Self {
        self.declined.retain(|told| told.status != status);
        self.declined.push(Declined { status, answer });
        self.declined.sort_by_key(Declined::status);
        self
    }

    /// What it declines a request with, in the order of their statuses.
    #[must_use]
    pub fn declined(&self) -> &[Declined] {
        &self.declined
    }
}

#[cfg(test)]
mod tests;
