//! The token a token endpoint answers with, read.

use std::time::Duration;

use lunarlight_http::{Credential, Response};
use lunarlight_json::{Node, Value};
use lunarlight_secret::Secret;
use lunarlight_slack::is_code;
use zeroize::Zeroize as _;

use crate::answer::{self, member, text};
use crate::error::{Error, Reason};

/// The most bytes of a token endpoint's or a provider's answer that are
/// read. A token answer is a few kilobytes, an ID token and a refresh token
/// in it included, and a provider's metadata less; this leaves room for a
/// large one and bounds what a hostile one makes this read.
pub const MOST_ANSWER_BYTES: usize = 65_536;

/// A token a token endpoint gave (RFC 6749, section 5.1; RFC 8693, section
/// 2.2.1).
///
/// Every token in it is a [`Secret`], named by the member it was read
/// from, so a token shown anywhere is shown as `[REDACTED:access_token]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    access: Secret<String>,
    kind: Option<String>,
    lasts: Option<Duration>,
    refresh: Option<Secret<String>>,
    id: Option<Secret<String>>,
    scope: Option<String>,
    issued: Option<String>,
}

impl Token {
    /// The token `response` gives, its body wiped once it is read.
    ///
    /// A success that holds an `error` and no `access_token` is a refusal,
    /// as some services answer one with `200`. A member whose value is
    /// `null` is read as absent.
    ///
    /// # Errors
    ///
    /// [`Reason::Busy`] for `429` and `503`; [`Reason::Refused`] for any
    /// other status that is no success, or a success that names an error;
    /// [`Reason::TooLarge`] where the body is longer than
    /// [`MOST_ANSWER_BYTES`] or was dropped for being so;
    /// [`Reason::Malformed`] where it is not one JSON object, each member
    /// once, of the types RFC 6749 gives them; and [`Reason::Tokenless`]
    /// where it holds no `access_token`, or one that cannot be sent in a
    /// header: empty, or with a byte that is not printable ASCII.
    pub fn read(mut response: Response) -> Result<Self, Error> {
        let read = answer::body(&response).and_then(|body| Self::from_body(response.status, body));
        if let Some(body) = response.body.as_mut() {
            body.zeroize();
        }
        read
    }

    /// The token `body`, answered with the success `status`, holds.
    fn from_body(status: u16, body: &[u8]) -> Result<Self, Error> {
        let document = answer::object(body)?;
        let root = document.root();
        let Some(access) = text(&root, "access_token")? else {
            return match text(&root, "error")? {
                Some(code) => Err(Error::refused(
                    Some(status),
                    is_code(code).then(|| code.to_owned()),
                    None,
                )),
                None => Err(Error::new(Reason::Tokenless)),
            };
        };
        if !sendable(access) {
            return Err(Error::new(Reason::Tokenless));
        }
        let secret = |name: &str| -> Result<Option<Secret<String>>, Error> {
            Ok(text(&root, name)?
                .filter(|value| !value.is_empty())
                .map(|value| Secret::named(name, value)))
        };
        let owned = |name: &str| -> Result<Option<String>, Error> {
            Ok(text(&root, name)?.map(str::to_owned))
        };
        Ok(Self {
            access: Secret::named("access_token", access),
            kind: owned("token_type")?,
            lasts: lasts(&root)?,
            refresh: secret("refresh_token")?,
            id: secret("id_token")?,
            scope: owned("scope")?,
            issued: owned("issued_token_type")?,
        })
    }

    /// The access token.
    #[must_use]
    pub const fn access_token(&self) -> &Secret<String> {
        &self.access
    }

    /// How the access token is sent, as the service names it: `Bearer`
    /// most often, in any case (RFC 6749, section 5.1).
    #[must_use]
    pub fn token_type(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    /// How long the access token lasts from when it was answered, where the
    /// service said. A negative lifetime is none.
    #[must_use]
    pub const fn expires_in(&self) -> Option<Duration> {
        self.lasts
    }

    /// The refresh token, where one was given and is not empty.
    #[must_use]
    pub const fn refresh_token(&self) -> Option<&Secret<String>> {
        self.refresh.as_ref()
    }

    /// The ID token of `OpenID` Connect, where one was given and is not
    /// empty. It is handed over as it came: checking its signature and its
    /// claims is the reader of JWTs' work.
    #[must_use]
    pub const fn id_token(&self) -> Option<&Secret<String>> {
        self.id.as_ref()
    }

    /// The scopes the token was given, joined by spaces, where the service
    /// said: it says so where they differ from those asked for.
    #[must_use]
    pub fn scope(&self) -> Option<&str> {
        self.scope.as_deref()
    }

    /// The type of the token a token exchange issued (RFC 8693, section
    /// 2.2.1).
    #[must_use]
    pub fn issued_token_type(&self) -> Option<&str> {
        self.issued.as_deref()
    }
}

/// The `expires_in` of `root`: its whole seconds, none for a negative
/// count, and the most a `Duration` holds for one too large to be held.
/// A number written as a string of digits is read too, as some services
/// write it so.
///
/// # Errors
///
/// [`Reason::Malformed`] where it is there and is no whole number.
fn lasts(root: &Node<'_>) -> Result<Option<Duration>, Error> {
    let Some(node) = member(root, "expires_in") else {
        return Ok(None);
    };
    let written = match node.value() {
        Value::Number(number) => number,
        Value::String(text) if !text.starts_with('-') => text,
        _ => return Err(Error::new(Reason::Malformed)),
    };
    let digits = written.strip_prefix('-').unwrap_or(written);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Error::new(Reason::Malformed));
    }
    if written.starts_with('-') {
        return Ok(Some(Duration::ZERO));
    }
    Ok(Some(Duration::from_secs(
        digits.parse::<u64>().unwrap_or(u64::MAX),
    )))
}

/// Whether `token` may go in a header as it is: a [`Credential`], as every
/// credential written into a header is, and without a space inside, which
/// `Credential` takes, since an access token is sent as a bearer token,
/// one word of a token68's characters (RFC 6750, section 2.1), and a
/// server would read one with a space as a token and something after it.
fn sendable(token: &str) -> bool {
    !token.contains(' ') && Credential::refusal(token).is_none()
}

#[cfg(test)]
mod tests;
