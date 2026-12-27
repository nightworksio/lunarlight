//! A flow asked only where what it reads changed since the caller read it.

use lunarlight_http::{Flow, Request, Response, Step};

use crate::error::Error;
use crate::release::Answered;

/// What a [`Conditional`] flow found: that what the caller holds is what the
/// registry holds, or its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Revisited<T> {
    /// Nothing changed since the validators the request carried: the
    /// registry answered `304 Not Modified` to them.
    Unchanged,
    /// What the registry answered.
    Answered(Answered<T>),
}

/// The flow of [`Versions::conditional`](crate::Versions::conditional) or
/// [`Namespace::conditional`](crate::Namespace::conditional): the flow it was
/// made of, asking the registry only for what changed since the validators it
/// was given.
///
/// That nothing changed is an answer of this flow alone, as only it holds
/// anything. Where its request carries no validator, as where it was given none
/// or the registry lists page by page, a `304` is refused as any other status
/// that answers nothing is: the registry then said that nothing changed since
/// nothing, and whoever took it for an answer would hold an empty one.
#[derive(Debug, Clone)]
pub struct Conditional<F> {
    flow: F,
}

impl<F> Conditional<F> {
    pub(crate) const fn new(flow: F) -> Self {
        Self { flow }
    }
}

/// A flow that may carry validators.
pub trait Held {
    /// Whether `response` says that nothing changed since the validators the
    /// request it answers carried.
    fn unchanged(&self, response: &Response) -> bool;
}

impl<F, T> Flow for Conditional<F>
where
    F: Held + Flow<Output = Answered<T>, Error = Error>,
{
    type Output = Revisited<T>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.flow.start()
    }

    /// # Errors
    ///
    /// As those of the flow it was made of.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if self.flow.unchanged(&response) {
            return Ok(Step::Done(Revisited::Unchanged));
        }
        Ok(match self.flow.answer(response)? {
            Step::Send(request) => Step::Send(request),
            Step::Done(answered) => Step::Done(Revisited::Answered(answered)),
        })
    }
}
