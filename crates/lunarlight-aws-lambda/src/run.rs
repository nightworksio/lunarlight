//! The loop: ask for an invocation, answer it, and ask again.

use lunarlight_http::Http;

use crate::error::RunError;
use crate::failure::Failure;
use crate::function::Function;
use crate::runtime::{Given, Next, Runtime};

/// Takes invocations from `runtime` through `http`, and answers each with
/// what `function` says, until the runtime API is gone or broken.
///
/// It answers why it stopped; a program then ends, and Lambda starts
/// another process for the next invocation. Every turn is a [`step`].
pub async fn run<H: Http, F: Function>(runtime: &Runtime, http: &H, function: &F) -> RunError {
    loop {
        if let Err(stopped) = step(runtime, http, function).await {
            return stopped;
        }
    }
}

/// Asks `runtime` for one invocation through `http`, and answers it with
/// what `function` says: for a program that does something of its own
/// between two invocations, which [`run`] does not.
///
/// An invocation that could not be read is answered with the failure that
/// says why, and a wait that ended with nothing asks nothing more. An
/// answer the runtime API refuses, too large say, is followed by a failure
/// that says so, as the invocation is still to be answered. An answer or
/// a failure that could not be given is let go: the next request for an
/// invocation says whether the runtime API is gone.
///
/// # Errors
///
/// [`RunError`], where the runtime API cannot be reached, answers with an
/// error of its own, or hands over an invocation without an id.
pub async fn step<H: Http, F: Function>(
    runtime: &Runtime,
    http: &H,
    function: &F,
) -> Result<(), RunError> {
    let (id, answered) = match runtime.invoked(http.send(runtime.next()).await) {
        Next::Invoked(invocation) => {
            let id = invocation.context().id().clone();
            (id, function.invoked(invocation).await)
        }
        Next::Unanswerable(id, failure) => (id, Err(failure)),
        Next::Again => return Ok(()),
        Next::Stop(stopped) => return Err(stopped),
    };
    let failure = match answered {
        Ok(answer) => match Given::of(http.send(runtime.answer(&id, &answer)).await)? {
            Given::Refused(status) => Failure::refused(status),
            Given::Accepted | Given::Lost(_) => return Ok(()),
        },
        Err(failure) => failure,
    };
    Given::of(http.send(runtime.failure(&id, &failure)).await).map(drop)
}

/// Tells the runtime API through `http` that the function could not start,
/// for `failure`: a configuration that cannot be read, say. The program
/// then ends, without asking for an invocation.
///
/// # Errors
///
/// [`RunError`], where the runtime API answers with an error of its own.
pub async fn unstarted<H: Http>(
    runtime: &Runtime,
    http: &H,
    failure: &Failure,
) -> Result<Given, RunError> {
    Given::of(http.send(runtime.init_failure(failure)).await)
}

#[cfg(test)]
mod tests;
