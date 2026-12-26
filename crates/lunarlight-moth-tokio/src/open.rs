//! The streams a connection holds open, which its life waits for.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

/// How many streams a connection holds open.
#[derive(Clone)]
pub(crate) struct Holding(Arc<watch::Sender<u32>>);

/// A stream held open, until this is dropped.
pub(crate) struct Open(Holding);

impl Holding {
    /// A connection that holds none.
    pub(crate) fn none() -> Self {
        Self(Arc::new(watch::Sender::new(0)))
    }

    /// One stream more, held open for as long as the answer lasts.
    pub(crate) fn open(&self) -> Open {
        self.0.send_modify(|open| *open = open.saturating_add(1));
        Open(self.clone())
    }

    /// Done once `time` is over and the connection then holds nothing open:
    /// a stream is meant to last, and one cut for its age would be opened
    /// again at once.
    pub(crate) async fn outlived(&self, time: Duration) {
        tokio::time::sleep(time).await;
        let mut open = self.0.subscribe();
        open.wait_for(|open| *open == 0).await.ok();
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.0.0.send_modify(|open| *open = open.saturating_sub(1));
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_port::poll_once;
    use tokio::time::{Instant, timeout};

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_time_is_over_once_nothing_is_held_open_any_more() {
        let second = Duration::from_secs(1);
        let holding = Holding::none();
        let began = Instant::now();
        holding.outlived(second).await;
        assert_eq!(began.elapsed(), second);
        let (one, other) = (holding.open(), holding.clone().open());
        let mut outlived = Box::pin(holding.outlived(second));
        assert!(timeout(second * 5, outlived.as_mut()).await.is_err());
        drop(one);
        assert!(poll_once(outlived.as_mut()).is_pending());
        drop(other);
        assert!(poll_once(outlived.as_mut()).is_ready());
    }
}
