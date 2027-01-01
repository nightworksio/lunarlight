//! Attempts to connect raced as RFC 8305 races them, so a host's address
//! that does not answer costs a head start and not the whole wait.
//!
//! A host often stands for an IPv6 address and an IPv4 one, and a network
//! that routes one family nowhere leaves a connection to it waiting until
//! the time a connection may take is over. Tried one after the other, such
//! an address would take that time from the next. So the families take
//! turns, the first answered first; each attempt gets a head start before
//! the next begins beside it, and the next begins at once where it fails;
//! the first to connect is taken and the rest are dropped.

use std::future::{Future, poll_fn};
use std::io;
use std::net::SocketAddr;
use std::task::Poll;
use std::time::Duration;

/// How long an attempt leads before the next begins beside it: RFC 8305
/// §5's recommended Connection Attempt Delay.
pub(crate) const HEAD_START: Duration = Duration::from_millis(250);

/// One attempt to connect, boxed as every port's future is.
pub(crate) type Attempt<'a, T> = lunarlight_port::Boxed<'a, io::Result<T>>;

/// What the first of `attempts` to connect connected, or why the last to
/// fail failed where none connects.
///
/// Each attempt begins `head_start` after the one before it, or as soon as
/// every one begun has failed; the first to connect is answered, and the
/// others are dropped, which gives them up.
pub(crate) async fn raced<T>(attempts: Vec<Attempt<'_, T>>, head_start: Duration) -> io::Result<T> {
    let mut waiting = attempts.into_iter();
    let mut running: Vec<Attempt<'_, T>> = Vec::new();
    let mut last = None;
    let mut failed = false;
    let mut lead = Box::pin(tokio::time::sleep(head_start));
    poll_fn(move |context| {
        // The next attempt begins where none runs, where one failed since
        // the last poll, or where the one begun last has had its head start.
        if waiting.as_slice().is_empty() {
            if running.is_empty() {
                let nowhere = || io::Error::other("there is nowhere to connect to");
                return Poll::Ready(Err(last.take().unwrap_or_else(nowhere)));
            }
        } else if running.is_empty() || failed || lead.as_mut().poll(context).is_ready() {
            running.extend(waiting.next());
            let now = tokio::time::Instant::now();
            // A head start past what the clock counts is none.
            lead.as_mut()
                .reset(now.checked_add(head_start).unwrap_or(now));
        }
        failed = false;
        let mut pending = Vec::with_capacity(running.len());
        for mut attempt in running.drain(..) {
            match attempt.as_mut().poll(context) {
                Poll::Ready(Ok(connected)) => return Poll::Ready(Ok(connected)),
                Poll::Ready(Err(error)) => {
                    last = Some(error);
                    failed = true;
                }
                Poll::Pending => pending.push(attempt),
            }
        }
        running = pending;
        // An attempt that runs wakes this as it goes, and the head start
        // where another waits to begin. A failure is acted on at once.
        if failed || (!waiting.as_slice().is_empty() && lead.as_mut().poll(context).is_ready()) {
            context.waker().wake_by_ref();
        }
        Poll::Pending
    })
    .await
}

/// `addresses` in the order RFC 8305 §4 tries them: the two families
/// taking turns, the family of the first address first, and each family's
/// addresses in the order they came.
pub(crate) fn interleaved(addresses: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let first_is_v6 = addresses.first().is_some_and(SocketAddr::is_ipv6);
    let (first, second): (Vec<_>, Vec<_>) = addresses
        .into_iter()
        .partition(|address| address.is_ipv6() == first_is_v6);
    let turns = first.len().max(second.len());
    (0..turns)
        .flat_map(|turn| [first.get(turn), second.get(turn)])
        .flatten()
        .copied()
        .collect()
}

#[cfg(test)]
mod tests;
