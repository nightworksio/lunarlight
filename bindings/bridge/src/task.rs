//! The question loop: how an engine asks the host across a boundary that
//! cannot call back.
//!
//! An operation that may ask answers a [`Step`]. A [`Step::Asks`] holds the
//! [`Task`], which keeps where the operation stands while the host finds
//! its answer, and [`Task::answer`] takes it on to the next step. The
//! operation stands still in one of two ways, and the host sees the same
//! loop for both:
//!
//! - suspended, for a port whose engine call is a future: the engine's
//!   future is polled once each step, and the port's future stands still,
//!   its question on a desk, until the host's answer is put there;
//! - replayed, for a port whose engine call is not a future and whose
//!   operation has nothing to undo: the operation runs from the start each
//!   step with every answer given so far, and the first question with none
//!   is asked.

#[cfg(feature = "messageformat")]
mod replayed;
#[cfg(any(feature = "cassette", feature = "egress", feature = "webhook"))]
mod suspended;

use serde::Deserialize;
use serde_json::Value;

use crate::failure::{Failure, read};

/// What an operation that may ask the host comes to at each step.
pub enum Step<T> {
    /// It is done, with its answer or its failure.
    Done(Result<T, Failure>),
    /// It asks the host, and goes on when the task is answered.
    Asks(Task<T>),
}

impl<T: 'static> Step<T> {
    /// The same operation, its answer turned by `turn` once it is done: for
    /// a binding that hands each answer over in one form of its own, as
    /// the C ABI hands every task's answer over as JSON. A task carries its
    /// own operation on, so the task of a step turned so is answered as
    /// any other is.
    #[must_use]
    pub fn map<U: 'static>(self, turn: fn(T) -> U) -> Step<U> {
        match self {
            Self::Done(done) => Step::Done(done.map(turn)),
            Self::Asks(Task { machine, question }) => Step::Asks(Task {
                machine: Box::new(Mapped { machine, turn }),
                question,
            }),
        }
    }
}

/// An operation whose answer is turned into another once it is done.
struct Mapped<T, U> {
    machine: Box<dyn Machine<T>>,
    turn: fn(T) -> U,
}

impl<T, U> Machine<U> for Mapped<T, U> {
    fn go(&mut self, answer: Option<Answer>) -> Ran<U> {
        match self.machine.go(answer) {
            Ran::Done(done) => Ran::Done(done.map(self.turn)),
            Ran::Asks(question) => Ran::Asks(question),
        }
    }
}

/// An operation that waits for the host to answer its question.
///
/// A host asks [`Task::question`] of the port it names, and hands the
/// answer to [`Task::answer`]. A task that is dropped unanswered ends where
/// it stands: nothing it did before the question is undone, and nothing
/// after it happens.
pub struct Task<T> {
    machine: Box<dyn Machine<T>>,
    question: String,
}

impl<T> Task<T> {
    /// What it asks, as JSON: `{ "port", "call", … }`, the port, the call
    /// of it, and what the call is given by name, as the module that asks
    /// writes it.
    #[must_use]
    pub fn question(&self) -> &str {
        &self.question
    }

    /// The next step, once the question is answered with `answer`:
    /// `{ "ok": <what the port answers> }`, or `{ "error": "<kind>" }` where
    /// the port refused or failed, as the module that asks names its kinds.
    /// A kind is written as the vectors write one, in lower-case letters,
    /// digits and `_`, so no words of another system cross with it. An
    /// answer of another shape ends the operation with a failure of kind
    /// `request`, which quotes nothing of it.
    #[must_use]
    pub fn answer(self, answer: &str) -> Step<T> {
        match read::<Answer>(answer) {
            Ok(Answer::Error(kind)) if !named(&kind) => Step::Done(Err(Failure::new(
                Failure::REQUEST,
                "an error is answered with its kind, in lower-case letters, digits and `_`",
            ))),
            Ok(answer) => step(self.machine, Some(answer)),
            Err(failure) => Step::Done(Err(failure)),
        }
    }
}

/// Whether `kind` is written as a kind is: lower-case letters, digits and
/// `_`, and something of them.
fn named(kind: &str) -> bool {
    !kind.is_empty()
        && kind
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// What a host answers a question with.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(crate) enum Answer {
    /// What the port answered.
    Ok(Value),
    /// That the port refused or failed, by its kind.
    Error(String),
}

/// What one run of an operation comes to.
pub(crate) enum Ran<T> {
    /// It is done.
    Done(Result<T, Failure>),
    /// It asks this question.
    Asks(String),
}

/// How an operation goes on once its question is answered.
trait Machine<T>: Send {
    /// Goes on, with the answer to the question it asked last where it
    /// asked one.
    fn go(&mut self, answer: Option<Answer>) -> Ran<T>;
}

/// The step `machine` comes to, given `answer`.
fn step<T>(mut machine: Box<dyn Machine<T>>, answer: Option<Answer>) -> Step<T> {
    match machine.go(answer) {
        Ran::Done(done) => Step::Done(done),
        Ran::Asks(question) => Step::Asks(Task { machine, question }),
    }
}

#[cfg(feature = "messageformat")]
pub(crate) use replayed::{Answers, replayed};
#[cfg(any(feature = "cassette", feature = "egress", feature = "webhook"))]
pub(crate) use suspended::{Declined, Desk, suspended};
