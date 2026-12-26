//! A mailer set up by its program's environment: which service takes its
//! mail, whom it is from and the credential, each a variable of its own.

use std::fmt;

use lunarlight_clock::{Clock, Timer};
use lunarlight_http::Http;
use lunarlight_mail::vendors::Api;
use lunarlight_mail::{Auth, Mailbox, Opening};
use lunarlight_rand::Random;
use lunarlight_secret::{Secret, Secrets};
use lunarlight_settings::{Fault, Reader};
use lunarlight_socket::Dialer;

use crate::apis::Apis;
use crate::mailer::{Mailer, identifies};
use crate::smtp::Smtp;
use crate::transport::DynTransport;

const MAIL_THROUGH: &str = "MAIL_THROUGH";
const MAIL_FROM: &str = "MAIL_FROM";
const MAIL_REPLY_TO: &str = "MAIL_REPLY_TO";
const MAIL_DOMAIN: &str = "MAIL_DOMAIN";
const SMTP_HOST: &str = "SMTP_HOST";
const SMTP_PORT: &str = "SMTP_PORT";
const SMTP_SECURITY: &str = "SMTP_SECURITY";
const SMTP_USERNAME: &str = "SMTP_USERNAME";
const SMTP_PASSWORD: &str = "SMTP_PASSWORD";
const POSTMARK_TOKEN: &str = "POSTMARK_TOKEN";
const RESEND_API_KEY: &str = "RESEND_API_KEY";
const MAILGUN_API_KEY: &str = "MAILGUN_API_KEY";
const MAILGUN_DOMAIN: &str = "MAILGUN_DOMAIN";
const MAILGUN_BASE: &str = "MAILGUN_BASE";

/// What a [`MAIL_FROM`] has to be.
const MAILBOX: &str = "one address, with or without a name, such as Notes <hello@notes.example>";

/// What a domain and a server's host have to be.
const HOST: &str = "a host name, such as notes.example";

/// What a [`SMTP_PORT`] has to be.
const PORT: &str = "a port, from 1 to 65535";

/// What a [`SMTP_SECURITY`] has to be.
const SECURITY: &str = "tls, starttls or none";

/// What a [`SMTP_SECURITY`] has to be where there is a password.
const SECURED: &str = "tls or starttls, and a password is sent over no other";

/// What a user name and a password have to be.
const TEXT: &str = "text without a NUL";

/// What a provider's key has to be.
const KEY: &str = "a key as the provider writes one, with no space or line end";

/// What a [`MAILGUN_BASE`] has to be.
const BASE: &str = "an https address, such as https://api.eu.mailgun.net";

/// The host a server is checked with where the mail's own domain is not
/// known, which is a fault of its own.
const UNKNOWN: &str = "localhost";

/// A transport of any kind, as a mailer whose environment chose it holds
/// one.
pub type AnyTransport = Box<dyn DynTransport + Send>;

/// What makes a transport of an SMTP server, holding the host's ports.
type OverServer = Box<dyn FnOnce(Smtp) -> AnyTransport + Send>;

/// What makes a transport of a provider's API, holding the host's client.
type OverApi = Box<dyn FnOnce(Api) -> AnyTransport + Send>;

/// What a program can send mail through, of which its environment names one:
/// an SMTP server, over the connections its host opens, a provider's API,
/// over its host's HTTP client, or either.
///
/// What the program does not name here it cannot be set up to use, and is
/// not built into it: a host that opens no connection names
/// [`api`](Self::api) alone.
///
/// [`mailer`](Self::mailer) reads these variables, and none that the way
/// `MAIL_THROUGH` names has no use for:
///
/// | Variable | What it is |
/// |---|---|
/// | `MAIL_THROUGH` | `smtp`, `postmark`, `resend` or `mailgun` |
/// | `MAIL_FROM` | whom the mail is from |
/// | `MAIL_REPLY_TO` | where replies go, where that is elsewhere |
/// | `MAIL_DOMAIN` | the domain messages' ids are written at, and a server is greeted as: that of `MAIL_FROM` unless it is set |
/// | `SMTP_HOST` | the server |
/// | `SMTP_SECURITY` | `tls`, from the first byte, unless it is set; `starttls`; or `none` |
/// | `SMTP_PORT` | 465, 587 or 25, by that security, unless it is set |
/// | `SMTP_USERNAME`, `SMTP_PASSWORD` | whom to sign in as, both or neither |
/// | `POSTMARK_TOKEN` | Postmark's server token |
/// | `RESEND_API_KEY` | Resend's key |
/// | `MAILGUN_API_KEY`, `MAILGUN_DOMAIN` | Mailgun's key and the domain it sends as |
/// | `MAILGUN_BASE` | the region's address, where it is not the United States' |
///
/// Microsoft Graph and Gmail are not among them: each takes a token that
/// lasts an hour, which no variable holds for a program that runs longer.
/// Amazon SES is reached by its SMTP interface. A program that needs more of
/// a server or a provider than these say builds its [`Mailer`] in code.
///
/// ```
/// use lunarlight_mailer::Ways;
/// use lunarlight_secret::EnvSecrets;
/// use lunarlight_settings::Reader;
/// use lunarlight_testkit::{
///     FakeClock, FakeRandom, FakeTimer, ScriptedDialer, ScriptedHttp, answered,
/// };
///
/// let set = [
///     ("MAIL_THROUGH", "smtp"),
///     ("MAIL_FROM", "Notes <hello@notes.example>"),
///     ("SMTP_PORT", "mail"),
///     ("WORKERS", "4"),
/// ];
/// let set = set.map(|(name, value)| (name.to_owned(), value.to_owned()));
/// let secrets = EnvSecrets::from_vars(set);
///
/// // The host hands over its client, dialer, clock, timer and random bytes.
/// let clock = FakeClock::default();
/// let timer = FakeTimer::new(&clock);
/// let ways = Ways::api(ScriptedHttp::default())
///     .or_smtp(ScriptedDialer::default(), clock.clone(), timer);
///
/// // The mailer is one more of the program's settings, told of with them.
/// let mut from = Reader::new(&secrets);
/// let workers = answered(from.needed::<u8>("WORKERS"))?;
/// let listen = answered(from.needed::<std::net::SocketAddr>("LISTEN"))?;
/// let mailer = answered(ways.mailer(&mut from, clock, FakeRandom::seeded(7)))?;
/// let refused = from.finish(|| Ok((workers?, listen?, mailer?)));
/// assert_eq!(
///     refused.err().map(|error| error.to_string()).as_deref(),
///     Some(
///         "3 settings cannot be used: \
///          LISTEN is missing; \
///          SMTP_PORT is not a port, from 1 to 65535; \
///          SMTP_HOST is missing"
///     )
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Ways {
    smtp: Option<OverServer>,
    api: Option<OverApi>,
}

/// Which of the two it can.
impl fmt::Debug for Ways {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ways")
            .field("smtp", &self.smtp.is_some())
            .field("api", &self.api.is_some())
            .finish()
    }
}

/// A way `MAIL_THROUGH` names, with what makes a transport of it.
enum Way {
    Smtp(OverServer),
    Postmark(OverApi),
    Resend(OverApi),
    Mailgun(OverApi),
}

impl Ways {
    /// A provider's API, each request sent through `http`, one of
    /// `lunarlight-egress`'s clients, held to the program's policy.
    #[must_use]
    pub fn api(http: impl Http + Send + 'static) -> Self {
        Self {
            smtp: None,
            api: Some(over_api(http)),
        }
    }

    /// An SMTP server, over a connection `dialer` makes, one of
    /// `lunarlight-egress`'s, each wait kept by `clock` and `timer`.
    #[must_use]
    pub fn smtp(
        dialer: impl Dialer + Send + 'static,
        clock: impl Clock + Send + 'static,
        timer: impl Timer + Send + 'static,
    ) -> Self {
        Self {
            smtp: Some(over_server(dialer, clock, timer)),
            api: None,
        }
    }

    /// The same, or a provider's API, as [`api`](Self::api) says.
    #[must_use]
    pub fn or_api(self, http: impl Http + Send + 'static) -> Self {
        Self {
            api: Some(over_api(http)),
            ..self
        }
    }

    /// The same, or an SMTP server, as [`smtp`](Self::smtp) says.
    #[must_use]
    pub fn or_smtp(
        self,
        dialer: impl Dialer + Send + 'static,
        clock: impl Clock + Send + 'static,
        timer: impl Timer + Send + 'static,
    ) -> Self {
        Self {
            smtp: Some(over_server(dialer, clock, timer)),
            ..self
        }
    }

    /// The mailer the program's settings describe, each asked of `settings`,
    /// the reader of the program's others. Its mail is dated by `clock` and
    /// known by ids drawn from `random`.
    ///
    /// Each credential stays the secret the reader answered it as, of its
    /// variable's name.
    ///
    /// # Errors
    ///
    /// The first [`Fault`] there is. The reader keeps every one, each by its
    /// variable's name and what it has to be, and none by its value, and
    /// tells them all at its [`finish`](Reader::finish).
    pub async fn mailer<S, C, R>(
        self,
        settings: &mut Reader<'_, S>,
        clock: C,
        random: R,
    ) -> Result<Mailer<AnyTransport, C, R>, Fault>
    where
        S: Secrets + ?Sized,
        C: Clock,
        R: Random,
    {
        let mut settings = Settings { from: settings };
        let through = self.through();
        let way = settings.needed(MAIL_THROUGH, through, |text| self.way(text));
        let way = way.await;
        let sender = settings.needed(MAIL_FROM, MAILBOX, mailbox).await;
        let reply_to = settings.optional(MAIL_REPLY_TO, MAILBOX, mailbox).await;
        let domain = settings.domain(&sender).await;
        let hello = domain.as_deref().unwrap_or(UNKNOWN);
        let transport = match way {
            Ok(Way::Smtp(over)) => settings.server(hello).await.map(over),
            Ok(Way::Postmark(over)) => settings.postmark().await.map(over),
            Ok(Way::Resend(over)) => settings.resend(hello).await.map(over),
            Ok(Way::Mailgun(over)) => settings.mailgun().await.map(over),
            Err(fault) => Err(fault),
        };
        let mailer = Mailer::at(sender?, &domain?, transport?, clock, random);
        Ok(match reply_to? {
            Some(mailbox) => mailer.reply_to(mailbox),
            None => mailer,
        })
    }

    /// The way `text` names, where the program can send so.
    fn way(self, text: &Secret<String>) -> Option<Way> {
        match text.expose().as_str() {
            "smtp" => self.smtp.map(Way::Smtp),
            "postmark" => self.api.map(Way::Postmark),
            "resend" => self.api.map(Way::Resend),
            "mailgun" => self.api.map(Way::Mailgun),
            _ => None,
        }
    }

    /// What a `MAIL_THROUGH` has to be in this program.
    const fn through(&self) -> &'static str {
        match (&self.smtp, &self.api) {
            (Some(_), None) => "smtp, the one way this program sends mail",
            (None, _) => "postmark, resend or mailgun, the ways this program sends mail",
            (Some(_), Some(_)) => {
                "smtp, postmark, resend or mailgun, the ways this program sends mail"
            }
        }
    }
}

/// What makes a transport of a server over the host's ports.
fn over_server(
    dialer: impl Dialer + Send + 'static,
    clock: impl Clock + Send + 'static,
    timer: impl Timer + Send + 'static,
) -> OverServer {
    Box::new(move |server: Smtp| -> AnyTransport { Box::new(server.over(dialer, clock, timer)) })
}

/// What makes a transport of a provider's API over the host's client.
fn over_api(http: impl Http + Send + 'static) -> OverApi {
    Box::new(move |api: Api| -> AnyTransport { Box::new(Apis::one(api, http)) })
}

/// The mailbox `text` writes.
fn mailbox(text: &Secret<String>) -> Option<Mailbox> {
    Mailbox::parse(text.expose()).ok()
}

/// The security `text` names.
fn opening(text: &str) -> Option<Opening> {
    match text {
        "tls" => Some(Opening::Tls),
        "starttls" => Some(Opening::StartTls),
        "none" => Some(Opening::Plain),
        _ => None,
    }
}

/// The settings of a mailer, asked one after another of the reader of a
/// program's.
struct Settings<'r, 's, S: ?Sized> {
    from: &'r mut Reader<'s, S>,
}

impl<S: Secrets + ?Sized> Settings<'_, '_, S> {
    /// What `take` makes of the variable `name`, which has to be set, and is
    /// not `expects` where it makes nothing of it.
    async fn needed<T>(
        &mut self,
        name: &str,
        expects: &'static str,
        take: impl FnOnce(&Secret<String>) -> Option<T>,
    ) -> Result<T, Fault> {
        let text = self.from.needed::<Secret<String>>(name).await?;
        take(&text).ok_or_else(|| self.from.refuse(name, expects))
    }

    /// The same, of a variable that need not be set.
    async fn optional<T>(
        &mut self,
        name: &str,
        expects: &'static str,
        take: impl FnOnce(&Secret<String>) -> Option<T>,
    ) -> Result<Option<T>, Fault> {
        let Some(text) = self.from.optional::<Secret<String>>(name).await? else {
            return Ok(None);
        };
        let taken = take(&text).ok_or_else(|| self.from.refuse(name, expects));
        taken.map(Some)
    }

    /// The domain ids are written at: the one that is named, or that of
    /// whom the mail is from, the `sender`, which every address has as a
    /// host name.
    async fn domain(&mut self, sender: &Result<Mailbox, Fault>) -> Result<String, Fault> {
        let named = self.optional(MAIL_DOMAIN, HOST, |text| {
            let domain = text.expose().clone();
            identifies(&domain).ok().map(|()| domain)
        });
        if let Some(domain) = named.await? {
            return Ok(domain);
        }
        let sender = sender.as_ref().map_err(Fault::clone)?;
        Ok(sender.address().domain().to_owned())
    }

    /// The SMTP server, greeted as `hello`.
    async fn server(&mut self, hello: &str) -> Result<Smtp, Fault> {
        let security = self.optional(SMTP_SECURITY, SECURITY, |text| opening(text.expose()));
        let security = security.await;
        // One that is wrong is a fault already, and the rest is held to what
        // most servers have.
        let opening = security.clone().ok().flatten().unwrap_or(Opening::Tls);
        let port = self.optional(SMTP_PORT, PORT, |text| {
            let port = text.expose().parse::<u16>().ok();
            port.filter(|port| *port != 0)
        });
        let port = port.await;
        let given = port.clone().ok().flatten().unwrap_or(opening.port());
        let server = self.needed(SMTP_HOST, HOST, |host| {
            let server = Smtp::new(host.expose(), opening, hello);
            server.and_then(|server| server.port(given)).ok()
        });
        let server = server.await;
        let auth = self.auth(opening).await;
        security?;
        port?;
        let server = server?;
        Ok(match auth? {
            Some(auth) => server.signing_in(auth),
            None => server,
        })
    }

    /// Whom to sign in to the server as, over a connection opened as
    /// `opening` says, where a user name or a password is set.
    async fn auth(&mut self, opening: Opening) -> Result<Option<Auth>, Fault> {
        let username = self.optional(SMTP_USERNAME, TEXT, |text| {
            let username = text.expose().clone();
            (!username.contains('\0')).then_some(username)
        });
        let username = username.await;
        // Each is held to its own rule, whether or not the other holds.
        let named = username.clone().ok().flatten().unwrap_or_default();
        let auth = self.optional(SMTP_PASSWORD, TEXT, |password| {
            Auth::plain(&named, password.clone()).ok()
        });
        let auth = auth.await;
        if matches!((&username, &auth), (Ok(None), Ok(None))) {
            return Ok(None);
        }
        let secured = match opening {
            Opening::Plain => Err(self.from.refuse(SMTP_SECURITY, SECURED)),
            _ => Ok(()),
        };
        let username = self.beside(SMTP_USERNAME, username);
        let auth = self.beside(SMTP_PASSWORD, auth);
        secured?;
        username?;
        auth.map(Some)
    }

    /// What was `read` of the variable `name`, which is needed, as the one it
    /// goes with is set.
    fn beside<T>(&mut self, name: &str, read: Result<Option<T>, Fault>) -> Result<T, Fault> {
        read?.ok_or_else(|| self.from.missing(name))
    }

    /// Postmark's API.
    async fn postmark(&mut self) -> Result<Api, Fault> {
        let api = self.needed(POSTMARK_TOKEN, KEY, |token| {
            Api::postmark(token.clone()).ok()
        });
        api.await
    }

    /// Resend's API, which refuses a request that does not say who sends it:
    /// `hello`.
    async fn resend(&mut self, hello: &str) -> Result<Api, Fault> {
        let api = self.needed(RESEND_API_KEY, KEY, |key| Api::resend(key.clone()).ok());
        Ok(api.await?.identified(hello))
    }

    /// Mailgun's API, in the region that is named.
    async fn mailgun(&mut self) -> Result<Api, Fault> {
        let key = self.needed(MAILGUN_API_KEY, KEY, |key| {
            Api::mailgun(UNKNOWN, key).ok().map(|_| key.clone())
        });
        let key = key.await;
        // Each is held to its own rule, whether or not the others hold.
        let held = key.clone().unwrap_or_else(|_| Secret::new(String::new()));
        let base = self.optional(MAILGUN_BASE, BASE, |text| {
            let base = text.expose().clone();
            let region = Api::mailgun(UNKNOWN, &held).ok()?.at(&base);
            region.ok().map(|_| base)
        });
        let base = base.await;
        let region = base.clone().ok().flatten();
        let api = self.needed(MAILGUN_DOMAIN, HOST, |domain| {
            let api = Api::mailgun(domain.expose(), &held).ok()?;
            match &region {
                Some(base) => api.at(base).ok(),
                None => Some(api),
            }
        });
        let api = api.await;
        key?;
        base?;
        api
    }
}

#[cfg(test)]
mod tests;
