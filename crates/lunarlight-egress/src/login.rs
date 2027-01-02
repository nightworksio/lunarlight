//! Who a proxy lets in: anyone who reaches it, or whoever sends one of the
//! logins it is given, as HTTP Basic in `Proxy-Authorization` (RFC 9110,
//! section 11.7.2, and RFC 7617).
//!
//! A login is judged on the head alone, before its target is read, so a
//! client that has none hears that it needs one and nothing of where a
//! tunnel may go.
//!
//! What is presented is compared with every login there is, by
//! `lunarlight_secret`'s [`Secret::matches`]: the user and the password
//! each whole, the password also where the user is another, and the logins
//! after one that matched as well. So the time taken follows how long the
//! presented login is, which its sender knows, and how many logins there
//! are. It tells neither how long a held one is, how much of it was right,
//! nor which of them it was.

use lunarlight_http::Authorization;
use lunarlight_said::{Message, Sentence};
use lunarlight_secret::Secret;

use crate::messages;

/// The field a client tells a proxy who it is in.
const PROXY_AUTHORIZATION: &str = "proxy-authorization";

/// Who a proxy opens tunnels for: said to every
/// [`Tunnels`](crate::Tunnels), so that a proxy which asks nobody who they
/// are is one whose application chose that.
///
/// ```
/// use lunarlight_egress::{Admits, Login, TunnelError, Tunnels};
/// use lunarlight_secret::Secret;
///
/// let user = Secret::new("Aladdin".to_owned());
/// let password = Secret::named("PROXY_PASSWORD", "open sesame");
/// let admits = Admits::Logins(vec![Login::new(user, password)?]);
/// let tunnels = Tunnels::https(admits);
///
/// let asked = "CONNECT api.example:443 HTTP/1.1\r\nHost: api.example\r\n";
/// let unknown = tunnels.read(format!("{asked}\r\n").as_bytes());
/// assert_eq!(unknown, Err(TunnelError::Login));
///
/// let login = "Proxy-Authorization: Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==\r\n";
/// let known = tunnels.read(format!("{asked}{login}\r\n").as_bytes());
/// assert!(known?.is_some());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admits {
    /// Whoever reaches the proxy, asked for nothing. A
    /// `Proxy-Authorization` that comes all the same is not judged, and is
    /// left among [`Tunnel::headers`](crate::Tunnel::headers).
    Anyone,
    /// Whoever sends one of these logins. The same user may be in it twice,
    /// with the password in use and the next one, while it is changed.
    ///
    /// No login at all lets nobody in: a list that came out empty is a
    /// mistake, and reading it as [`Anyone`](Self::Anyone) would open the
    /// proxy to them.
    Logins(Vec<Login>),
}

impl Admits {
    /// `fields`, for a client that is let in, and nothing for one that is
    /// not. The credential a login was read from is left out of them: it is
    /// this proxy's to read, and nobody's after it.
    ///
    /// Two `Proxy-Authorization` fields are no login, whatever they hold,
    /// as which is meant cannot be told.
    pub(crate) fn admitted<'h>(
        &self,
        fields: Vec<(&'h str, &'h str)>,
    ) -> Option<Vec<(&'h str, &'h str)>> {
        let Self::Logins(logins) = self else {
            return Some(fields);
        };
        let (sent, rest): (Vec<_>, Vec<_>) = fields
            .into_iter()
            .partition(|(name, _)| name.eq_ignore_ascii_case(PROXY_AUTHORIZATION));
        let [(_, value)] = sent.as_slice() else {
            return None;
        };
        let (user, password) = Authorization::parse(value)?.basic()?;
        // Every login is compared, one that matched among them or not.
        let known = logins.iter().fold(false, |known, login| {
            known | login.matches(&user, &password)
        });
        known.then_some(rest)
    }
}

/// A login a proxy lets in: a user and a password, as HTTP Basic carries
/// them.
///
/// Both are secrets, since a service that takes a key as the user is
/// common, and its `Debug` shows neither. They are compared byte for byte
/// with what a client sends as UTF-8, and no name in another normal form is
/// taken for the same. When either expires is not asked, as nothing here
/// reads a clock, nor which hosts it is bound to, as it is sent nowhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Login {
    user: Secret<String>,
    password: Secret<String>,
}

impl Login {
    /// The login of `user` with `password`.
    ///
    /// # Errors
    ///
    /// [`LoginError`] where no client could send it, or where it asks for too
    /// little: an empty user or password is a setting that was not filled
    /// in, and would let in whoever leaves it empty too.
    pub fn new(user: Secret<String>, password: Secret<String>) -> Result<Self, LoginError> {
        let controlled =
            |text: &Secret<String>| text.expose().chars().any(|c| c.is_ascii_control());
        if user.expose().is_empty() {
            Err(LoginError::NoUser)
        } else if password.expose().is_empty() {
            Err(LoginError::NoPassword)
        } else if user.expose().contains(':') {
            Err(LoginError::Colon)
        } else if controlled(&user) || controlled(&password) {
            Err(LoginError::Control)
        } else {
            Ok(Self { user, password })
        }
    }

    /// Whether `user` and `password` are this login's. Both are compared,
    /// whether the first is right or not, so that a user that is known is
    /// not told by its time from one that is not.
    fn matches(&self, user: &Secret<String>, password: &Secret<String>) -> bool {
        self.user.matches(user.expose().as_bytes())
            & self.password.matches(password.expose().as_bytes())
    }
}

/// Why a user and a password are no [`Login`]. It holds nothing of either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LoginError {
    /// The user is empty.
    NoUser,
    /// The password is empty.
    NoPassword,
    /// The user holds a colon, which HTTP Basic ends a user with, so no
    /// client could send it.
    Colon,
    /// The user or the password holds one of ASCII's control characters,
    /// which RFC 7617 refuses in both.
    Control,
}

impl LoginError {
    /// The kind of the error, in `snake_case`: the word a caller matches
    /// on, whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::NoUser => "no_user",
            Self::NoPassword => "no_password",
            Self::Colon => "colon",
            Self::Control => "control",
        }
    }

    /// What is wrong, as a sentence without its full stop, all of which a
    /// stranger may read.
    pub(crate) const fn sentence(self) -> Sentence<'static> {
        match self {
            Self::NoUser => messages::login_no_user(),
            Self::NoPassword => messages::login_no_password(),
            Self::Colon => messages::login_colon(),
            Self::Control => messages::login_control(),
        }
    }

    fn message(self) -> Message<'static> {
        self.sentence().into()
    }
}

lunarlight_said::says!(LoginError);

impl std::error::Error for LoginError {}

#[cfg(test)]
mod tests;
