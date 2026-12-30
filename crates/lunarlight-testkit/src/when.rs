//! When a scripted answer comes: at once, once a while has passed, or never.
//!
//! What a caller does when a service is slow or says nothing is the part of it
//! that a fake answering at once never reaches: its deadline, what it says
//! when the deadline passes, and whether it gives up a request it may not send
//! twice. So a scripted answer can be late, on a [`StoppedTimer`], whose time
//! passes only when the test lets it, or never come at all.

use std::future::pending;
use std::time::Duration;

use lunarlight_clock::Timer;

use crate::StoppedTimer;

/// When a scripted answer comes.
#[derive(Debug, Clone)]
pub(crate) enum When {
    /// As soon as it is asked for.
    Now,
    /// Once `timer` has waited this long.
    After(Duration, StoppedTimer),
    /// Never: whoever asked waits until it gives up.
    Never,
}

impl When {
    /// Waits until the answer comes.
    pub(crate) async fn come(self) {
        match self {
            Self::Now => {}
            Self::After(wait, timer) => timer.sleep(wait).await,
            Self::Never => pending().await,
        }
    }
}
