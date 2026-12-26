//! A body that is read, or answered with, piece by piece, held to bounds of
//! size and time: what the two directions share.

pub(crate) mod read;
pub(crate) mod write;

use std::fmt;
use std::future::{Future, poll_fn};
use std::task::Poll;
use std::time::Duration;

use http::StatusCode;
use lunarlight_clock::{Clock, Timer, later};

use crate::answer::{Answer, Answered};
use crate::feature::FeatureRefusal;
use crate::refusal::Refusal;
use crate::unread::Unread;

/// What a body that goes by in pieces is held to: how many bytes it has at
/// most, and how long the whole of it may take.
///
/// Both are the application's to set, with
/// [`Limits::reading`](crate::Limits::reading) for the bodies its handlers
/// read and [`Limits::writing`](crate::Limits::writing) for those they
/// answer with. How much is held at once is not among them: a body read is
/// held a piece at a time, and one written as many pieces as its handler
/// says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamBounds {
    most: u64,
    within: Duration,
}

impl StreamBounds {
    /// At most `most` bytes, whole `within` that time.
    #[must_use]
    pub const fn new(most: u64, within: Duration) -> Self {
        Self { most, within }
    }

    /// What an application's are unless it says: at most 64 MiB, in five
    /// minutes, as a line of two megabits a second carries it.
    pub(crate) const fn usual() -> Self {
        Self::new(64 << 20, Duration::from_mins(5))
    }

    /// The most bytes of it.
    #[must_use]
    pub const fn most(self) -> u64 {
        self.most
    }

    /// How long the whole of it may take.
    #[must_use]
    pub const fn within(self) -> Duration {
        self.within
    }
}

/// Why a body that goes by in pieces did not go by whole.
///
/// A handler that reads one answers with it, by `?`: as `413`, `408` or
/// `400`, each a refusal of its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BodyFault {
    /// It has more bytes than its bound, or says that it has: `413`.
    TooLarge {
        /// The most it may have.
        most: u64,
    },
    /// The whole of it took longer than it may: `408`.
    Late,
    /// It broke off before its end, or was sent as no body is written: `400`.
    /// Of an answer, what wrote it went before it said it was done.
    Broken,
    /// It ended before the length it said it had: `400`.
    Shorter,
    /// It went on past the length it said it had: `400`.
    Longer,
    /// The client an answer is for went, so nothing more is read.
    Gone,
}

impl BodyFault {
    /// Its kind, in `snake_case`: what a caller matches on.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::Late => "late",
            Self::Broken => "broken",
            Self::Shorter => "body_shorter",
            Self::Longer => "body_longer",
            Self::Gone => "gone",
        }
    }
}

impl fmt::Display for BodyFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { most } => write!(f, "the body is longer than its {most} bytes"),
            Self::Late => f.write_str("the body took longer than it may"),
            Self::Broken => f.write_str("the body broke off before its end"),
            Self::Shorter => f.write_str("the body is shorter than it said"),
            Self::Longer => f.write_str("the body is longer than it said"),
            Self::Gone => f.write_str("the client the body is for went"),
        }
    }
}

impl std::error::Error for BodyFault {}

impl From<Unread> for BodyFault {
    fn from(unread: Unread) -> Self {
        match unread {
            Unread::Late => Self::Late,
            Unread::Broken => Self::Broken,
        }
    }
}

/// The refusal of a request whose body did not go by whole: of the kinds a
/// body read whole is refused by, and of two of its own where it was not as
/// long as it said.
impl From<BodyFault> for Refusal {
    fn from(fault: BodyFault) -> Self {
        match fault {
            BodyFault::TooLarge { most } => Self::TooLarge {
                most: usize::try_from(most).unwrap_or(usize::MAX),
            },
            BodyFault::Late => Self::Late,
            BodyFault::Broken | BodyFault::Gone => Self::Broken,
            BodyFault::Shorter | BodyFault::Longer => {
                FeatureRefusal::new(fault, fault.kind(), StatusCode::BAD_REQUEST)
                    .explained(
                        "The body is not as long as its Content-Length says.",
                        "The request was not acted on as a whole one.",
                        "Send the request again, with the length its body has.",
                    )
                    .into()
            }
        }
    }
}

/// Answered as the refusal it is.
impl Answer for BodyFault {
    fn answer(self) -> Answered {
        Refusal::from(self).answer()
    }
}

/// A timer for a host with none, whose reads and writes each wait in the
/// host: a wait of it is done where the clock says so as it is asked, and
/// wakes nobody.
///
/// Whatever waits beside it is what asks: a body read on Fastly Compute is
/// given up on at the first piece past its time, and one no piece of which
/// comes is the platform's to end. On Spin the host's wait ends at that time
/// too.
#[derive(Debug, Clone, Copy, Default)]
pub struct PolledTimer<C>(pub C);

impl<C: Clock> Timer for PolledTimer<C> {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        let until = later(self.0.now(), duration);
        poll_fn(move |_| {
            if self.0.now() >= until {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
    }
}

/// How many bytes `piece` is.
pub(crate) fn counted(piece: &[u8]) -> u64 {
    u64::try_from(piece.len()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
