//! A panic of the application's code, kept to the request it broke: caught
//! where its future is polled, answered as any fault is, and written to the
//! log with every credential withheld.
//!
//! What a panic says is a programmer's sentence that may quote what the
//! code held, a client's text or a password, so it is never an answer. A
//! platform whose build ends the instance on a panic, as every WebAssembly
//! one does, unwinds nothing, and nothing here is reached there but the
//! line a host writes of it.

use std::any::Any;
use std::fmt;
use std::future::{Future, poll_fn};
use std::panic::{AssertUnwindSafe, PanicHookInfo, catch_unwind, set_hook};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;

use http::StatusCode;
use lunarlight_redact::Redactor;
use lunarlight_secret::withheld::Quoted;

use crate::app::App;
use crate::feature::FeatureRefusal;
use crate::held::Hold;
use crate::log::{Level, Line, host_line};
use crate::refusal::Refusal;

/// The most characters of what a panic says that are written to the log.
const MOST_SAID: usize = 500;

/// What is said of a panic that says nothing, one whose payload is no text.
const WORDLESS: &str = "it said nothing";

/// What a panic said, every credential in it withheld.
#[derive(Debug)]
pub(crate) struct Panic(Quoted);

impl Panic {
    /// The panic of `payload`: a text, as `panic!` and an `unwrap` carry
    /// one, or a value that says nothing.
    ///
    /// A control character of it, a line's end among them, is written as a
    /// space, so that no text a client sent starts a line of the log.
    fn of(payload: &(dyn Any + Send)) -> Self {
        let text = payload
            .downcast_ref::<&'static str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or(WORDLESS);
        let line: String = text
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        Self(Quoted::excerpt(&line, MOST_SAID))
    }

    /// Its line in the application's log.
    pub(crate) fn line(&self) -> String {
        format!("the application panicked: {}", self.0)
    }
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
    catch_unwind(AssertUnwindSafe(work)).map_err(|payload| Panic::of(&*payload))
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

impl fmt::Display for Panicked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the application panicked as it answered")
    }
}

impl std::error::Error for Panicked {}

impl From<Panicked> for Refusal {
    fn from(panicked: Panicked) -> Self {
        FeatureRefusal::new(panicked, panicked.kind(), StatusCode::INTERNAL_SERVER_ERROR)
            .explained(
                "The server failed as it answered the request.",
                "The request may have been acted on in part.",
                "Look at what it asked for before it is sent again; if it goes on, the application needs mending.",
            )
            .into()
    }
}

/// Has each panic of the process written by `write`, as a line at
/// [`Level::Error`] that says where it was and what it said, through a
/// redactor of the rules that ship, in place of what the standard library
/// writes of it, which withholds nothing.
///
/// It is a host's to call before it builds its application, where the
/// process is the application's alone; [`App::note_panics`] has them pass
/// through the application's own redactor once there is one. The redactor
/// here is built only as a panic is written.
pub fn note_panics(write: impl Fn(&Line) + Send + Sync + 'static) {
    let line = |text: &str| {
        let redactor = Redactor::builder().build().ok();
        host_line(redactor.as_ref(), Level::Error, text)
    };
    hooked(line, write);
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, leaving the process's panic hook as it is: for one
    /// that sets a hook of its own, such as an error tracker's.
    ///
    /// Its host otherwise sets one that writes each panic through the
    /// application's redactor, as [`App::note_panics`] says. A hook of the
    /// application's own withholds what it writes itself. A panic of a
    /// handler is answered and logged alike either way.
    #[must_use]
    pub fn keeping_panic_hook(mut self) -> Self {
        self.pipeline.hooked = false;
        self
    }

    /// Has each panic of the process written by `write`, as a line at
    /// [`Level::Error`] that says where it was and what it said, through
    /// the redactor the application's lines pass through, unless it is
    /// [`keeping_panic_hook`](Self::keeping_panic_hook).
    ///
    /// Its host calls it once the application started, where the process is
    /// the application's alone. The standard library writes a panic to the
    /// standard error as it is, a password it quotes among it, before
    /// anything could catch it; this is written in its place.
    pub fn note_panics(&self, write: impl Fn(&Line) + Send + Sync + 'static) {
        if self.pipeline.hooked {
            let logs = Arc::clone(&self.pipeline.logs);
            hooked(move |text| logs.host_line(Level::Error, text), write);
        }
    }
}

/// Sets the process's panic hook to one that hands `write` the `line` of
/// each panic.
fn hooked(
    line: impl Fn(&str) -> Line + Send + Sync + 'static,
    write: impl Fn(&Line) + Send + Sync + 'static,
) {
    set_hook(Box::new(move |panicked: &PanicHookInfo<'_>| {
        let Panic(said) = Panic::of(panicked.payload());
        let place = panicked
            .location()
            .map(|place| format!(" at {}:{}", place.file(), place.line()))
            .unwrap_or_default();
        write(&line(&format!("a panic{place}: {said}")));
    }));
}

#[cfg(test)]
mod tests;
