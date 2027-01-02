//! A panic of the application's code, kept to the request it broke: caught
//! where its future is polled, answered as any fault is, and written to the
//! log with every credential withheld.
//!
//! What a panic says is a programmer's sentence that may quote what the
//! code held, a client's text or a password, so it is never an answer. A
//! platform whose build ends the instance on a panic, as every WebAssembly
//! one does, unwinds nothing, and nothing here is reached there but the
//! line a host writes of it.

mod hook;

use std::any::Any;
use std::fmt;
use std::future::{Future, poll_fn};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::task::Poll;

use http::StatusCode;

use crate::app::App;
use crate::feature::FeatureRefusal;
use crate::held::Hold;
use crate::messages;
use crate::refusal::Refusal;
use lunarlight_log::Line;

/// What is said of a panic that says nothing, one whose payload is no text.
const WORDLESS: &str = "it said nothing";

/// What a panic said, as it said it: no rule has read it, so nothing but a line that
/// passes through a redactor may show it.
pub(crate) struct Panic(String);

/// That it is a panic alone.
impl fmt::Debug for Panic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Panic").finish_non_exhaustive()
    }
}

impl Panic {
    /// Its line in the application's log, which the log passes through the
    /// application's redactor, and only then cuts and keeps to one line: a secret
    /// that was cut or changed before is one no rule knows.
    pub(crate) fn line(&self) -> String {
        format!("the application panicked: {}", self.0)
    }
}

/// What the panic of `payload` said: a text, as `panic!` and an `unwrap` carry one,
/// or that it was none.
fn words(payload: &(dyn Any + Send)) -> &str {
    let text = payload.downcast_ref::<&'static str>().copied();
    text.or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or(WORDLESS)
}

/// What `work` answers, or the panic it ended in.
///
/// `work` is dropped with its panic and polled no more, so nothing it left
/// half done is seen but what it shares with other requests: a lock it held
/// is poisoned, as after any panic.
pub(crate) async fn caught<T>(work: impl Future<Output = T>) -> Result<T, Panic> {
    let mut work = pin!(work);
    poll_fn(|context| {
        let polled = caught_at_once(|| work.as_mut().poll(context));
        match polled {
            Ok(polled) => polled.map(Ok),
            Err(panic) => Poll::Ready(Err(panic)),
        }
    })
    .await
}

/// What `work` answers, or the panic it ended in, where it waits for
/// nothing.
pub(crate) fn caught_at_once<T>(work: impl FnOnce() -> T) -> Result<T, Panic> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|payload| Panic(words(&*payload).to_owned()))
}

/// What a request whose handler, or what ran before it, panicked is
/// refused as: `500`, of the kind `panicked`, which says nothing of the
/// panic. What the panic said is a line of the application's log, under the
/// request's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Panicked;

impl Panicked {
    /// Its kind, in `snake_case`: what a caller matches on.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        "panicked"
    }
}

lunarlight_said::says!(Panicked => messages::feature_panicked_detail());

impl std::error::Error for Panicked {}

impl From<Panicked> for Refusal {
    fn from(panicked: Panicked) -> Self {
        FeatureRefusal::new(panicked, panicked.kind(), StatusCode::INTERNAL_SERVER_ERROR)
            .saying(
                messages::feature_panicked_detail(),
                [
                    messages::feature_panicked_what(),
                    messages::feature_panicked_means(),
                    messages::feature_panicked_todo(),
                ],
            )
            .into()
    }
}

/// Has each panic of the process written by `write`, as a line at
/// [`Level::Error`](lunarlight_log::Level::Error) that says where it was and
/// what it said, through a redactor of the rules that ship, in place of what
/// the standard library writes of it, which withholds nothing.
///
/// It is a host's to call before it builds its application. Once one has started,
/// [`App::note_panics`] has each pass through the rules of that one, and this has no
/// say. The hook is set once, so a second call changes nothing, whatever started or
/// failed to since the first. The redactor here is built only as a panic is written.
pub fn note_panics(write: impl Fn(&Line) + Send + Sync + 'static) {
    hook::before(write);
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, leaving the process's panic hook as it is: for one
    /// that sets a hook of its own, such as an error tracker's, before it starts.
    ///
    /// Its host otherwise sets one that writes each panic through the
    /// application's redactor, as [`App::note_panics`] says. A hook of the
    /// application's own hears every panic of the process, those of another
    /// application among them, and withholds what it writes itself. No
    /// application that starts after this one sets another. A panic of a handler is
    /// answered and logged alike either way.
    #[must_use]
    pub fn keeping_panic_hook(mut self) -> Self {
        self.pipeline.hooked = false;
        self
    }

    /// Has each panic of the process written by `write`, as a line at
    /// [`Level::Error`](lunarlight_log::Level::Error) that says where it was
    /// and what it said, through the redactor the application's lines pass
    /// through, unless it is [`keeping_panic_hook`](Self::keeping_panic_hook).
    ///
    /// Its host calls it once the application started. The standard library writes
    /// a panic to the standard error as it is, a password it quotes among it, before
    /// anything could catch it; this is written in its place.
    ///
    /// # Several applications in one process
    ///
    /// The hook is the process's, and cannot tell for sure whose code panicked. So
    /// each panic passes through the rules of every application that called this:
    ///
    /// - What it said is written where the rules of each write the same of it, and
    ///   withheld where they do not. So no application's secret is written for want of
    ///   its rules, whichever panicked.
    /// - It is written by the `write` of each that runs, as one of them it is. Where
    ///   two were handed one function that holds nothing, such as one that writes to
    ///   the standard error, it is written once.
    /// - The rules of one that stopped are read still, those of the last sixteen, as
    ///   a task it left may panic yet. Its `write` is not called while another runs.
    /// - One that did not start takes nothing away from those that did.
    pub fn note_panics(&self, write: impl Fn(&Line) + Send + Sync + 'static) {
        if self.pipeline.hooked {
            let logs = &self.pipeline.logs;
            hook::heed(logs, logs.rules(), write);
        } else {
            hook::leave();
        }
    }
}

#[cfg(test)]
mod tests;
