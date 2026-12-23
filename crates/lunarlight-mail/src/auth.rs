//! How a dialogue signs in to a server: `AUTH` by one SASL mechanism, its
//! credential held as a secret in every line that carries it.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_secret::{Secret, SecretText};
use zeroize::Zeroizing;

use crate::error::{Error, Kind};

/// How a session signs in, once the connection is secured.
///
/// Its `Debug` shows the mechanism and the user name, and the credential as
/// the secret's redaction, so no log of a dialogue shows a password or a
/// token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Auth {
    mechanism: Mechanism,
    username: String,
    credential: Secret<String>,
}

/// A SASL mechanism the dialogue signs in by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Mechanism {
    /// `PLAIN` (RFC 4616), the user name and the password in the first line.
    Plain,
    /// `LOGIN`, the user name and the password each when the server asks.
    Login,
    /// `XOAUTH2`, the user name and an OAuth 2.0 access token, as Google's
    /// and Microsoft's servers take them.
    Xoauth2,
}

impl Mechanism {
    /// The mechanism, as `AUTH` and `EHLO` name it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Plain => "PLAIN",
            Self::Login => "LOGIN",
            Self::Xoauth2 => "XOAUTH2",
        }
    }
}

impl Auth {
    /// `AUTH PLAIN` as `username` with `password` (RFC 4616).
    ///
    /// # Errors
    ///
    /// [`Kind::BadCredentials`] where either holds a NUL, which parts them
    /// in the mechanism's message.
    pub fn plain(username: &str, password: Secret<String>) -> Result<Self, Error> {
        if username.contains('\0') || password.expose().contains('\0') {
            return Err(Error::new(Kind::BadCredentials));
        }
        Ok(Self::of(Mechanism::Plain, username, password))
    }

    /// `AUTH LOGIN` as `username` with `password`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadCredentials`] where either is empty, which the mechanism
    /// cannot send: an empty line is how a client cancels it.
    pub fn login(username: &str, password: Secret<String>) -> Result<Self, Error> {
        if username.is_empty() || password.expose().is_empty() {
            return Err(Error::new(Kind::BadCredentials));
        }
        Ok(Self::of(Mechanism::Login, username, password))
    }

    /// `AUTH XOAUTH2` as `username` with the access token `token`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadCredentials`] where either holds a `\x01`, which parts the
    /// mechanism's message.
    pub fn xoauth2(username: &str, token: Secret<String>) -> Result<Self, Error> {
        if username.contains('\x01') || token.expose().contains('\x01') {
            return Err(Error::new(Kind::BadCredentials));
        }
        Ok(Self::of(Mechanism::Xoauth2, username, token))
    }

    fn of(mechanism: Mechanism, username: &str, credential: Secret<String>) -> Self {
        Self {
            mechanism,
            username: username.to_owned(),
            credential,
        }
    }

    /// The mechanism.
    #[must_use]
    pub const fn mechanism(&self) -> Mechanism {
        self.mechanism
    }

    /// The user name.
    #[must_use]
    pub fn username(&self) -> &str {
        &self.username
    }

    /// The credential it signs in with: what a connection is held to the
    /// hosts of, where it is bound to hosts.
    pub(crate) const fn credential(&self) -> &Secret<String> {
        &self.credential
    }

    /// The `AUTH` line it starts with, its credential in an initial
    /// response where it sends one there (RFC 4954 §4).
    pub(crate) fn first(&self) -> SecretText {
        match self.mechanism {
            Mechanism::Plain => {
                let mut value = Zeroizing::new(vec![0]);
                value.extend_from_slice(self.username.as_bytes());
                value.push(0);
                value.extend_from_slice(self.credential.expose().as_bytes());
                SecretText::plain("AUTH PLAIN ")
                    .and_secret(self.encoded(&value))
                    .and("\r\n")
            }
            Mechanism::Login => SecretText::plain("AUTH LOGIN\r\n"),
            Mechanism::Xoauth2 => {
                let value = Zeroizing::new(format!(
                    "user={}\x01auth=Bearer {}\x01\x01",
                    self.username,
                    self.credential.expose()
                ));
                SecretText::plain("AUTH XOAUTH2 ")
                    .and_secret(self.encoded(value.as_bytes()))
                    .and("\r\n")
            }
        }
    }

    /// The user name in base64, which `LOGIN` sends when asked.
    pub(crate) fn username_line(&self) -> SecretText {
        SecretText::plain(format!("{}\r\n", STANDARD.encode(self.username.as_bytes())))
    }

    /// The password in base64, which `LOGIN` sends when asked.
    pub(crate) fn password_line(&self) -> SecretText {
        SecretText::secret(self.encoded(self.credential.expose().as_bytes())).and("\r\n")
    }

    /// A secret holding `value` in base64, named as the credential is and
    /// bound to the hosts it is.
    fn encoded(&self, value: &[u8]) -> Secret<String> {
        self.credential.derived(STANDARD.encode(value))
    }
}

#[cfg(test)]
mod tests;
