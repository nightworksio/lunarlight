//! A mailer set up by its program's environment: which service takes its
//! mail, whom it is from and the credential, each a variable of its own.

use std::fmt;
use std::num::NonZeroU16;

use lunarlight_clock::{Clock, Timer};
use lunarlight_http::Http;
use lunarlight_mail::vendors::Api;
use lunarlight_mail::{Auth, Mailbox, Opening};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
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
/// use lunarlight_testkit::{FakeClock, FakeRandom, FakeTimer, ScriptedDialer, ScriptedHttp};
///
/// let set = |name: &str| match name {
///     "MAIL_THROUGH" => Some("smtp".to_owned()),
///     "MAIL_FROM" => Some("Notes <hello@notes.example>".to_owned()),
///     "SMTP_PORT" => Some("mail".to_owned()),
///     _ => None,
/// };
///
/// // The host hands over its client, dialer, clock, timer and random bytes.
/// let clock = FakeClock::default();
/// let timer = FakeTimer::new(&clock);
/// let refused = Ways::api(ScriptedHttp::default())
///     .or_smtp(ScriptedDialer::default(), clock.clone(), timer)
///     .mailer(set, clock, FakeRandom::seeded(7));
/// assert_eq!(
///     refused.err().map(|error| error.to_string()).as_deref(),
///     Some(
///         "2 settings cannot be used: \
///          SMTP_HOST is missing; \
///          SMTP_PORT is not a port, from 1 to 65535"
///     )
/// );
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

/// A way `MAIL_THROUGH` names.
#[derive(Clone, Copy)]
enum Way {
    Smtp,
    Postmark,
    Resend,
    Mailgun,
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

    /// The mailer the program's environment describes, each variable read
    /// through `read`, which answers a variable's value where it is set:
    /// `|name| std::env::var(name).ok()`. Its mail is dated by `clock` and
    /// known by ids drawn from `random`.
    ///
    /// A variable that is set to nothing is not set. Each credential is kept
    /// as a secret of its variable's name.
    ///
    /// # Errors
    ///
    /// [`SettingsError`], with every variable that is missing or wrong, each
    /// by its name and what it has to be, and none by its value.
    pub fn mailer<C: Clock, R: Random>(
        self,
        read: impl Fn(&str) -> Option<String>,
        clock: C,
        random: R,
    ) -> Result<Mailer<AnyTransport, C, R>, SettingsError> {
        let mut settings = Settings {
            read,
            faults: Vec::new(),
        };
        let through = self.through();
        let way = settings.needed(MAIL_THROUGH, through, |text| self.way(text));
        let from = settings.needed(MAIL_FROM, MAILBOX, mailbox);
        let reply_to = settings.optional(MAIL_REPLY_TO, MAILBOX, mailbox);
        let domain = settings.domain(from.as_ref());
        let transport = way.and_then(|way| match way {
            Way::Smtp => self.smtp.zip(settings.server(domain.as_deref())).map(made),
            Way::Postmark => self.api.zip(settings.postmark()).map(made),
            Way::Resend => self.api.zip(settings.resend(domain.as_deref())).map(made),
            Way::Mailgun => self.api.zip(settings.mailgun()).map(made),
        });
        match (from, domain, transport) {
            (Some(from), Some(domain), Some(transport)) if settings.faults.is_empty() => {
                let mailer = Mailer::at(from, &domain, transport, clock, random);
                Ok(match reply_to {
                    Some(mailbox) => mailer.reply_to(mailbox),
                    None => mailer,
                })
            }
            _ => Err(SettingsError {
                faults: settings.faults,
            }),
        }
    }

    /// The way `text` names, where the program can send so.
    fn way(&self, text: &str) -> Option<Way> {
        let (way, able) = match text {
            "smtp" => (Way::Smtp, self.smtp.is_some()),
            "postmark" => (Way::Postmark, self.api.is_some()),
            "resend" => (Way::Resend, self.api.is_some()),
            "mailgun" => (Way::Mailgun, self.api.is_some()),
            _ => return None,
        };
        able.then_some(way)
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

/// The transport `make` makes of `service`.
fn made<S>((make, service): (Box<dyn FnOnce(S) -> AnyTransport + Send>, S)) -> AnyTransport {
    make(service)
}

/// The mailbox `text` writes.
fn mailbox(text: &str) -> Option<Mailbox> {
    Mailbox::parse(text).ok()
}

/// `text`, where a sign-in can carry it.
fn carried(text: &str) -> Option<String> {
    (!text.contains('\0')).then(|| text.to_owned())
}

/// The variables of an environment, read one after another, and what was
/// wrong with each.
struct Settings<F> {
    read: F,
    faults: Vec<Fault>,
}

impl<F: Fn(&str) -> Option<String>> Settings<F> {
    /// The value of `name`, where it is set to something.
    fn value(&self, name: &str) -> Option<String> {
        (self.read)(name).filter(|value| !value.is_empty())
    }

    /// What `take` makes of the variable `name`, which has to be set, and is
    /// not `expects` where it makes nothing of it.
    fn needed<T>(
        &mut self,
        name: &'static str,
        expects: &'static str,
        take: impl FnOnce(&str) -> Option<T>,
    ) -> Option<T> {
        if self.value(name).is_none() {
            self.faults.push(Fault {
                name,
                expects: None,
            });
        }
        self.optional(name, expects, take)
    }

    /// The same, of a variable that need not be set.
    fn optional<T>(
        &mut self,
        name: &'static str,
        expects: &'static str,
        take: impl FnOnce(&str) -> Option<T>,
    ) -> Option<T> {
        let taken = take(&self.value(name)?);
        if taken.is_none() {
            self.refuse(name, expects);
        }
        taken
    }

    /// Keeps that the variable `name` is not `expects`.
    fn refuse(&mut self, name: &'static str, expects: &'static str) {
        self.faults.push(Fault {
            name,
            expects: Some(expects),
        });
    }

    /// The domain ids are written at: the one that is named, or that of
    /// whom the mail is `from`, which every address has as a host name.
    fn domain(&mut self, from: Option<&Mailbox>) -> Option<String> {
        if self.value(MAIL_DOMAIN).is_none() {
            return from.map(|from| from.address().domain().to_owned());
        }
        self.optional(MAIL_DOMAIN, HOST, |text| {
            identifies(text).ok().map(|()| text.to_owned())
        })
    }

    /// The SMTP server, greeted as `domain`.
    fn server(&mut self, domain: Option<&str>) -> Option<Smtp> {
        let opening = self
            .optional(SMTP_SECURITY, SECURITY, |text| match text {
                "tls" => Some(Opening::Tls),
                "starttls" => Some(Opening::StartTls),
                "none" => Some(Opening::Plain),
                _ => None,
            })
            .unwrap_or(Opening::Tls);
        let hello = domain.unwrap_or(UNKNOWN);
        let server = self.needed(SMTP_HOST, HOST, |host| Smtp::new(host, opening, hello).ok());
        let port = self
            .optional(SMTP_PORT, PORT, |text| text.parse::<NonZeroU16>().ok())
            .map_or(opening.port(), NonZeroU16::get);
        let auth = self.auth(opening);
        let server = server.and_then(|server| server.port(port).ok())?;
        Some(match auth {
            Some(auth) => server.signing_in(auth),
            None => server,
        })
    }

    /// Whom to sign in to the server as, over a connection opened as
    /// `opening` says, where a user name or a password is set.
    fn auth(&mut self, opening: Opening) -> Option<Auth> {
        if self.value(SMTP_USERNAME).is_none() && self.value(SMTP_PASSWORD).is_none() {
            return None;
        }
        if opening == Opening::Plain {
            self.refuse(SMTP_SECURITY, SECURED);
        }
        let username = self.needed(SMTP_USERNAME, TEXT, carried);
        let password = self.needed(SMTP_PASSWORD, TEXT, carried);
        Auth::plain(&username?, Secret::named(SMTP_PASSWORD, password?)).ok()
    }

    /// Postmark's API.
    fn postmark(&mut self) -> Option<Api> {
        self.needed(POSTMARK_TOKEN, KEY, |token| {
            Api::postmark(Secret::named(POSTMARK_TOKEN, token.to_owned())).ok()
        })
    }

    /// Resend's API, which refuses a request that does not say who sends it:
    /// `domain`.
    fn resend(&mut self, domain: Option<&str>) -> Option<Api> {
        self.needed(RESEND_API_KEY, KEY, |key| {
            let api = Api::resend(Secret::named(RESEND_API_KEY, key.to_owned())).ok()?;
            Some(api.identified(domain.unwrap_or(UNKNOWN)))
        })
    }

    /// Mailgun's API, in the region that is named.
    fn mailgun(&mut self) -> Option<Api> {
        let key = self.needed(MAILGUN_API_KEY, KEY, |key| {
            let key = Secret::named(MAILGUN_API_KEY, key.to_owned());
            Api::mailgun(UNKNOWN, &key).ok().map(|_| key)
        });
        // Each is held to its own rule, whether or not the other holds.
        let held = key.unwrap_or_else(|| Secret::new(String::new()));
        let api = self.needed(MAILGUN_DOMAIN, HOST, |domain| {
            Api::mailgun(domain, &held).ok()
        });
        let base = self.optional(MAILGUN_BASE, BASE, |base| {
            Api::mailgun(UNKNOWN, &held).ok()?.at(base).ok()?;
            Some(base.to_owned())
        });
        match base {
            Some(base) => api?.at(&base).ok(),
            None => api,
        }
    }
}

/// A variable that cannot be used: its name and what it has to be, and never
/// its value, which may be a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fault {
    name: &'static str,
    expects: Option<&'static str>,
}

impl Fault {
    /// The variable's name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// What it has to be, as the end of "it is not", where it is wrong; none
    /// where it is missing.
    #[must_use]
    pub const fn expects(&self) -> Option<&'static str> {
        self.expects
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.expects {
            Some(expects) => write!(f, "{} is not {expects}", self.name),
            None => write!(f, "{} is missing", self.name),
        }
    }
}

/// Why an environment describes no mailer: every variable that cannot be
/// used, so that whoever sets them puts them right at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsError {
    faults: Vec<Fault>,
}

impl SettingsError {
    /// Its kind, in `snake_case`: `settings`, whatever is wrong with each.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "settings"
    }

    /// Each variable that cannot be used, in the order they are read.
    #[must_use]
    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }
}

/// How many there are, and each in the words of its own.
impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let many = self.faults.len();
        let settings = if many == 1 { "setting" } else { "settings" };
        let told: Vec<String> = self.faults.iter().map(Fault::to_string).collect();
        write!(f, "{many} {settings} cannot be used: {}", told.join("; "))
    }
}

impl std::error::Error for SettingsError {}

#[cfg(test)]
mod tests;
