//! Where a notice waits until whoever asked was answered.
//!
//! A notice goes out only where its address has an account, and a mail
//! takes a whole dialogue with a server to send. Sent before the answer, it
//! would say by the answer's time what the answer does not. So nothing here
//! sends a notice while a request waits: it is put in an [`Outbox`], which
//! takes no longer than a push onto a list, and sent once the answer is.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lunarlight_locale::Tag;
use lunarlight_port::{Boxed, all};

use crate::notice::{DynNotices, Notice, Notices};

/// How many notices an [`Outbox`] holds that wait to be sent, unless the
/// program says: a mail of a few kilobytes each, so a megabyte or two at
/// the most.
pub const MOST_NOTICES_WAITING: NonZeroUsize = match NonZeroUsize::new(256) {
    Some(most) => most,
    None => NonZeroUsize::MIN,
};

/// How many notices are on their way at once, which is how many connections
/// to a mail server that may take: few servers let one client open more.
const AT_ONCE: usize = 8;

/// What `Passwords`, [`MagicLinks`](crate::MagicLinks),
/// [`SecondFactor`](crate::SecondFactor) and `AccessKeys` hand a notice to: a
/// list in memory over what sends it, which answers at once.
///
/// They take no other sender, so an answer cannot wait for a mail, whatever
/// the program sends with. The notices are sent by the work [`begin`] and
/// [`finish`] answer, which the program runs once it has answered: Moth's
/// hosts do, for an application that took the outbox with `moth-auth`'s
/// `AppAuth::outbox`, and a program of its own awaits [`finish`]'s after
/// each answer, or [`begin`]'s from a timer.
///
/// It is a list in memory and no table of a store, as a notice holds a link
/// that signs its reader in. So a process that is killed loses what waits,
/// and whoever asked asks again.
///
/// A notice that was not sent is told to the program as a [`Lost`], by its
/// kind and why, and never by its address or its words. One is lost where
/// its sender failed, where the work that sent it was cut, and where as many
/// wait as the outbox holds. The last changes no answer: whoever asks is
/// told the same as ever, as only an address with an account is sent
/// anything, and it is told once work is asked for and not as it happens.
///
/// Its clones are the one outbox.
///
/// ```
/// use std::sync::atomic::{AtomicU32, Ordering};
///
/// use lunarlight_signin::{Notice, Notices, NoticesError, Outbox};
///
/// static SENT: AtomicU32 = AtomicU32::new(0);
///
/// /// What would open a connection to a mail server.
/// struct Mailed;
///
/// impl Notices for Mailed {
///     async fn send(&self, _: Notice) -> Result<(), NoticesError> {
///         SENT.fetch_add(1, Ordering::Relaxed);
///         Ok(())
///     }
/// }
///
/// let outbox = Outbox::new(Mailed, |lost| eprintln!("{lost}"));
/// outbox.put(Notice::Taken { to: "ada@example.test".into() });
/// assert_eq!(SENT.load(Ordering::Relaxed), 0);
///
/// // Once whoever asked was answered.
/// if let Some(work) = outbox.finish() {
///     lunarlight_testkit::answered(work)?;
/// }
/// assert_eq!(SENT.load(Ordering::Relaxed), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// [`begin`]: Self::begin
/// [`finish`]: Self::finish
#[derive(Clone)]
pub struct Outbox {
    shared: Arc<Shared>,
    /// The language of the request it is held for, where there is one.
    language: Option<Tag>,
}

/// What every clone of an outbox shares.
struct Shared {
    sender: Box<dyn DynNotices + Send>,
    lost: Box<dyn Fn(Lost) + Send + Sync>,
    most: usize,
    held: Mutex<Held>,
}

/// What an outbox holds.
#[derive(Default)]
struct Held {
    /// The notices no sender was handed yet, the first first.
    waiting: VecDeque<Notice>,
    /// How many of each kind there was no place for, untold.
    refused: BTreeMap<&'static str, usize>,
    /// How many notices may be on their way: one for each [`Lane`].
    lanes: usize,
}

/// How many notices wait, and nothing of them.
impl fmt::Debug for Outbox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outbox")
            .field("waiting", &self.shared.held().waiting.len())
            .field("most", &self.shared.most)
            .finish_non_exhaustive()
    }
}

impl Outbox {
    /// An outbox over `sender` that holds [`MOST_NOTICES_WAITING`], telling
    /// `lost` of each notice that was not sent, which is written to a log as
    /// it is.
    #[must_use]
    pub fn new(
        sender: impl Notices + Send + 'static,
        lost: impl Fn(Lost) + Send + Sync + 'static,
    ) -> Self {
        Self::bounded(MOST_NOTICES_WAITING, sender, lost)
    }

    /// The same, holding `most` notices that wait to be sent.
    #[must_use]
    pub fn bounded(
        most: NonZeroUsize,
        sender: impl Notices + Send + 'static,
        lost: impl Fn(Lost) + Send + Sync + 'static,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                sender: Box::new(sender),
                lost: Box::new(lost),
                most: most.get(),
                held: Mutex::default(),
            }),
            language: None,
        }
    }

    /// The same outbox, for a request whose sender reads `language`.
    ///
    /// A link put in it, to verify an address, to set a password or to sign
    /// in, is in that language where the application keeps none of whoever it
    /// is for: it is sent once the request was answered, and nothing says then
    /// who asked.
    ///
    /// A notice that tells of something done takes none from the request, as
    /// an intruder may have sent it. It names a language only where the
    /// application keeps one.
    #[must_use]
    pub fn read_in(&self, language: &Tag) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            language: Some(language.clone()),
        }
    }

    /// The language of the request it is held for, where it was told.
    pub(crate) const fn language(&self) -> Option<&Tag> {
        self.language.as_ref()
    }

    /// `notice`, held to be sent once work is asked for; let go of where as
    /// many wait as the outbox holds, which the next work tells.
    ///
    /// It waits for nothing and calls nothing of the program's, so whoever
    /// is answered after it cannot tell that there was a notice.
    pub fn put(&self, notice: Notice) {
        let notice = notice.or_in(self.language());
        let mut held = self.shared.held();
        if held.waiting.len() < self.shared.most {
            held.waiting.push_back(notice);
        } else {
            let refused = held.refused.entry(notice.kind()).or_default();
            *refused = refused.saturating_add(1);
        }
    }

    /// The work that sends what waits, for a program that goes on and asks
    /// again; none where nothing waits, or where as many notices are on
    /// their way as may be.
    ///
    /// Eight are sent at a time at most, by all such work together, and a
    /// notice put while it is done is taken up by it. Work that is dropped
    /// before it is done tells the notices on their way as lost, and leaves
    /// the rest to the next.
    #[must_use]
    pub fn begin(&self) -> Option<Boxed<'static, ()>> {
        let held = self.shared.held();
        let free = AT_ONCE.saturating_sub(held.lanes);
        self.started(held, free)
    }

    /// The work that sends everything that waits, for a program that may be
    /// stopped or frozen once it is done; none where nothing waits.
    ///
    /// It is [`begin`](Self::begin)'s, but that it waits for no other: work
    /// under way may have been cut, or be stuck.
    #[must_use]
    pub fn finish(&self) -> Option<Boxed<'static, ()>> {
        self.started(self.shared.held(), AT_ONCE)
    }

    /// The work of `free` lanes at most, no more than there are notices in
    /// `held`, once what had no place there is told.
    fn started(&self, mut held: MutexGuard<'_, Held>, free: usize) -> Option<Boxed<'static, ()>> {
        let refused = std::mem::take(&mut held.refused);
        let lanes = held.waiting.len().min(free);
        held.lanes = held.lanes.saturating_add(lanes);
        drop(held);
        let lanes: Vec<Boxed<'static, ()>> = (0..lanes)
            .map(|_| -> Boxed<'static, ()> { Box::pin(Lane(Arc::clone(&self.shared)).run()) })
            .collect();
        self.shared.tell(refused);
        (!lanes.is_empty()).then(|| -> Boxed<'static, ()> { Box::pin(all(lanes)) })
    }
}

impl Shared {
    /// What it holds. A thread that panicked while it held the lock left a
    /// list that is whole.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells how many of each kind there was no place for.
    fn tell(&self, refused: BTreeMap<&'static str, usize>) {
        for (kind, count) in refused {
            (self.lost)(Lost {
                kind,
                count,
                why: WhyLost::Full,
            });
        }
    }
}

/// An outbox let go of with notices in it tells each: nothing is left to
/// send them.
impl Drop for Shared {
    fn drop(&mut self) {
        let held = std::mem::take(&mut *self.held());
        self.tell(held.refused);
        for notice in held.waiting {
            (self.lost)(Lost::one(notice.kind(), WhyLost::Cut));
        }
    }
}

/// What sends one notice after another until none waits. It counts among
/// its outbox's from before its work is first asked until that is dropped.
struct Lane(Arc<Shared>);

impl Lane {
    async fn run(self) {
        loop {
            let next = self.0.held().waiting.pop_front();
            let Some(notice) = next else {
                return;
            };
            let mut going = Going {
                shared: &self.0,
                kind: notice.kind(),
                lost: Some(WhyLost::Cut),
            };
            let sent = self.0.sender.send(notice).await;
            going.lost = sent.err().map(|_| WhyLost::Unsent);
        }
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        let mut held = self.0.held();
        held.lanes = held.lanes.saturating_sub(1);
    }
}

/// A notice on its way, told as lost where it is let go of as such: by its
/// sender's failure, or by its work being dropped, a panic of its sender's
/// among the reasons.
struct Going<'l> {
    shared: &'l Shared,
    kind: &'static str,
    lost: Option<WhyLost>,
}

impl Drop for Going<'_> {
    fn drop(&mut self) {
        if let Some(why) = self.lost {
            (self.shared.lost)(Lost::one(self.kind, why));
        }
    }
}

/// Why a notice was not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WhyLost {
    /// Its sender failed, which says why itself where it knows.
    Unsent,
    /// Its work was dropped before its sender answered, as a process that
    /// stops drops it once its grace is over. It may have been sent.
    Cut,
    /// As many waited as the outbox holds.
    Full,
}

impl WhyLost {
    /// Its name, in `snake_case`: `unsent`, `cut` or `full`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unsent => "unsent",
            Self::Cut => "cut",
            Self::Full => "full",
        }
    }
}

/// Notices of one kind that were not sent: what they were, how many and
/// why, and nothing of whom they were for or what they said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lost {
    kind: &'static str,
    count: usize,
    why: WhyLost,
}

impl Lost {
    /// One notice of `kind`, lost for `why`.
    const fn one(kind: &'static str, why: WhyLost) -> Self {
        Self {
            kind,
            count: 1,
            why,
        }
    }

    /// Which notice, as [`Notice::kind`] names it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind
    }

    /// How many of them.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }

    /// Why.
    #[must_use]
    pub const fn why(&self) -> WhyLost {
        self.why
    }
}

impl fmt::Display for Lost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let why = match self.why {
            WhyLost::Unsent => "as the sender failed",
            WhyLost::Cut => "as the work was cut before the sender answered",
            WhyLost::Full => "as no more may wait",
        };
        write!(
            f,
            "notices of the kind `{}` not sent: {}, {why}",
            self.kind, self.count
        )
    }
}

#[cfg(test)]
mod tests;
