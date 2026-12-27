//! The queues a process keeps itself, polled from a timer.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_moth::Level;
use lunarlight_port::{Raced, first};
use lunarlight_queue::{Backlog, Queues};

use crate::notes::Notes;
use crate::task::isolated;

/// Polls `queue` for the messages of every queue of `queues` until `stop`
/// is done, waiting `pause` on `timer` after a poll that found fewer
/// messages than a batch holds, and none after one that found a whole
/// batch, as more are due.
///
/// A poll is not cut by `stop`: the messages it claimed are handled and
/// settled, and no other poll begins. A poll that fails, its store gone
/// for a while, is noted and tried again after the pause; one whose
/// consumer panicked is noted, and the message it held is due again once
/// its claim is over, its try counted, as one whose consumer stopped is.
pub(crate) async fn poll<B, T>(
    queue: Arc<B>,
    queues: Arc<Queues>,
    timer: &T,
    pause: Duration,
    stop: impl Future<Output = ()>,
    notes: &Notes,
) where
    B: Backlog + Send + ?Sized + 'static,
    T: Timer,
{
    let mut stop = pin!(stop);
    loop {
        let (queue, queues) = (Arc::clone(&queue), Arc::clone(&queues));
        let wait = match isolated(async move { queue.poll(&queues).await }).await {
            Some(Ok(polled)) => {
                if polled.lost > 0 {
                    notes.write(
                        Level::Warning,
                        &format!(
                            "messages claimed again before their verdict was written: {}; a message is claimed for less time than it is handled in",
                            polled.lost
                        ),
                    );
                }
                if polled.more { Duration::ZERO } else { pause }
            }
            Some(Err(error)) => {
                notes.write(
                    Level::Error,
                    &format!("the queues could not be polled: {error}"),
                );
                pause
            }
            None => {
                notes.write(Level::Error, "a poll of the queues stopped with a panic");
                pause
            }
        };
        if let Raced::One(()) = first(stop.as_mut(), timer.sleep(wait)).await {
            return;
        }
    }
}

#[cfg(test)]
#[cfg(feature = "host")]
mod tests;
