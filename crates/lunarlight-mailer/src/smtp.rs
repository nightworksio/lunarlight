//! Mail sent to an SMTP server, over a connection the host dials.

use std::fmt;

use lunarlight_clock::{Clock, Timer};
use lunarlight_mail::{Auth, Dialogue, Opening, Waits, deliver};
use lunarlight_socket::{Dial, Dialer};

use crate::error::{MailError, MailErrorKind};
use crate::transport::{Carried, Outgoing, Transport};

/// What [`Carried::by`] names a mail an SMTP server took.
pub const SMTP: &str = "smtp";

/// An SMTP server mail is submitted to: its host and port, how the
/// connection to it is secured, the name the client greets it with, how
/// it signs in, and how long it waits at each stage.
///
/// It holds no connection: [`over`](Self::over) hands it the host's
/// dialer, clock and timer, and is the transport. Its `Debug` shows the
/// credential as the secret's redaction.
///
/// ```
/// use lunarlight_mailer::{Auth, Mailbox, Mailer, Opening, Smtp};
/// use lunarlight_secret::Secret;
/// use lunarlight_testkit::{StoppedClock, FakeRandom, StoppedTimer, ScriptedDialer};
///
/// let password = Secret::named("SMTP_PASSWORD", "app-password".to_owned());
/// let server = Smtp::new("smtp.notes.example", Opening::StartTls, "app.notes.example")?
///     .signing_in(Auth::plain("notes", password)?);
/// assert!(!format!("{server:?}").contains("app-password"));
///
/// // The host hands over its dialer, clock, timer and random bytes.
/// let (dialer, clock) = (ScriptedDialer::default(), StoppedClock::default());
/// let transport = server.over(&dialer, clock.clone(), StoppedTimer::new(&clock));
/// let mailer = Mailer::new(
///     Mailbox::parse("Notes <hello@notes.example>")?,
///     "notes.example",
///     transport,
///     clock,
///     FakeRandom::seeded(7),
/// )?;
/// assert_eq!(mailer.most_bytes(), 1024 * 1024);
/// assert_eq!(dialer.finish(), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Smtp {
    host: String,
    port: u16,
    opening: Opening,
    hello: String,
    auth: Option<Auth>,
    waits: Waits,
}

impl Smtp {
    /// The server at `host`, reached as `opening` says on the port a
    /// server takes such a connection on, greeted as `hello`, the name of
    /// the machine that sends: TLS from the first byte on 465, STARTTLS
    /// on 587, or a plain session on 25, as a relay on the local network
    /// is reached. It waits as RFC 5321 asks, and signs in as nobody.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::BadServer`] where `host` is neither a host name
    /// nor an address, or `hello` neither a host name nor an address
    /// literal.
    pub fn new(host: &str, opening: Opening, hello: &str) -> Result<Self, MailError> {
        // Held to what a dial and a dialogue take, so that a server no
        // mail could be sent to is refused as the application starts.
        let port = opening.port();
        if Dial::plain(host, port).is_err() {
            return Err(MailError::new(MailErrorKind::BadServer));
        }
        Dialogue::probing(hello, opening)
            .map_err(|refused| MailError::said(MailErrorKind::BadServer, refused))?;
        Ok(Self {
            host: host.to_owned(),
            port,
            opening,
            hello: hello.to_owned(),
            auth: None,
            waits: Waits::new(),
        })
    }

    /// The same server, taking the connection on `port`.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::BadServer`] where `port` is 0, which nothing
    /// listens on.
    pub fn port(self, port: u16) -> Result<Self, MailError> {
        if port == 0 {
            return Err(MailError::new(MailErrorKind::BadServer));
        }
        Ok(Self { port, ..self })
    }

    /// The same server, signing in as `auth` says once the connection is
    /// secured. The credential is a secret, and one bound to hosts signs
    /// in to those hosts alone: `lunarlight-mail` dials no other with it.
    ///
    /// Over a plain session no credential is sent: the mail is refused
    /// before one is written.
    #[must_use]
    pub fn signing_in(self, auth: Auth) -> Self {
        Self {
            auth: Some(auth),
            ..self
        }
    }

    /// The same server, waited for at each stage as `waits` says: for a
    /// host that ends any work running past a short limit.
    #[must_use]
    pub fn waits(self, waits: Waits) -> Self {
        Self { waits, ..self }
    }

    /// The transport that sends to it over a connection `dialer` makes,
    /// each wait kept by `clock` and `timer`: the host's own, its dialer
    /// one of `lunarlight-egress`'s, which holds every connection to the
    /// application's policy.
    #[must_use]
    pub fn over<D, C, T>(self, dialer: D, clock: C, timer: T) -> OverSmtp<D, C, T> {
        OverSmtp {
            server: self,
            dialer,
            clock,
            timer,
        }
    }
}

/// An [`Smtp`] server over the host's dialer, clock and timer: the
/// transport of a host that opens connections.
///
/// Its `Debug` shows the server and none of the ports.
pub struct OverSmtp<D, C, T> {
    server: Smtp,
    dialer: D,
    clock: C,
    timer: T,
}

impl<D, C, T> fmt::Debug for OverSmtp<D, C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OverSmtp")
            .field("server", &self.server)
            .finish_non_exhaustive()
    }
}

impl<D: Dialer, C: Clock, T: Timer> Transport for OverSmtp<D, C, T> {
    async fn carry(&self, outgoing: Outgoing) -> Result<Carried, MailError> {
        let unsent = |refused| MailError::said(MailErrorKind::Undelivered, refused);
        let Smtp {
            host,
            port,
            opening,
            hello,
            auth,
            waits,
        } = &self.server;
        let (message, envelope) = outgoing.into_written().into_parts();
        let dialogue = Dialogue::sending(hello, *opening, envelope, &message).map_err(unsent)?;
        let dialogue = match auth {
            Some(auth) => dialogue.signing_in(auth.clone()),
            None => dialogue,
        };
        let (dialer, clock, timer) = (&self.dialer, &self.clock, &self.timer);
        deliver(dialer, host, *port, dialogue, *waits, clock, timer)
            .await
            .map_err(unsent)?;
        Ok(Carried::new(SMTP))
    }
}

#[cfg(test)]
mod tests;
