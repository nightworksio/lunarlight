//! A proxy's URL, read as a policy lets it be reached.
//!
//! Who asks, a user and a password in the URL, is a secret, written as HTTP
//! Basic once and sent to a proxy reached over TLS. A proxy reached in the
//! clear whose URL carries a user is refused, as no policy sends a secret in
//! the clear unasked, unless the policy's [`ProxyCredentials`] sends them in
//! the clear. The rule is read here, so every adapter that reaches a proxy
//! keeps it alike.

use lunarlight_encoding::percent;
use lunarlight_http::Authorization;
use lunarlight_http::base::unbracketed;
use lunarlight_said::{Message, Sentence};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_url::Url;

use crate::messages;
use crate::policy::{Policy, ProxyCredentials};

/// A proxy a policy reaches: where it is, how, and who asks.
///
/// Its `Debug` shows where it is and how it is reached, and nothing of who
/// asks: the value of `Proxy-Authorization` is shown redacted.
#[derive(Debug, Clone)]
pub struct ProxyAt {
    host: String,
    port: u16,
    secured: bool,
    authorization: Option<SecretText>,
}

impl ProxyAt {
    /// Its host, an IPv6 address without its brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Its port: the URL's, or 443 for `https` and 80 for `http`.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// Whether it is reached over TLS: whether its URL is an `https` one.
    #[must_use]
    pub const fn secured(&self) -> bool {
        self.secured
    }

    /// Who asks, as a `Proxy-Authorization` value of HTTP Basic, where the
    /// URL carries a user. A proxy reached in the clear has one only where
    /// the policy sends it in the clear.
    #[must_use]
    pub const fn authorization(&self) -> Option<&SecretText> {
        self.authorization.as_ref()
    }
}

/// What is wrong with a proxy's URL, by the name every language matches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ProxyFault {
    /// The URL cannot be read.
    Unreadable,
    /// The URL is not an `http` or an `https` one, the proxies a tunnel is
    /// asked of.
    Scheme,
    /// The URL carries a user and is an `http` one, so who asks would be
    /// sent in the clear, and the policy does not send it so.
    InTheClear,
    /// The user or the password cannot be written as HTTP Basic: the user
    /// holds a colon, or either a control character.
    User,
}

impl ProxyFault {
    /// The fault's name, in `snake_case`: the word a caller matches on, the
    /// same in every language whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::Scheme => "scheme",
            Self::InTheClear => "in_the_clear",
            Self::User => "user",
        }
    }
}

impl ProxyFault {
    /// What is wrong, as a sentence without its full stop, all of which a
    /// stranger may read.
    pub(crate) const fn sentence(self) -> Sentence<'static> {
        match self {
            Self::Unreadable => messages::proxy_unreadable(),
            Self::Scheme => messages::proxy_scheme(),
            Self::InTheClear => messages::proxy_in_the_clear(),
            Self::User => messages::proxy_user(),
        }
    }
}

impl ProxyFault {
    fn message(self) -> Message<'static> {
        self.sentence().into()
    }
}

lunarlight_said::says!(ProxyFault);

/// A proxy's URL a policy does not reach.
///
/// It says what is wrong and not what the URL says: the URL may carry a
/// password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAProxy {
    fault: ProxyFault,
}

impl NotAProxy {
    /// What is wrong with the URL.
    #[must_use]
    pub const fn reason(&self) -> ProxyFault {
        self.fault
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one; its
    /// [`reason`](Self::reason) says what is wrong.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_a_proxy"
    }
}

impl NotAProxy {
    fn message(self) -> Message<'static> {
        self.fault.message()
    }
}

lunarlight_said::says!(NotAProxy);

impl std::error::Error for NotAProxy {}

/// The URL of the proxy an environment variable names as `written`: what it
/// says, and as an `http` one where it names no scheme.
///
/// `HTTPS_PROXY=proxy.example:3128` is how the variable is often written,
/// and the clients that read it, curl among them, take it for an `http`
/// proxy. A `://` is what tells a scheme from a host, so `proxy.example:3128`
/// is not read as a URL of the scheme `proxy.example`. It is for the
/// environment alone: a URL a policy is given names its scheme. Whether the
/// URL is one a proxy is reached at is [`Policy::proxy_at`]'s to say.
///
/// ```
/// use lunarlight_egress::{Policy, environment_proxy};
///
/// let at = Policy::STANDARD.proxy_at(&environment_proxy("proxy.example:3128"))?;
/// assert_eq!((at.host(), at.port(), at.secured()), ("proxy.example", 3128, false));
/// # Ok::<(), lunarlight_egress::NotAProxy>(())
/// ```
#[must_use]
pub fn environment_proxy(written: &str) -> SecretText {
    let written = written.trim();
    let scheme = if written.contains("://") {
        ""
    } else {
        "http://"
    };
    SecretText::secret(Secret::new(format!("{scheme}{written}")))
}

impl Policy {
    /// The proxy at `url`, which may hold a user and a password, reached as
    /// the policy's [`proxy_basic`](Self::proxy_basic) lets who asks be
    /// sent.
    ///
    /// # Errors
    ///
    /// [`NotAProxy`] where the URL cannot be read, is not an `http` or an
    /// `https` one, carries a user over `http` where the policy sends none
    /// in the clear, or carries a user HTTP Basic cannot write.
    pub fn proxy_at(&self, url: &SecretText) -> Result<ProxyAt, NotAProxy> {
        let refused = |fault| NotAProxy { fault };
        let parsed = Url::parse(&url.expose()).map_err(|_| refused(ProxyFault::Unreadable))?;
        let secured = match parsed.scheme() {
            "http" => false,
            "https" => true,
            _ => return Err(refused(ProxyFault::Scheme)),
        };
        // An http or https URL always names a host: the reader refuses one
        // without.
        let host = unbracketed(parsed.host_str().unwrap_or_default()).to_owned();
        let login = parsed.userinfo();
        let authorization = match login.map_or("", |login| login.expose_username()) {
            "" => None,
            _ if !secured && self.proxy_basic == ProxyCredentials::OverTls => {
                return Err(refused(ProxyFault::InTheClear));
            }
            user => {
                let user = String::from_utf8_lossy(&percent::decode(user)).into_owned();
                let password = decoded(
                    login
                        .and_then(|login| login.expose_password())
                        .unwrap_or_default(),
                );
                let header = Authorization::basic_header(&user, &password);
                Some(header.ok_or(refused(ProxyFault::User))?)
            }
        };
        Ok(ProxyAt {
            host,
            port: parsed.port().unwrap_or(if secured { 443 } else { 80 }),
            secured,
            authorization,
        })
    }
}

/// `text` with its percent-escapes read, as a URL writes a password, held
/// as a secret from the first byte read, so what it was read into is wiped.
fn decoded(text: &str) -> Secret<String> {
    let bytes: Secret<Vec<u8>> = Secret::new(percent::decode(text));
    Secret::new(String::from_utf8_lossy(bytes.expose()).into_owned())
}

#[cfg(test)]
mod tests;
