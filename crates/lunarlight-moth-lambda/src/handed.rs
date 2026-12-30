//! What a request is handed to the application with on Lambda: its body,
//! there whole in the event, and the timer that cuts the work its handler
//! leaves.

use std::future::Future;
use std::task::{Context, Poll};
use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_moth::handover::HostBody;
use lunarlight_moth::{BodySource, Taken, Unread};

/// A request's body as Lambda's event holds it: whole, and never late.
pub(crate) struct Whole(pub(crate) Vec<u8>);

impl HostBody for Whole {
    type Pieces = Once;

    fn whole(self, mut taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send {
        taken.took(&self.0);
        std::future::ready(Ok(taken.into_body()))
    }

    fn pieces(self) -> Once {
        Once(Some(self.0))
    }
}

/// A body handed over as the one piece it is. The function streams no
/// body, so an application that reads one piece by piece does not start,
/// and this is for the type alone.
pub(crate) struct Once(Option<Vec<u8>>);

impl BodySource for Once {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        Poll::Ready(self.0.take().map(Ok))
    }
}

/// A wait on tokio's timer, which the function's one thread drives: what
/// cuts the work a handler left at its deadline, as the function waits
/// for that work before it asks for the next invocation.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Waited;

impl Timer for Waited {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        tokio::time::sleep(duration)
    }
}

#[cfg(test)]
mod tests;
