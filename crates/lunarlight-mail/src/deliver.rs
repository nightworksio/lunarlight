//! A dialogue carried over a connection: the one place this crate opens
//! one, through the dialer it is handed, waiting by the caller's clock.

use std::future::Future;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};
use lunarlight_http::UnansweredKind;
use lunarlight_port::{Raced, first};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer, DynStream, Guarded, SocketError, Stream};

use crate::dialogue::{Dialogue, Opening, QUIT, Step};
use crate::error::{Error, Stage};
use crate::reply::{Replies, Reply};

/// The most bytes one read of a connection takes. A reply is bounded whole
/// by [`Replies`]; this bounds what is held for it at once.
pub const MOST_READ: usize = 8 * 1024;

/// The most bytes of a message written at once, cut where a line ends.
/// RFC 5321 §4.5.3.2.5 times each part of the message the client sends
/// apart, so a large message on a slow link is not given up on for its
/// size, and a stalled one is.
pub const MOST_BLOCK_BYTES: usize = 64 * 1024;

/// How long a client waits at each stage of a session, as RFC 5321
/// §4.5.3.2 asks.
///
/// A server may be slow on purpose, checking a recipient or the message
/// against its rules before it answers, and a client that gives up early
/// fails mail that would have been taken. The wait after the message
/// matters most: a server that has taken a message and not yet said so is
/// left by a client that waits less, which then sends it again, and it is
/// delivered twice.
///
/// Each wait is settable, and [`at_most`](Self::at_most) lowers them all
/// at once, for a host that ends any work running past a short limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waits {
    greeting: Duration,
    command: Duration,
    mail: Duration,
    recipient: Duration,
    data: Duration,
    block: Duration,
    end: Duration,
    quit: Duration,
}

impl Waits {
    /// RFC 5321 §4.5.3.2's waits: five minutes for the greeting, for
    /// `MAIL FROM` and for each `RCPT TO`, two for `DATA`'s go-ahead,
    /// three for each part of the message written and ten for the answer
    /// to the message; five for `EHLO`, `STARTTLS` and TLS itself, and
    /// `AUTH`, which it names no wait for, as for the commands it does;
    /// and one for the answer to `QUIT`, which changes nothing of the
    /// outcome and only holds the caller up.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            greeting: Duration::from_mins(5),
            command: Duration::from_mins(5),
            mail: Duration::from_mins(5),
            recipient: Duration::from_mins(5),
            data: Duration::from_mins(2),
            block: Duration::from_mins(3),
            end: Duration::from_mins(10),
            quit: Duration::from_mins(1),
        }
    }

    /// The same, waiting `wait` for the connection to open and the server
    /// to greet.
    #[must_use]
    pub const fn greeting(self, wait: Duration) -> Self {
        Self {
            greeting: wait,
            ..self
        }
    }

    /// The same, waiting `wait` for the answer to `EHLO`, `STARTTLS` and
    /// each step of `AUTH`, and for TLS to be agreed.
    #[must_use]
    pub const fn command(self, wait: Duration) -> Self {
        Self {
            command: wait,
            ..self
        }
    }

    /// The same, waiting `wait` for the answer to `MAIL FROM`.
    #[must_use]
    pub const fn mail(self, wait: Duration) -> Self {
        Self { mail: wait, ..self }
    }

    /// The same, waiting `wait` for the answer to each `RCPT TO`.
    #[must_use]
    pub const fn recipient(self, wait: Duration) -> Self {
        Self {
            recipient: wait,
            ..self
        }
    }

    /// The same, waiting `wait` for the answer to `DATA`.
    #[must_use]
    pub const fn data(self, wait: Duration) -> Self {
        Self { data: wait, ..self }
    }

    /// The same, waiting `wait` for each part of the message, of at most
    /// [`MOST_BLOCK_BYTES`] bytes, to be written.
    #[must_use]
    pub const fn block(self, wait: Duration) -> Self {
        Self {
            block: wait,
            ..self
        }
    }

    /// The same, waiting `wait` for the answer to the message once it is
    /// written whole.
    #[must_use]
    pub const fn end(self, wait: Duration) -> Self {
        Self { end: wait, ..self }
    }

    /// The same, waiting `wait` for `QUIT` to be written and answered and
    /// the connection closed.
    #[must_use]
    pub const fn quit(self, wait: Duration) -> Self {
        Self { quit: wait, ..self }
    }

    /// The same, no wait longer than `most`.
    #[must_use]
    pub fn at_most(self, most: Duration) -> Self {
        Self {
            greeting: self.greeting.min(most),
            command: self.command.min(most),
            mail: self.mail.min(most),
            recipient: self.recipient.min(most),
            data: self.data.min(most),
            block: self.block.min(most),
            end: self.end.min(most),
            quit: self.quit.min(most),
        }
    }

    /// The wait for the reply of `stage`.
    const fn of(&self, stage: Stage) -> Duration {
        match stage {
            Stage::Greeting => self.greeting,
            Stage::Hello | Stage::StartTls | Stage::Auth => self.command,
            Stage::Mail => self.mail,
            Stage::Recipient => self.recipient,
            Stage::Data => self.data,
            Stage::Message => self.end,
        }
    }
}

impl Default for Waits {
    fn default() -> Self {
        Self::new()
    }
}

/// Carries `dialogue` to its end over a connection `dialer` makes to `host`
/// on `port`, waiting at each stage as `waits` says, by `clock` and
/// `timer`.
///
/// The connection opens as the dialogue's [`Opening`] says: TLS from the
/// first byte, or plain and turned to TLS in place where the dialogue asks
/// for STARTTLS. Nothing is read ahead of TLS, and no credential is written
/// before it unless the dialogue [allows cleartext](Dialogue::cleartext_allowed):
/// the dialogue refuses to, and the connection is held to the same rule
/// besides, so a server that strips STARTTLS from its offer is told nothing.
///
/// A credential bound to hosts signs in to those hosts alone: where the
/// host is not one of them, or the connection opens plain and stays so and
/// the binding takes no plain one, nothing is dialed. Every line written
/// after that goes to the host that was dialed, so the credential's lines
/// are held to it by this one check, `lunarlight_secret`'s judgement asked
/// of the dial.
///
/// Every wait runs from when the client spoke, and covers what it wrote
/// and the whole of the reply, however many reads that takes; the
/// greeting's runs from the dial. Each part of the message written is
/// timed apart, and the answer to it from when it is written whole.
///
/// It ends as the dialogue does: with the server's last reply to what was
/// asked, or why it was refused, saying `QUIT` either way and reading its
/// answer, whatever it is, within its own wait. Where the server sent what
/// is no dialogue, or the connection failed, it closes without a word.
///
/// # Errors
///
/// As [`Dialogue::receive`] refuses what the server said, and
/// [`Kind::Unanswered`](crate::Kind::Unanswered) where the connection could
/// not be made, broke off, was closed before a reply, or the server said
/// nothing within a wait, with [`Error::unanswered`] saying which. Where
/// that came after the whole message was written,
/// [`Error::perhaps_delivered`] says so. Where the credential is bound to
/// hosts and may not go to this one, it is refused before anything is
/// dialed, and the error's [`connection`](Error::connection) holds the
/// refusal that names the secret and the host.
pub async fn deliver<D, C, T>(
    dialer: &D,
    host: &str,
    port: u16,
    dialogue: Dialogue,
    waits: Waits,
    clock: &C,
    timer: &T,
) -> Result<Reply, Error>
where
    D: Dialer + ?Sized,
    C: Clock + ?Sized,
    T: Timer + ?Sized,
{
    let mut dialogue = dialogue;
    let dial = dial(host, port, &dialogue)?;
    let place = dial.place();
    // A connection that opens in TLS, or is turned to it before the
    // dialogue signs in, is secured by the time the credential is written.
    let secured = dialogue.opening() != Opening::Plain;
    let credential = dialogue.credential();
    if let Some(refused) = credential.and_then(|held| dial.misdirected(held, secured)) {
        let refused = SocketError::misdirecting(&place, refused);
        return Err(Error::unanswered_at(None, refused, false));
    }
    let time = Time { clock, timer };
    let greeting = time.wait(waits.greeting);
    let stream = match time.within(greeting.until, dialer.dial(dial.clone())).await {
        Some(Ok(stream)) => stream,
        Some(Err(error)) => return Err(Error::unanswered_at(None, error, false)),
        None => {
            let error = greeting.over(&place);
            return Err(Error::unanswered_at(Some(Stage::Greeting), error, false));
        }
    };
    let mut line = Line {
        stream: Guarded::stream(stream, &dial),
        place,
        time,
        written: false,
    };
    let outcome = line.converse(&mut dialogue, waits, greeting).await;
    match outcome {
        Ended::Quit(outcome) => {
            line.quit(waits.quit).await;
            outcome
        }
        Ended::Closed(error) => {
            line.close(waits.quit).await;
            Err(error)
        }
    }
}

/// The dial a dialogue opens its connection with.
fn dial(host: &str, port: u16, dialogue: &Dialogue) -> Result<Dial, Error> {
    let dial = match dialogue.opening() {
        Opening::Tls => Dial::tls(host, port),
        Opening::StartTls | Opening::Plain => Dial::plain(host, port),
    };
    let dial = dial.map_err(|why| {
        // The host is not quoted: it is no host, and could be anything.
        let given = SecretText::plain(format!("the host given, port {port},"));
        Error::unanswered_at(
            None,
            SocketError::new(UnansweredKind::Refused, &given, why),
            false,
        )
    })?;
    Ok(if dialogue.allows_cleartext() {
        dial.cleartext_allowed()
    } else {
        dial
    })
}

/// The caller's clock and timer, which every wait is by.
struct Time<'a, C: ?Sized, T: ?Sized> {
    clock: &'a C,
    timer: &'a T,
}

/// One wait: how long, and until when.
#[derive(Debug, Clone, Copy)]
struct Wait {
    length: Duration,
    until: Timestamp,
}

impl Wait {
    /// The connection to `place` timed out on it.
    fn over(self, place: &SecretText) -> SocketError {
        let why = format!("nothing came within {:?}", self.length);
        SocketError::new(UnansweredKind::TimedOut, place, why)
    }

    /// What work on the connection to `place` answered within it, or that
    /// it timed out where it answered nothing.
    fn kept<T>(
        self,
        answered: Option<Result<T, SocketError>>,
        place: &SecretText,
    ) -> Result<T, SocketError> {
        answered.unwrap_or_else(|| Err(self.over(place)))
    }
}

impl<C: Clock + ?Sized, T: Timer + ?Sized> Time<'_, C, T> {
    /// A wait of `length` from now.
    fn wait(&self, length: Duration) -> Wait {
        let now = self.clock.now();
        Wait {
            length,
            until: now.checked_add(length).unwrap_or(Timestamp::MAX),
        }
    }

    /// What `work` answers, where it does before `until`.
    async fn within<F: Future>(&self, until: Timestamp, work: F) -> Option<F::Output> {
        let left = until.duration_since(self.clock.now());
        let left = Duration::try_from(left).unwrap_or(Duration::ZERO);
        match first(work, self.timer.sleep(left)).await {
            Raced::One(answer) => Some(answer),
            Raced::Other(()) => None,
        }
    }
}

/// How a conversation ended: by the dialogue, which says `QUIT`, or
/// without a word.
enum Ended {
    Quit(Result<Reply, Error>),
    Closed(Error),
}

/// What a dialogue asks for once a reply is read whole: never to read
/// more, which [`Line::heard`] goes on doing until it asks for something
/// else.
enum Asked {
    Send(SecretText),
    StartTls,
    Quit(Result<Reply, Error>),
}

/// The connection a dialogue is carried over.
struct Line<'a, C: ?Sized, T: ?Sized> {
    stream: Guarded<Box<dyn DynStream>>,
    place: SecretText,
    time: Time<'a, C, T>,
    /// Whether the whole message was written, its last line among it.
    written: bool,
}

impl<C: Clock + ?Sized, T: Timer + ?Sized> Line<'_, C, T> {
    /// The dialogue, carried until it ends, the greeting waited for within
    /// `greeting`.
    async fn converse(&mut self, dialogue: &mut Dialogue, waits: Waits, greeting: Wait) -> Ended {
        let mut wait = greeting;
        loop {
            let text = match self.heard(dialogue, wait).await {
                Ok(Asked::Send(text)) => text,
                Ok(Asked::StartTls) => {
                    if let Err(error) = self.secure(waits.command).await {
                        return Ended::Closed(error);
                    }
                    dialogue.upgraded()
                }
                Ok(Asked::Quit(outcome)) => return Ended::Quit(outcome),
                Err(error) => return Ended::Closed(error),
            };
            let stage = dialogue.awaiting().unwrap_or(Stage::Hello);
            let sent = if stage == Stage::Message {
                self.message(&text, waits).await
            } else {
                let waited = self.time.wait(waits.of(stage));
                self.write(text, waited, stage).await.map(|()| waited)
            };
            match sent {
                Ok(waited) => wait = waited,
                Err(error) => return Ended::Closed(error),
            }
        }
    }

    /// What the dialogue asks for once the server's next reply is read
    /// whole, within `wait`.
    async fn heard(&mut self, dialogue: &mut Dialogue, wait: Wait) -> Result<Asked, Error> {
        let stage = dialogue.awaiting();
        let mut buffer = vec![0; MOST_READ];
        loop {
            let answered = self
                .time
                .within(wait.until, self.stream.read(&mut buffer))
                .await;
            let read = wait
                .kept(answered, &self.place)
                .map_err(|error| self.unanswered(stage, error))?;
            if read == 0 {
                let why = "the server closed the connection before its reply";
                let error = SocketError::new(UnansweredKind::Broken, &self.place, why);
                return Err(self.unanswered(stage, error));
            }
            let bytes = buffer.get(..read).unwrap_or_default();
            match dialogue.receive(bytes)? {
                Step::Receive => {}
                Step::Send(text) => return Ok(Asked::Send(text)),
                Step::StartTls => return Ok(Asked::StartTls),
                Step::Quit(outcome) => return Ok(Asked::Quit(outcome)),
            }
        }
    }

    /// `text`, written within `wait`, for `stage`.
    async fn write(&mut self, text: SecretText, wait: Wait, stage: Stage) -> Result<(), Error> {
        let answered = self.time.within(wait.until, self.stream.write(text)).await;
        wait.kept(answered, &self.place)
            .map_err(|error| self.unanswered(Some(stage), error))
    }

    /// The message `data` as `DATA` carries it, written a block at a time,
    /// each within the wait for a block; and the wait for its answer.
    async fn message(&mut self, data: &SecretText, waits: Waits) -> Result<Wait, Error> {
        let data = data.expose();
        for block in blocks(&data) {
            let wait = self.time.wait(waits.block);
            self.write(SecretText::plain(block), wait, Stage::Message)
                .await?;
        }
        self.written = true;
        Ok(self.time.wait(waits.end))
    }

    /// TLS in place, within `wait`.
    async fn secure(&mut self, wait: Duration) -> Result<(), Error> {
        let wait = self.time.wait(wait);
        let answered = self.time.within(wait.until, self.stream.start_tls()).await;
        wait.kept(answered, &self.place)
            .map_err(|error| self.unanswered(Some(Stage::StartTls), error))
    }

    /// `QUIT`, its answer read and let go, and the connection closed, all
    /// within `wait`: the outcome is known, and nothing the server says now
    /// changes it.
    async fn quit(&mut self, wait: Duration) {
        let wait = self.time.wait(wait);
        let quit = self.stream.write(SecretText::plain(QUIT));
        if let Some(Ok(())) = self.time.within(wait.until, quit).await {
            let mut replies = Replies::default();
            let mut buffer = vec![0; MOST_READ];
            while let Some(Ok(read @ 1..)) = self
                .time
                .within(wait.until, self.stream.read(&mut buffer))
                .await
            {
                replies.take(buffer.get(..read).unwrap_or_default());
                if !matches!(replies.reply(), Ok(None)) {
                    break;
                }
            }
        }
        self.closed(wait).await;
    }

    /// The connection closed without a word, within `wait`.
    async fn close(&mut self, wait: Duration) {
        let wait = self.time.wait(wait);
        self.closed(wait).await;
    }

    /// The connection closed, given up on where that takes past `wait`:
    /// nothing is said of how a close went, and nothing is left to do.
    async fn closed(&mut self, wait: Wait) {
        self.time.within(wait.until, self.stream.close()).await;
    }

    /// The connection failed as `error` says, waiting for `stage`.
    fn unanswered(&self, stage: Option<Stage>, error: SocketError) -> Error {
        Error::unanswered_at(stage, error, self.written)
    }
}

/// `data` in blocks of at most [`MOST_BLOCK_BYTES`] bytes, each ending where a line
/// does. A line is at most 1000 bytes with its CRLF, so a block holds at
/// least one; a line longer than a block is a block of its own.
fn blocks(data: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut start = 0_usize;
    let mut end = 0_usize;
    for line in data.split_inclusive("\r\n") {
        let next = end.saturating_add(line.len());
        if next.saturating_sub(start) > MOST_BLOCK_BYTES && end > start {
            blocks.extend(data.get(start..end));
            start = end;
        }
        end = next;
    }
    if end > start {
        blocks.extend(data.get(start..end));
    }
    blocks
}

#[cfg(test)]
mod tests;
