//! One SMTP session as values (RFC 5321): it hands out the bytes to send,
//! reads the bytes received, and asks for TLS where it needs it, so any
//! stream on any runtime carries it.

use lunarlight_idna::host::is_host_name;
use lunarlight_secret::{Secret, SecretText};

use crate::auth::{Auth, Mechanism};
use crate::error::{Error, Kind, Stage};
use crate::message::Envelope;
use crate::reply::{Replies, Reply};

/// The most bytes of a line of a message, its CRLF aside (RFC 5322 §2.1.1,
/// RFC 5321 §4.5.3.1.6).
pub const MOST_LINE: usize = 998;

/// What a client says to end a session, whatever came before: the bytes a
/// caller writes on [`Step::Quit`].
pub const QUIT: &str = "QUIT\r\n";

/// How a connection to a server is secured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Opening {
    /// TLS from the first byte, before the server greets.
    Tls,
    /// In the clear, upgraded in place by STARTTLS (RFC 3207), which the
    /// dialogue requires the server to offer.
    StartTls,
    /// In the clear throughout, as a relay on the local network is reached.
    /// No credential is sent over it unless the dialogue is told it may be.
    Plain,
}

impl Opening {
    /// The port a server takes it on where none is named: 465 for TLS from
    /// the first byte, 587 for submission upgraded in place (RFC 8314 §3.3,
    /// RFC 6409 §3.1), and 25 for a plain session.
    #[must_use]
    pub const fn port(self) -> u16 {
        match self {
            Self::Tls => 465,
            Self::StartTls => 587,
            Self::Plain => 25,
        }
    }
}

/// What a dialogue asks for next.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Step {
    /// Read more of what the server sends, and hand it to
    /// [`Dialogue::receive`].
    Receive,
    /// Write these bytes, then read what the server sends and hand it to
    /// [`Dialogue::receive`]. A line that carries a credential holds it as
    /// a secret, so this step's `Debug` shows none: the bytes leave through
    /// `SecretText::expose`.
    Send(SecretText),
    /// Begin TLS on the connection, in place, checking the server's
    /// certificate for its host, and then call [`Dialogue::secured`].
    /// Nothing more is read before TLS begins.
    StartTls,
    /// The dialogue is over: write [`QUIT`], read its reply if it is
    /// wanted, whatever it is, and close the connection. It ends with the
    /// server's last reply to what was asked, or why it was refused.
    Quit(Result<Reply, Error>),
}

impl Step {
    /// Every step's name, in the order of the variants: the same in every
    /// language, as the TypeScript package's `next` writes it.
    pub const NEXTS: [&str; 4] = ["receive", "send", "starttls", "quit"];

    /// What the caller does next, one of [`NEXTS`](Self::NEXTS): a binding
    /// names its cases by it, and so has no case for a step it does not
    /// know.
    #[must_use]
    pub const fn next(&self) -> &'static str {
        match self {
            Self::Receive => "receive",
            Self::Send(_) => "send",
            Self::StartTls => "starttls",
            Self::Quit(_) => "quit",
        }
    }
}

/// Where a session is: waiting for a reply to what it said, waiting for
/// TLS to begin, or ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    Waiting(Awaiting),
    Upgrading,
    Ended,
}

/// What a session waits for a reply to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Awaiting {
    Greeting,
    Hello,
    StartingTls,
    Authenticating,
    LoggingIn,
    Proving,
    Mail,
    Recipient(usize),
    Data,
    Sent,
}

/// A message a session sends: its envelope, its length as written, and its
/// bytes as `DATA` carries them.
#[derive(Debug, Clone)]
struct Errand {
    envelope: Envelope,
    length: usize,
    data: String,
}

/// One SMTP session, written without input or output (RFC 5321).
///
/// The server speaks first, so a caller connects, reads, and hands what it
/// read to [`receive`](Self::receive), and then does what each [`Step`]
/// says until [`Step::Quit`]. Where [`receive`](Self::receive) answers an
/// error, the server sent what is no dialogue, and the caller closes the
/// connection and says nothing more.
///
/// It greets with `EHLO`, upgrades to TLS where its [`Opening`] says so and
/// refuses a server that does not offer it, says `EHLO` again after TLS,
/// signs in where it is given an [`Auth`], and sends one message to every
/// recipient of its envelope or to none: where a server refuses one
/// recipient, nothing is sent, so a message never reaches some of those it
/// names and not the others. It names each failure by its stage and the
/// server's codes alone.
#[derive(Debug, Clone)]
pub struct Dialogue {
    hello: String,
    opening: Opening,
    auth: Option<Auth>,
    cleartext: bool,
    errand: Option<Errand>,
    replies: Replies,
    at: At,
    offered: Vec<String>,
    last: Option<Reply>,
}

impl Dialogue {
    /// A session greeting as `hello`, over a connection opened as
    /// `opening`, sending `message` in `envelope`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadHello`] where `hello` is neither a host name nor an
    /// address literal, and why `message` cannot be sent, as [`stuffed`]
    /// says.
    pub fn sending(
        hello: &str,
        opening: Opening,
        envelope: Envelope,
        message: &str,
    ) -> Result<Self, Error> {
        let data = stuffed(message)?;
        let mut dialogue = Self::probing(hello, opening)?;
        dialogue.errand = Some(Errand {
            envelope,
            length: message.len(),
            data,
        });
        Ok(dialogue)
    }

    /// A session greeting as `hello`, over a connection opened as
    /// `opening`, that signs in, where it is given an [`Auth`], and ends
    /// before `MAIL FROM`, sending nothing: whether a server takes a
    /// sign-in, asked without a message.
    ///
    /// # Errors
    ///
    /// [`Kind::BadHello`] where `hello` is neither a host name nor an
    /// address literal.
    pub fn probing(hello: &str, opening: Opening) -> Result<Self, Error> {
        if !is_host_name(hello) && !literal(hello) {
            return Err(Error::new(Kind::BadHello));
        }
        Ok(Self {
            hello: hello.to_owned(),
            opening,
            auth: None,
            cleartext: false,
            errand: None,
            replies: Replies::default(),
            at: At::Waiting(Awaiting::Greeting),
            offered: Vec::new(),
            last: None,
        })
    }

    /// The same session, signing in as `auth` says once the connection is
    /// secured.
    #[must_use]
    pub fn signing_in(self, auth: Auth) -> Self {
        Self {
            auth: Some(auth),
            ..self
        }
    }

    /// The same session, sending its credential over a connection that is
    /// not secured, as a test server or a relay behind the same wall is
    /// reached. Anyone on the way reads it.
    #[must_use]
    pub fn cleartext_allowed(self) -> Self {
        Self {
            cleartext: true,
            ..self
        }
    }

    /// What to do after `bytes`, the next the server sent.
    ///
    /// # Errors
    ///
    /// Where the server sent what is no dialogue: [`Kind::UnreadableReply`]
    /// and [`Kind::ReplyTooLong`] as [`Replies`] reads them,
    /// [`Kind::Injected`] where it sent more after its answer to STARTTLS,
    /// before TLS began (RFC 3207 §6), and [`Kind::OutOfTurn`] where it
    /// sent more than its reply to what was said, which the client did not
    /// ask for: the dialogue does not pipeline. [`Kind::Unasked`] where
    /// the dialogue waits for TLS or has ended. The caller closes the
    /// connection without a word.
    pub fn receive(&mut self, bytes: &[u8]) -> Result<Step, Error> {
        let At::Waiting(awaiting) = self.at else {
            return Err(Error::new(Kind::Unasked));
        };
        self.replies.take(bytes);
        let reply = match self.replies.reply() {
            Ok(Some(reply)) => reply,
            Ok(None) => return Ok(Step::Receive),
            Err(error) => return Err(self.ended(error)),
        };
        let step = self.next(&reply, awaiting);
        if self.replies.pending() {
            match step {
                Step::StartTls => return Err(self.ended(Error::new(Kind::Injected))),
                Step::Send(_) => return Err(self.ended(Error::new(Kind::OutOfTurn))),
                Step::Receive | Step::Quit(_) => {}
            }
        }
        if matches!(step, Step::Quit(_)) {
            self.at = At::Ended;
        }
        Ok(step)
    }

    /// What to do once TLS has begun on the connection, as
    /// [`Step::StartTls`] asked: greet the server again, as RFC 3207 §4.2
    /// says, forgetting what it offered in the clear.
    ///
    /// # Errors
    ///
    /// [`Kind::Unasked`] where the dialogue did not ask for TLS.
    pub fn secured(&mut self) -> Result<Step, Error> {
        if self.at != At::Upgrading {
            return Err(Error::new(Kind::Unasked));
        }
        Ok(Step::Send(self.upgraded()))
    }

    /// Its `EHLO` over TLS, begun where it asked for it, as a delivery that
    /// begins TLS on its [`Step::StartTls`] has.
    pub(crate) fn upgraded(&mut self) -> SecretText {
        self.opening = Opening::Tls;
        self.hello_line()
    }

    /// How the connection it is carried over opens.
    pub(crate) const fn opening(&self) -> Opening {
        self.opening
    }

    /// The credential it signs in with, where it signs in.
    pub(crate) fn credential(&self) -> Option<&Secret<String>> {
        self.auth.as_ref().map(Auth::credential)
    }

    /// Whether it may send its credential over a connection that is not
    /// secured.
    pub(crate) const fn allows_cleartext(&self) -> bool {
        self.cleartext
    }

    /// The stage whose reply it waits for, or whose TLS: none once it ended.
    pub(crate) const fn awaiting(&self) -> Option<Stage> {
        match self.at {
            At::Waiting(Awaiting::Greeting) => Some(Stage::Greeting),
            At::Waiting(Awaiting::Hello) => Some(Stage::Hello),
            At::Waiting(Awaiting::StartingTls) | At::Upgrading => Some(Stage::StartTls),
            At::Waiting(Awaiting::Authenticating | Awaiting::LoggingIn | Awaiting::Proving) => {
                Some(Stage::Auth)
            }
            At::Waiting(Awaiting::Mail) => Some(Stage::Mail),
            At::Waiting(Awaiting::Recipient(_)) => Some(Stage::Recipient),
            At::Waiting(Awaiting::Data) => Some(Stage::Data),
            At::Waiting(Awaiting::Sent) => Some(Stage::Message),
            At::Ended => None,
        }
    }

    fn ended(&mut self, error: Error) -> Error {
        self.at = At::Ended;
        error
    }

    fn next(&mut self, reply: &Reply, awaiting: Awaiting) -> Step {
        self.last = Some(reply.clone());
        match awaiting {
            Awaiting::Greeting => self.answered(reply, 220, Stage::Greeting, Self::ehlo),
            Awaiting::Hello => self.hello(reply),
            Awaiting::StartingTls => self.answered(reply, 220, Stage::StartTls, |session| {
                session.at = At::Upgrading;
                Step::StartTls
            }),
            Awaiting::Authenticating => self.authenticated(reply),
            Awaiting::LoggingIn => self.logged_in(reply),
            Awaiting::Proving => self.answered(reply, 235, Stage::Auth, Self::mail),
            Awaiting::Mail => {
                self.answered(reply, 250, Stage::Mail, |session| session.recipient(0))
            }
            Awaiting::Recipient(index) => self.recipient_answered(reply, index),
            Awaiting::Data => self.answered(reply, 354, Stage::Data, |session| {
                session.at = At::Waiting(Awaiting::Sent);
                let data = session
                    .errand
                    .as_ref()
                    .map(|errand| errand.data.clone())
                    .unwrap_or_default();
                Step::Send(SecretText::plain(data))
            }),
            Awaiting::Sent => self.answered(reply, 250, Stage::Message, Self::done),
        }
    }

    /// The session ended with what was asked done, on the last reply.
    fn done(&mut self) -> Step {
        Step::Quit(self.last.take().ok_or(Error::new(Kind::Unasked)))
    }

    fn ehlo(&mut self) -> Step {
        Step::Send(self.hello_line())
    }

    /// Its `EHLO`, after which it waits for the server's hello.
    fn hello_line(&mut self) -> SecretText {
        self.at = At::Waiting(Awaiting::Hello);
        self.offered.clear();
        SecretText::plain(format!("EHLO {}\r\n", self.hello))
    }

    fn hello(&mut self, reply: &Reply) -> Step {
        if reply.code() != 250 {
            return failed(reply, Stage::Hello);
        }
        self.offered = reply
            .lines()
            .iter()
            .skip(1)
            .map(|line| line.to_ascii_uppercase())
            .collect();
        if self.opening == Opening::StartTls {
            if !self.offers("STARTTLS") {
                return Step::Quit(Err(Error::at(Kind::NoStartTls, Stage::Hello)));
            }
            self.at = At::Waiting(Awaiting::StartingTls);
            return Step::Send(SecretText::plain("STARTTLS\r\n"));
        }
        self.authenticate()
    }

    fn offers(&self, keyword: &str) -> bool {
        self.offered
            .iter()
            .any(|line| line.split(' ').next() == Some(keyword))
    }

    fn mechanisms(&self) -> impl Iterator<Item = &str> {
        self.offered
            .iter()
            .filter_map(|line| {
                line.strip_prefix("AUTH ")
                    .or_else(|| line.strip_prefix("AUTH="))
            })
            .flat_map(|mechanisms| mechanisms.split(' '))
    }

    /// The most bytes the server takes in one message, where its `SIZE`
    /// names a bound (RFC 1870 §4); `SIZE 0` names none.
    fn size(&self) -> Option<usize> {
        self.offered.iter().find_map(|line| {
            let mut words = line.split(' ');
            if words.next() != Some("SIZE") {
                return None;
            }
            words.next()?.parse::<usize>().ok().filter(|most| *most > 0)
        })
    }

    fn authenticate(&mut self) -> Step {
        let Some(auth) = &self.auth else {
            return self.mail();
        };
        if self.opening == Opening::Plain && !self.cleartext {
            return Step::Quit(Err(Error::at(Kind::Cleartext, Stage::Auth)));
        }
        let mechanism = auth.mechanism();
        if !self.mechanisms().any(|offered| offered == mechanism.name()) {
            return Step::Quit(Err(Error::at(Kind::NoMechanism, Stage::Hello)));
        }
        self.at = At::Waiting(match mechanism {
            Mechanism::Plain => Awaiting::Proving,
            Mechanism::Login | Mechanism::Xoauth2 => Awaiting::Authenticating,
        });
        Step::Send(auth.first())
    }

    fn authenticated(&mut self, reply: &Reply) -> Step {
        let mechanism = self.auth.as_ref().map(Auth::mechanism);
        match (&self.auth, mechanism, reply.code()) {
            (_, _, 235) => self.mail(),
            (Some(auth), Some(Mechanism::Login), 334) => {
                let line = auth.username_line();
                self.at = At::Waiting(Awaiting::LoggingIn);
                Step::Send(line)
            }
            // A server that refuses a token answers 334 with what it
            // refused, and waits for an empty line before its 535.
            (_, Some(Mechanism::Xoauth2), 334) => {
                self.at = At::Waiting(Awaiting::Proving);
                Step::Send(SecretText::plain("\r\n"))
            }
            _ => failed(reply, Stage::Auth),
        }
    }

    fn logged_in(&mut self, reply: &Reply) -> Step {
        match (&self.auth, reply.code()) {
            (Some(auth), 334) => {
                let line = auth.password_line();
                self.at = At::Waiting(Awaiting::Proving);
                Step::Send(line)
            }
            _ => failed(reply, Stage::Auth),
        }
    }

    fn mail(&mut self) -> Step {
        let Some(errand) = &self.errand else {
            return self.done();
        };
        let length = errand.length;
        let most = self.size();
        if let Some(most) = most.filter(|most| length > *most) {
            return Step::Quit(Err(Error::too_large(length, most)));
        }
        let utf8 = errand.envelope.needs_utf8();
        if utf8 && !self.offers("SMTPUTF8") {
            return Step::Quit(Err(Error::at(Kind::NoSmtpUtf8, Stage::Hello)));
        }
        let utf8 = if utf8 { " SMTPUTF8" } else { "" };
        let size = most.map_or_else(String::new, |_| format!(" SIZE={length}"));
        let line = format!("MAIL FROM:<{}>{utf8}{size}\r\n", errand.envelope.from());
        self.at = At::Waiting(Awaiting::Mail);
        Step::Send(SecretText::plain(line))
    }

    fn recipient(&mut self, index: usize) -> Step {
        let to = self
            .errand
            .as_ref()
            .and_then(|errand| errand.envelope.to().get(index));
        if let Some(to) = to {
            let line = format!("RCPT TO:<{to}>\r\n");
            self.at = At::Waiting(Awaiting::Recipient(index));
            return Step::Send(SecretText::plain(line));
        }
        self.at = At::Waiting(Awaiting::Data);
        Step::Send(SecretText::plain("DATA\r\n"))
    }

    fn recipient_answered(&mut self, reply: &Reply, index: usize) -> Step {
        if matches!(reply.code(), 250 | 251) {
            return self.recipient(index.saturating_add(1));
        }
        Step::Quit(Err(refusal(reply, Stage::Recipient).recipient_at(index)))
    }

    /// The step `then` gives where `reply` is `code`; the session ended for
    /// it else.
    fn answered(
        &mut self,
        reply: &Reply,
        code: u16,
        stage: Stage,
        then: impl FnOnce(&mut Self) -> Step,
    ) -> Step {
        if reply.code() == code {
            then(self)
        } else {
            failed(reply, stage)
        }
    }
}

/// Ends the session for `reply`, not the one asked for at `stage`: a
/// transient failure where it is one, a refusal else.
fn failed(reply: &Reply, stage: Stage) -> Step {
    Step::Quit(Err(refusal(reply, stage)))
}

/// The error `reply` gives at `stage`: transient where the server asks to
/// be tried again, refused where it does not.
fn refusal(reply: &Reply, stage: Stage) -> Error {
    let kind = if reply.transient() {
        Kind::Transient
    } else {
        Kind::Refused
    };
    Error::at(kind, stage).answered(reply.code(), reply.enhanced())
}

/// Whether `text` is an address literal, `[192.0.2.1]` or `[IPv6:…]`
/// (RFC 5321 §4.1.3), which a client greets with where it has no name.
fn literal(text: &str) -> bool {
    text.strip_prefix('[')
        .and_then(|text| text.strip_suffix(']'))
        .is_some_and(|inside| {
            !inside.is_empty()
                && inside
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b':'))
        })
}

/// `message` as `DATA` carries it: each line that starts with a dot
/// written with one more, the last line ended, and the line `.` after it
/// (RFC 5321 §4.5.2).
///
/// # Errors
///
/// [`Kind::BareLineEnd`] where `message` holds a CR or an LF that is not
/// part of a CRLF pair, which one server reads as a line's end and another
/// does not, so that a message could end early on one and smuggle another
/// after it; and [`Kind::LineTooLong`] where a line is longer than
/// [`MOST_LINE`] bytes.
pub fn stuffed(message: &str) -> Result<String, Error> {
    let mut out = String::with_capacity(message.len().saturating_add(8));
    for line in message.split_inclusive("\r\n") {
        let bare = line.strip_suffix("\r\n").unwrap_or(line);
        if bare.contains(['\r', '\n']) {
            return Err(Error::new(Kind::BareLineEnd));
        }
        if bare.len() > MOST_LINE {
            return Err(Error::new(Kind::LineTooLong));
        }
        if line.starts_with('.') {
            out.push('.');
        }
        out.push_str(line);
    }
    if !out.is_empty() && !out.ends_with("\r\n") {
        out.push_str("\r\n");
    }
    out.push_str(".\r\n");
    Ok(out)
}

#[cfg(test)]
mod tests;
