//! Connections that answer what a test scripted.

use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer, DynStream, Stream};

use crate::StoppedTimer;
use crate::awaited::awaited;
use crate::held::Held;
use crate::script::Strayed;
use crate::talk::{Arrival, Shared, Shown, Steps, failed, strayed};

/// What a scripted stream does next.
#[derive(Debug)]
enum Step {
    /// One read's bytes, arriving as it says.
    Answer(Vec<u8>, Arrival),
    /// Bytes received ahead of a `start_tls`, which refuses while they wait.
    Ahead(Vec<u8>),
    /// A write of exactly this text, its secrets as their values.
    Expect(String),
    /// `start_tls`.
    Upgrade,
    /// The next read or write fails so.
    Break(UnansweredKind),
    /// The other side closed: every read from here answers 0.
    Closed,
}

impl Shown for Step {
    fn shown(&self) -> String {
        match self {
            Self::Answer(_, Arrival::Never) => "silence".to_owned(),
            Self::Answer(bytes, _) | Self::Ahead(bytes) => {
                format!("S: {}", String::from_utf8_lossy(bytes).trim_end())
            }
            Self::Expect(text) => format!("a write of {}", text.trim_end()),
            Self::Upgrade => "TLS".to_owned(),
            Self::Break(unanswered) => format!("a connection that is {}", unanswered.name()),
            Self::Closed => "a connection the other side closed".to_owned(),
        }
    }
}

/// A [`Stream`] that answers as a test scripted, in order, and keeps what
/// was written to it.
///
/// The script is the other side of the conversation: what it sends, one
/// read at a time ([`answers`](Self::answers)), what it expects to be
/// written ([`expects`](Self::expects)) and when it is asked to turn to TLS
/// ([`upgrades`](Self::upgrades)). A read the script has no answer for, or a
/// write it did not expect, fails the code under test and is kept, so a test
/// ends with [`ScriptedDialer::finish`] or [`finish`](Self::finish).
///
/// The other side can be slow ([`answers_at`](Self::answers_at)), say
/// nothing ([`silent`](Self::silent)), break off ([`breaks`](Self::breaks)),
/// close ([`closes`](Self::closes)), or send more than it was asked for
/// before TLS ([`ahead`](Self::ahead)), which `start_tls` refuses, as every
/// stream does. A read waiting for an answer may be given up on: the next
/// read is answered with what it would have been.
///
/// ```
/// use lunarlight_socket::{Dial, Dialer as _, Stream as _};
/// use lunarlight_testkit::{ScriptedDialer, ScriptedStream};
///
/// let dial = Dial::plain("mail.example", 587).unwrap();
/// let dialer = ScriptedDialer::default().opening(
///     &dial,
///     ScriptedStream::default()
///         .answers("220 mail.example\r\n")
///         .expects("EHLO me\r\n"),
/// );
/// # lunarlight_testkit::answered(async {
/// let mut stream = dialer.dial(dial).await.unwrap();
/// let mut buffer = [0; 64];
/// let read = stream.read(&mut buffer).await.unwrap();
/// assert_eq!(&buffer[..read], b"220 mail.example\r\n");
/// stream.write("EHLO me\r\n".into()).await.unwrap();
/// assert_eq!(dialer.finish(), Ok(()));
/// # }).unwrap();
/// ```
pub struct ScriptedStream {
    steps: Arc<Held<Steps<Step>>>,
    log: Shared,
    place: SecretText,
    secured: bool,
}

impl Default for ScriptedStream {
    fn default() -> Self {
        Self {
            steps: Arc::default(),
            log: Arc::default(),
            place: SecretText::plain("a scripted stream"),
            secured: false,
        }
    }
}

impl ScriptedStream {
    fn then(self, step: Step) -> Self {
        self.steps.lock().left.push_back(step);
        self
    }

    /// The stream, whose other side next sends `bytes`, read at once, in
    /// one read or in as many as the reader's buffer takes.
    ///
    /// No bytes are no step: a read of none is the other side's close, which
    /// [`closes`](Self::closes) scripts, and no stream reads on after one.
    #[must_use]
    pub fn answers(self, bytes: impl Into<Vec<u8>>) -> Self {
        self.answered(bytes.into(), Arrival::Now)
    }

    /// The stream, whose other side next sends `bytes` once `timer`'s clock
    /// has run `at` since it began. The wait is one of the timer's. No bytes
    /// are no step, as with [`answers`](Self::answers).
    #[must_use]
    pub fn answers_at(self, bytes: impl Into<Vec<u8>>, at: Duration, timer: &StoppedTimer) -> Self {
        self.answered(bytes.into(), Arrival::At(at, timer.clone()))
    }

    /// The stream, with `bytes` sent as `arrival` has it, where there are any.
    fn answered(self, bytes: Vec<u8>, arrival: Arrival) -> Self {
        if bytes.is_empty() {
            return self;
        }
        self.then(Step::Answer(bytes, arrival))
    }

    /// The stream, whose other side next says nothing, ever: a read waits
    /// until its caller gives up, which is what a caller's deadline is
    /// tested against on a [`StoppedTimer`].
    #[must_use]
    pub fn silent(self) -> Self {
        self.then(Step::Answer(Vec::new(), Arrival::Never))
    }

    /// The stream, whose other side has sent `bytes` ahead, before it was
    /// asked to turn to TLS: `start_tls` refuses while they are unread, and
    /// a read reads them.
    #[must_use]
    pub fn ahead(self, bytes: impl Into<Vec<u8>>) -> Self {
        self.then(Step::Ahead(bytes.into()))
    }

    /// The stream, to which `text` is written next, exactly, its secrets
    /// compared as their values.
    #[must_use]
    pub fn expects(self, text: &str) -> Self {
        self.then(Step::Expect(text.to_owned()))
    }

    /// The stream, which is turned to TLS next.
    #[must_use]
    pub fn upgrades(self) -> Self {
        self.then(Step::Upgrade)
    }

    /// The stream, whose next read or write fails as `unanswered` says.
    #[must_use]
    pub fn breaks(self, unanswered: UnansweredKind) -> Self {
        self.then(Step::Break(unanswered))
    }

    /// The stream, whose other side closes it next: every read answers 0.
    #[must_use]
    pub fn closes(self) -> Self {
        self.then(Step::Closed)
    }

    /// What was done over it, in order, each secret redacted: `C: …` for
    /// what was written, `TLS` where it was secured and `CLOSE` where it was
    /// closed, beside the dials of the dialer that handed it out.
    #[must_use]
    pub fn transcript(&self) -> Vec<String> {
        self.log.lock().transcript.clone()
    }

    /// Whether it was asked what was scripted and no more.
    ///
    /// # Errors
    ///
    /// What was asked and not scripted, and what was scripted and not
    /// asked, without its secrets.
    pub fn finish(&self) -> Result<(), Strayed> {
        let unused = self.unused();
        Strayed::of(self.log.lock().strayed.clone(), unused)
    }

    /// The steps not taken. A silence read into, or a close, is the end of
    /// the conversation, and not a step left.
    fn unused(&self) -> Vec<String> {
        let steps = self.steps.lock();
        let ended = |step: &&Step| {
            steps.ended && matches!(step, Step::Closed | Step::Answer(_, Arrival::Never))
        };
        let left = steps.left.iter().take_while(|step| !ended(step));
        left.map(Shown::shown).collect()
    }

    fn note(&self, line: String) {
        self.log.lock().transcript.push(line);
    }

    fn failed(&self, unanswered: UnansweredKind, why: &str) -> HttpError {
        failed(unanswered, &self.place, why)
    }

    /// `text`, written where the script expects it.
    fn written(&self, text: &SecretText) -> Result<(), HttpError> {
        let line = format!("C: {}", text.redacted());
        self.note(line.clone());
        let mut steps = self.steps.lock();
        match steps.left.front() {
            Some(Step::Expect(expected)) if *expected == *text.expose() => {
                steps.left.pop_front();
                Ok(())
            }
            Some(Step::Break(unanswered)) => {
                let unanswered = *unanswered;
                steps.left.pop_front();
                Err(self.failed(unanswered, "the test says so"))
            }
            _ => {
                drop(steps);
                Err(strayed(
                    &self.steps,
                    &self.log,
                    &self.place,
                    &format!("a write of {}", line.trim_end()),
                ))
            }
        }
    }

    /// TLS, where the script turns to it and nothing waits unread.
    fn upgraded(&mut self) -> Result<(), HttpError> {
        if self.secured {
            return Err(self.failed(UnansweredKind::Broken, "it is secured already"));
        }
        let mut steps = self.steps.lock();
        match steps.left.front() {
            Some(Step::Upgrade) => {
                steps.left.pop_front();
                drop(steps);
                self.secured = true;
                self.note("TLS".to_owned());
                Ok(())
            }
            Some(Step::Ahead(_)) => {
                Err(self.failed(UnansweredKind::Broken, "more was received before TLS began"))
            }
            _ => {
                drop(steps);
                Err(strayed(&self.steps, &self.log, &self.place, "TLS"))
            }
        }
    }

    /// The next read's bytes, into `buffer`, once they have arrived.
    async fn received(&mut self, buffer: &mut [u8]) -> Result<usize, HttpError> {
        let arrival = match self.steps.lock().left.front() {
            Some(Step::Answer(_, arrival)) => arrival.clone(),
            _ => Arrival::Now,
        };
        if matches!(arrival, Arrival::Never) {
            self.steps.lock().ended = true;
        }
        arrival.come().await;
        let mut steps = self.steps.lock();
        match steps.left.front_mut() {
            Some(Step::Answer(bytes, _) | Step::Ahead(bytes)) => {
                let read = bytes.len().min(buffer.len());
                let rest = bytes.split_off(read);
                buffer
                    .get_mut(..read)
                    .unwrap_or_default()
                    .copy_from_slice(bytes);
                if rest.is_empty() {
                    steps.left.pop_front();
                } else {
                    *bytes = rest;
                }
                Ok(read)
            }
            Some(Step::Closed) => {
                steps.ended = true;
                Ok(0)
            }
            Some(Step::Break(unanswered)) => {
                let unanswered = *unanswered;
                steps.left.pop_front();
                Err(self.failed(unanswered, "the test says so"))
            }
            Some(Step::Expect(_) | Step::Upgrade) | None => {
                drop(steps);
                Err(strayed(&self.steps, &self.log, &self.place, "a read"))
            }
        }
    }
}

impl Stream for ScriptedStream {
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, HttpError> {
        if buffer.is_empty() {
            return Ok(0);
        }
        self.received(buffer).await
    }

    async fn write(&mut self, text: SecretText) -> Result<(), HttpError> {
        awaited(|| self.written(&text)).await
    }

    async fn start_tls(&mut self) -> Result<(), HttpError> {
        awaited(|| self.upgraded()).await
    }

    fn secured(&self) -> bool {
        self.secured
    }

    async fn close(&mut self) {
        awaited(|| self.note("CLOSE".to_owned())).await;
    }
}

/// The script, and nothing of what it holds: an expected write may carry a
/// password.
impl std::fmt::Debug for ScriptedStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScriptedStream")
            .field("place", &self.place)
            .field("secured", &self.secured)
            .finish_non_exhaustive()
    }
}

/// What a dial is answered with.
enum Opening {
    Stream(ScriptedStream),
    Failing(UnansweredKind),
    Silent,
}

/// A [`Dialer`] that makes the connections a test scripted, each once, in
/// the order they were scripted for each place, and keeps every dial.
///
/// A dial is matched by its host, its port and whether it opens secured. A
/// dial that was not scripted is refused, as is one held to no address. A
/// place can be out of reach ([`unreached`](Self::unreached)), fail
/// otherwise ([`failing`](Self::failing)) or never answer
/// ([`silent`](Self::silent)). Its [`transcript`](Self::transcript) holds
/// each dial, `open host:port tls` or `plain`, among what was done over
/// each connection.
#[derive(Default)]
pub struct ScriptedDialer {
    log: Shared,
    opens: Held<Vec<(String, Opening)>>,
    streams: Held<Vec<Arc<Held<Steps<Step>>>>>,
    dialed: Held<Vec<Dial>>,
}

/// How a dial reads in a transcript and in what strayed.
fn shown(dial: &Dial) -> String {
    let how = if dial.opens_secured() { "tls" } else { "plain" };
    format!("open {} {how}", dial.place().redacted())
}

impl ScriptedDialer {
    fn with(self, dial: &Dial, opening: Opening) -> Self {
        self.opens.lock().push((shown(dial), opening));
        self
    }

    /// The dialer, which also answers a dial like `dial` with `stream`.
    #[must_use]
    pub fn opening(self, dial: &Dial, stream: ScriptedStream) -> Self {
        self.streams.lock().push(Arc::clone(&stream.steps));
        let stream = ScriptedStream {
            log: Arc::clone(&self.log),
            place: dial.place(),
            secured: dial.opens_secured(),
            ..stream
        };
        self.with(dial, Opening::Stream(stream))
    }

    /// The dialer, which also fails a dial like `dial` as `unanswered` says.
    #[must_use]
    pub fn failing(self, dial: &Dial, unanswered: UnansweredKind) -> Self {
        self.with(dial, Opening::Failing(unanswered))
    }

    /// The dialer, which never connects to the place `dial` names:
    /// [`UnansweredKind::Unconnected`], at once.
    #[must_use]
    pub fn unreached(self, dial: &Dial) -> Self {
        self.failing(dial, UnansweredKind::Unconnected)
    }

    /// The dialer, which never finishes a dial like `dial`: a host that
    /// takes no connection and refuses none.
    #[must_use]
    pub fn silent(self, dial: &Dial) -> Self {
        self.with(dial, Opening::Silent)
    }

    /// Every dial it was asked for, in order.
    #[must_use]
    pub fn dialed(&self) -> Vec<Dial> {
        self.dialed.lock().clone()
    }

    /// Every dial, and what was done over each connection, in order, each
    /// secret redacted.
    #[must_use]
    pub fn transcript(&self) -> Vec<String> {
        self.log.lock().transcript.clone()
    }

    /// Whether it was asked each dial that was scripted and no other, and
    /// each connection was asked what was scripted and no more.
    ///
    /// # Errors
    ///
    /// What was asked and not scripted, and what was scripted and not
    /// asked, without its secrets.
    pub fn finish(&self) -> Result<(), Strayed> {
        let mut unused: Vec<String> = self
            .opens
            .lock()
            .iter()
            .map(|(shown, _)| shown.clone())
            .collect();
        for steps in self.streams.lock().iter() {
            let stream = ScriptedStream {
                steps: Arc::clone(steps),
                ..ScriptedStream::default()
            };
            unused.extend(stream.unused());
        }
        Strayed::of(self.log.lock().strayed.clone(), unused)
    }

    /// What `dial` is answered with.
    fn opened(&self, dial: Dial) -> Result<Opening, HttpError> {
        let place = dial.place();
        let shown = shown(&dial);
        let unheld = dial.addresses.as_ref().is_some_and(Vec::is_empty);
        let misdirected = dial.misdirects();
        self.dialed.lock().push(dial);
        if let Some(refused) = misdirected {
            return Err(HttpError::misdirecting(&place, refused));
        }
        if unheld {
            let why = "there is no address it may connect to";
            return Err(failed(UnansweredKind::Refused, &place, why));
        }
        self.log.lock().transcript.push(shown.clone());
        let mut opens = self.opens.lock();
        let Some(at) = opens.iter().position(|(planned, _)| *planned == shown) else {
            drop(opens);
            self.log.lock().strayed.push(shown);
            let why = "the test scripted no such connection";
            return Err(failed(UnansweredKind::Refused, &place, why));
        };
        Ok(opens.remove(at).1)
    }
}

impl Dialer for ScriptedDialer {
    async fn dial(&self, dial: Dial) -> Result<Box<dyn DynStream>, HttpError> {
        let place = dial.place();
        match awaited(|| self.opened(dial)).await? {
            Opening::Stream(stream) => Ok(Box::new(stream)),
            Opening::Failing(unanswered) => Err(failed(unanswered, &place, "the test says so")),
            Opening::Silent => pending().await,
        }
    }
}

/// What it was told and asked, and nothing of what that holds.
impl std::fmt::Debug for ScriptedDialer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScriptedDialer")
            .field("transcript", &self.transcript())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
