//! A conversation with a forge as values: each request it needs sent, and
//! what it makes of each answer.

use lunarlight_http::{Http, Request, Response};

use crate::error::Error;

/// What a flow asks for after an answer: another request sent, or nothing
/// more, with what it found.
#[derive(Debug)]
pub enum Step<T> {
    /// Send this request, and hand its answer to the flow.
    Send(Request),
    /// The flow is done, and this is what it found.
    Done(T),
}

/// A conversation with a forge, held as values: it asks for each request to
/// be sent, and reads each answer, and sends nothing itself.
///
/// So it runs on any client and in any runtime, a recorded one included:
/// [`run`] sends each request through an [`Http`], and a caller that sends
/// in its own way calls [`start`](Self::start) and then
/// [`answer`](Self::answer) with each response until it is done.
///
/// Every request a flow asks for goes to the API it was made for, and
/// carries the token that API was given. The client is expected not to
/// follow a redirect elsewhere with it, as `egress` does not.
pub trait Flow {
    /// What the flow finds.
    type Output;

    /// The first request to send.
    fn start(&mut self) -> Request;

    /// What follows `response`, the answer to the last request the flow
    /// asked for.
    ///
    /// # Errors
    ///
    /// As the flow says: where the forge refuses, or answers what the flow
    /// cannot read.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error>;
}

/// What `flow` finds, each request it asks for sent through `http`.
///
/// # Errors
///
/// As the flow fails, and [`Kind::Unanswered`](crate::Kind::Unanswered)
/// where nothing answered a request.
pub async fn run<F, H>(mut flow: F, http: &H) -> Result<F::Output, Error>
where
    F: Flow,
    H: Http + ?Sized,
{
    let mut request = flow.start();
    loop {
        let response = http.send(request).await.map_err(Error::unanswered)?;
        match flow.answer(response)? {
            Step::Send(next) => request = next,
            Step::Done(found) => return Ok(found),
        }
    }
}
