//! Two connections copied each to the other, until both have ended or
//! neither has moved a byte for a time.

use std::future::{Future, poll_fn};
use std::io;
use std::num::NonZeroUsize;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::Poll;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, split};
use tokio::time::{Instant, sleep};
use zeroize::Zeroizing;

/// How many bytes are held of each direction at a time.
const HELD: usize = 16_384;

/// How many bytes of a tunnel were handed on, counted as they are, so that
/// they are known however the tunnel ends.
#[derive(Default)]
pub(super) struct Moved {
    sent: AtomicU64,
    received: AtomicU64,
}

impl Moved {
    /// How many the host was sent.
    pub(super) fn sent(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }

    /// How many the client was sent.
    pub(super) fn received(&self) -> u64 {
        self.received.load(Ordering::Relaxed)
    }

    /// How many, either way.
    fn all(&self) -> u64 {
        self.sent().wrapping_add(self.received())
    }
}

/// Why two connections are copied no more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stopped {
    /// Both ended.
    Ended,
    /// No byte moved either way for the time that is given to that.
    Quiet,
    /// They were open for as long as they may be.
    Over,
    /// One of them broke off.
    Broken,
}

/// One direction of a tunnel, under way.
type Way<'w> = Pin<&'w mut (dyn Future<Output = io::Result<()>> + Send + 'w)>;

/// Copies `client` and `host` each to the other, counted in `moved`, until
/// both have ended, one breaks off, or no byte has moved for `quiet`. What
/// was read `ahead` of the client, before the tunnel was open, goes to the
/// host first.
///
/// Where one ends, the other is told so, and what it still says is copied.
pub(super) async fn copied<C, H>(
    client: C,
    ahead: Zeroizing<Vec<u8>>,
    host: H,
    moved: &Moved,
    quiet: Duration,
) -> Stopped
where
    C: AsyncRead + AsyncWrite + Send,
    H: AsyncRead + AsyncWrite + Send,
{
    let (of_client, to_client) = split(client);
    let (of_host, to_host) = split(host);
    let mut there = pin!(handed_on(of_client, ahead, to_host, &moved.sent));
    let mut back = pin!(handed_on(
        of_host,
        Zeroizing::default(),
        to_client,
        &moved.received
    ));
    let mut ways: [Option<Way<'_>>; 2] = [Some(there.as_mut()), Some(back.as_mut())];
    let mut still = pin!(sleep(quiet));
    let mut seen = 0;
    poll_fn(|context| {
        for way in &mut ways {
            let Some(open) = way else {
                continue;
            };
            match open.as_mut().poll(context) {
                Poll::Ready(Ok(())) => *way = None,
                Poll::Ready(Err(_)) => return Poll::Ready(Stopped::Broken),
                Poll::Pending => {}
            }
        }
        if ways.iter().all(Option::is_none) {
            return Poll::Ready(Stopped::Ended);
        }
        let all = moved.all();
        if all != seen {
            seen = all;
            // A time too long for the clock to reach never comes, as the one
            // that was set first does not.
            if let Some(end) = Instant::now().checked_add(quiet) {
                still.as_mut().reset(end);
            }
        }
        still.as_mut().poll(context).map(|()| Stopped::Quiet)
    })
    .await
}

/// Hands `ahead`, and then all that is read of `from`, on to `to`, and tells
/// it where `from` ends.
async fn handed_on(
    mut from: impl AsyncRead + Unpin,
    ahead: Zeroizing<Vec<u8>>,
    mut to: impl AsyncWrite + Unpin,
    count: &AtomicU64,
) -> io::Result<()> {
    counted(&mut to, &ahead, count).await?;
    // It is wiped now, and not once the tunnel ends.
    drop(ahead);
    let mut held = Zeroizing::new(vec![0; HELD]);
    loop {
        let Some(read) = NonZeroUsize::new(from.read(held.as_mut_slice()).await?) else {
            return to.shutdown().await;
        };
        let read = held.get(..read.get()).unwrap_or_default();
        counted(&mut to, read, count).await?;
    }
}

/// Writes `bytes` to `to`, each counted in `count` as it is taken.
async fn counted(
    to: &mut (impl AsyncWrite + Unpin),
    mut bytes: &[u8],
    count: &AtomicU64,
) -> io::Result<()> {
    while !bytes.is_empty() {
        let Some(taken) = NonZeroUsize::new(to.write(bytes).await?) else {
            return Err(io::ErrorKind::WriteZero.into());
        };
        let taken = taken.get();
        count.fetch_add(u64::try_from(taken).unwrap_or(u64::MAX), Ordering::Relaxed);
        bytes = bytes.get(taken..).unwrap_or_default();
    }
    to.flush().await
}

#[cfg(test)]
mod tests;
