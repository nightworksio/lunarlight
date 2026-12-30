//! `Lunarlight\Mail\Dialogue`, one SMTP session that does no I/O, the
//! `Step` it asks for next, and the `Auth` it signs in with, over the
//! crate's. The connection is the caller's: it writes each line a step
//! holds, begins TLS where a step asks, and hands each reply to the
//! dialogue.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::{Envelope, MailError, Reply};
use crate::failure;
use crate::http::held;
use crate::secret::{Secret, SecretText};
use crate::thrown::{made_by_factories, never_made, unmade_object};

/// How a connection to a server is secured, by the name each has in every
/// language.
#[php_enum]
#[php(name = "Lunarlight\\Mail\\Opening")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    /// TLS from the first byte, before the server greets.
    #[php(value = "tls")]
    Tls,
    /// In the clear, upgraded in place by STARTTLS (RFC 3207), which the
    /// dialogue requires the server to offer.
    #[php(value = "starttls")]
    StartTls,
    /// In the clear throughout, as a relay on the local network is reached.
    /// No credential is sent over it unless the dialogue is told it may be.
    #[php(value = "plain")]
    Plain,
}

impl Opening {
    /// The crate's opening.
    const fn read(self) -> lunarlight_mail::Opening {
        match self {
            Self::Tls => lunarlight_mail::Opening::Tls,
            Self::StartTls => lunarlight_mail::Opening::StartTls,
            Self::Plain => lunarlight_mail::Opening::Plain,
        }
    }
}

/// A SASL mechanism a dialogue signs in by, as `AUTH` and `EHLO` name it.
#[php_enum]
#[php(name = "Lunarlight\\Mail\\Mechanism")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mechanism {
    /// `PLAIN` (RFC 4616), the user name and the password in the first
    /// line.
    #[php(value = "PLAIN")]
    Plain,
    /// `LOGIN`, the user name and the password each when the server asks.
    #[php(value = "LOGIN")]
    Login,
    /// `XOAUTH2`, the user name and an OAuth 2.0 access token, as Google's
    /// and Microsoft's servers take them.
    #[php(value = "XOAUTH2")]
    Xoauth2,
}

/// What a dialogue asks for next, by the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Mail\\Next")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Read more of what the server sends, and hand it to `receive()`.
    #[php(value = "receive")]
    Receive,
    /// Write `line()`, then read what the server sends and hand it to
    /// `receive()`.
    #[php(value = "send")]
    Send,
    /// Begin TLS on the connection, in place, checking the server's
    /// certificate for its host, and then call `secured()`. Nothing more is
    /// read before TLS begins.
    #[php(value = "starttls")]
    StartTls,
    /// The dialogue is over: write `Dialogue::QUIT`, read its reply if it
    /// is wanted, and close the connection. It ended with `$reply`, the
    /// server's last reply to what was asked, or `$error`.
    #[php(value = "quit")]
    Quit,
}

/// How a session signs in, once the connection is secured: a mechanism, a
/// user name, and a password or a token, which no printing shows. Only its
/// static methods make one.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Auth")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Auth(Option<lunarlight_mail::Auth>);

#[php_impl]
impl Auth {
    /// `AUTH PLAIN` as `username` with `password` (RFC 4616).
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_credentials` where either holds a NUL, and a
    /// `ValueError` where `password` is not UTF-8.
    #[php(sensitive(password))]
    pub fn plain(username: &str, password: &Secret) -> Result<Self, PhpException> {
        signing(lunarlight_mail::Auth::plain(username, password.text()?))
    }

    /// `AUTH LOGIN` as `username` with `password`.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_credentials` where either is empty, and a
    /// `ValueError` where `password` is not UTF-8.
    #[php(sensitive(password))]
    pub fn login(username: &str, password: &Secret) -> Result<Self, PhpException> {
        signing(lunarlight_mail::Auth::login(username, password.text()?))
    }

    /// `AUTH XOAUTH2` as `username` with the access token `token`.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_credentials` where either holds a `\x01`, and
    /// a `ValueError` where `token` is not UTF-8.
    #[php(sensitive(token))]
    pub fn xoauth2(username: &str, token: &Secret) -> Result<Self, PhpException> {
        signing(lunarlight_mail::Auth::xoauth2(username, token.text()?))
    }

    /// The mechanism.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension, or names a
    /// mechanism PHP has no case for yet, which no build of the extension's
    /// own crate does: it is made before it is known to be needed, as a
    /// closure for it would be code no mechanism runs.
    #[php(getter)]
    pub fn get_mechanism(&self) -> Result<Mechanism, PhpException> {
        let name = held(self.0.as_ref())?.mechanism().name();
        let unknown = failure::uncased(name);
        Mechanism::try_from(name).or(Err(unknown))
    }

    /// The user name.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    #[php(getter)]
    pub fn get_username(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.username().to_owned())
    }
}

/// `made`, as PHP holds it.
///
/// # Errors
///
/// Its refusal, as a `MailError`.
fn signing(
    made: Result<lunarlight_mail::Auth, lunarlight_mail::Error>,
) -> Result<Auth, PhpException> {
    made.map(|auth| Auth(Some(auth))).map_err(MailError::thrown)
}

/// What a dialogue asks for next, by its `$next`: `$reply` and `$error` are
/// `null` but where it ended. A line may carry a credential, so it leaves
/// through `line()` as a `SecretText`.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Step")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Step {
    next: Next,
    step: lunarlight_mail::Step,
}

#[php_impl]
impl Step {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// What to do.
    #[php(getter)]
    pub fn get_next(&self) -> Next {
        self.next
    }

    /// The server's last reply to what was asked, where the dialogue ended
    /// with what was asked done.
    #[php(getter)]
    pub fn get_reply(&self) -> Option<Reply> {
        let lunarlight_mail::Step::Quit(Ok(reply)) = &self.step else {
            return None;
        };
        Some(Reply(reply.clone()))
    }

    /// Why the dialogue ended, where it ended refused.
    ///
    /// # Errors
    ///
    /// As a `MailError` is made.
    #[php(getter)]
    pub fn get_error(&self) -> Result<Option<Zval>, PhpException> {
        let lunarlight_mail::Step::Quit(Err(refusal)) = &self.step else {
            return Ok(None);
        };
        MailError::object(refusal.clone()).map(Some)
    }

    /// The bytes to write, where the step sends: a line that signs in holds
    /// its credential as a secret.
    pub fn line(&self) -> Option<SecretText> {
        let lunarlight_mail::Step::Send(line) = &self.step else {
            return None;
        };
        Some(SecretText(line.clone()))
    }
}

impl Step {
    /// `step`, as PHP holds it.
    ///
    /// # Errors
    ///
    /// An `Error` that names a step PHP has no case for yet, which no build
    /// of the extension's own crate makes: it is made before it is known to
    /// be needed, as a closure for it would be code no step runs.
    fn of(step: lunarlight_mail::Step) -> Result<Self, PhpException> {
        let unknown = failure::uncased(step.next());
        let next = Next::try_from(step.next()).or(Err(unknown))?;
        Ok(Self { next, step })
    }
}

/// One SMTP session, written without input or output (RFC 5321). The
/// server speaks first, so a caller connects, reads, and hands what it read
/// to `receive()`, and then does what each `Step` says until it is `quit`.
/// Where `receive()` throws, the server sent what is no dialogue, and the
/// caller closes the connection and says nothing more. It holds the
/// credential it signs in with and the message it sends, and shows
/// neither. Only its static methods make one.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Dialogue")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Dialogue(Option<lunarlight_mail::Dialogue>);

#[php_impl]
impl Dialogue {
    /// What a client says to end a session, whatever came before: the bytes
    /// a caller writes as a dialogue quits.
    const QUIT: &'static str = lunarlight_mail::QUIT;

    /// A session greeting as `hello`, over a connection opened as
    /// `opening`, sending `message`, as written, in `envelope`.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_hello` where `hello` is neither a host name
    /// nor an address literal, and why `message` cannot be sent, as
    /// `Mail::stuffed()` says.
    #[php(sensitive(message))]
    pub fn sending(
        hello: &str,
        opening: Opening,
        envelope: &Envelope,
        message: &str,
    ) -> Result<Self, PhpException> {
        let envelope = envelope.0.clone();
        let made = lunarlight_mail::Dialogue::sending(hello, opening.read(), envelope, message);
        made.map(|dialogue| Self(Some(dialogue)))
            .map_err(MailError::thrown)
    }

    /// A session greeting as `hello`, over a connection opened as
    /// `opening`, that signs in, where it is given an `Auth`, and ends
    /// before `MAIL FROM`, sending nothing: whether a server takes a
    /// sign-in, asked without a message.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_hello` where `hello` is neither a host name
    /// nor an address literal.
    pub fn probing(hello: &str, opening: Opening) -> Result<Self, PhpException> {
        let made = lunarlight_mail::Dialogue::probing(hello, opening.read());
        made.map(|dialogue| Self(Some(dialogue)))
            .map_err(MailError::thrown)
    }

    /// The port a server takes `opening` on where none is named: 465 for
    /// TLS from the first byte, 587 for submission upgraded in place, and
    /// 25 for a plain session.
    pub fn port(opening: Opening) -> i64 {
        i64::from(opening.read().port())
    }

    /// The same session, signing in as `auth` says once the connection is
    /// secured.
    ///
    /// # Errors
    ///
    /// An `Error` where either was not made by the extension.
    pub fn signing_in(&self, auth: &Auth) -> Result<Self, PhpException> {
        let auth = held(auth.0.as_ref())?.clone();
        let dialogue = held(self.0.as_ref())?.clone().signing_in(auth);
        Ok(Self(Some(dialogue)))
    }

    /// The same session, sending its credential over a connection that is
    /// not secured, as a test server or a relay behind the same wall is
    /// reached. Anyone on the way reads it.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub fn cleartext_allowed(&self) -> Result<Self, PhpException> {
        let dialogue = held(self.0.as_ref())?.clone().cleartext_allowed();
        Ok(Self(Some(dialogue)))
    }

    /// What to do after `bytes`, the next the server sent.
    ///
    /// # Errors
    ///
    /// A `MailError` where the server sent what is no dialogue:
    /// `unreadable_reply`, `reply_too_long`, `injected` where it sent more
    /// after its answer to STARTTLS before TLS began, and `out_of_turn`
    /// where it sent more than its reply; `unasked` where the dialogue
    /// waits for TLS or has ended. The caller closes the connection without
    /// a word.
    #[php(sensitive(bytes))]
    pub fn receive(&mut self, bytes: BinarySlice<u8>) -> Result<Step, PhpException> {
        let step = self.held_mut()?.receive(bytes.into());
        Step::of(step.map_err(MailError::thrown)?)
    }

    /// What to do once TLS has begun on the connection, as a step asked:
    /// greet the server again, forgetting what it offered in the clear.
    ///
    /// # Errors
    ///
    /// A `MailError` of `unasked` where the dialogue did not ask for TLS.
    pub fn secured(&mut self) -> Result<Step, PhpException> {
        let step = self.held_mut()?.secured();
        Step::of(step.map_err(MailError::thrown)?)
    }
}

impl Dialogue {
    /// The crate's dialogue, to be driven.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    fn held_mut(&mut self) -> Result<&mut lunarlight_mail::Dialogue, PhpException> {
        self.0.as_mut().ok_or_else(unmade_object)
    }
}
