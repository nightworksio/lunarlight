//! The credentials a request carries in its `Authorization` (RFC 9110,
//! section 11.6.2), read as a service reads them: a scheme, and a token68
//! or parameters.
//!
//! Every service that checks a token reads this header, and each that
//! reads it by hand reads it a little differently: a scheme matched in one
//! case only, a token taken with the space before it, a second header
//! taken in place of the first. One reader, matching the scheme without
//! regard to case as RFC 9110 has it, is the one each takes.
//!
//! A client that sends HTTP Basic writes the one value
//! [`Authorization::basic_header`] writes: a user that holds a `:` is
//! refused rather than sent as a different user, and the encoded pair is
//! held as a secret, so no `Debug` or log line shows the password.

use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_secret::{Secret, SecretText};

use crate::field::{self, Reading};
use crate::headers::Headers;

/// The most bytes of an `Authorization` value that are read. A signed
/// token of a few kilobytes is common, and one this long is not a token.
pub const MOST_BYTES: usize = 16 << 10;

/// The most parameters read on one credential.
pub const MOST_PARAMETERS: usize = 16;

/// The credentials of one `Authorization` value: a scheme, such as
/// `Bearer` or `Basic`, and the token68 or the parameters it carries.
///
/// Everything a credential carries is held as a secret, a parameter
/// whatever its name, since a scheme names its own; its `Debug` shows each
/// redacted, and the scheme as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authorization {
    scheme: String,
    token68: Option<Secret<String>>,
    parameters: Vec<(String, Secret<String>)>,
}

impl Authorization {
    /// One `Authorization` value read as RFC 9110 writes credentials:
    /// `scheme`, or `scheme` and a space and a token68 or a list of
    /// parameters, each a name, `=` and a token or a quoted string. Space
    /// around the whole is read past, and so is an empty element of the
    /// list.
    ///
    /// Nothing where the value is no credential, as a reader of a header
    /// skips what it cannot read: longer than [`MOST_BYTES`], with more
    /// than [`MOST_PARAMETERS`] parameters or one named twice, as which is
    /// meant cannot be told, or not wholly in the grammar.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        if value.len() > MOST_BYTES {
            return None;
        }
        let mut reading = Reading(value.trim_matches([' ', '\t']));
        let scheme = reading.token()?.to_owned();
        let mut credentials = Self {
            scheme,
            token68: None,
            parameters: Vec::new(),
        };
        if reading.done() {
            return Some(credentials);
        }
        // The scheme is parted from what it carries by a space.
        if !reading.0.starts_with([' ', '\t']) {
            return None;
        }
        reading.space();
        if let Some(token68) = token68(reading.0) {
            credentials.token68 = Some(Secret::new(token68.to_owned()));
            return Some(credentials);
        }
        loop {
            reading.0 = reading.0.trim_start_matches([' ', '\t', ',']);
            if reading.done() {
                return Some(credentials);
            }
            let name = reading.token()?.to_ascii_lowercase();
            reading.space();
            if !reading.eat('=') {
                return None;
            }
            reading.space();
            let value = if reading.eat('"') {
                reading.quoted()?
            } else {
                reading.token()?.to_owned()
            };
            let named = credentials.parameters.iter().any(|(held, _)| *held == name);
            if named || credentials.parameters.len() == MOST_PARAMETERS {
                return None;
            }
            credentials.parameters.push((name, Secret::new(value)));
            reading.space();
            if !reading.done() && !reading.eat(',') {
                return None;
            }
        }
    }

    /// The credentials `headers` carry: those of the one `Authorization`
    /// field, and nothing where there is none, where there are two, as
    /// which is meant cannot be told, or where it is no credential.
    #[must_use]
    pub fn read(headers: &Headers) -> Option<Self> {
        let mut sent = headers.all("authorization");
        let value = sent.next()?.expose();
        if sent.next().is_some() {
            return None;
        }
        Self::parse(&value)
    }

    /// The scheme, as it was written.
    #[must_use]
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Whether the credentials are of `scheme`, such as `Bearer`, whatever
    /// the case of either: a scheme carries no case (RFC 9110, section
    /// 11.1).
    #[must_use]
    pub fn is(&self, scheme: &str) -> bool {
        self.scheme.eq_ignore_ascii_case(scheme)
    }

    /// The token68 the credentials carry in place of parameters, where they
    /// carry one.
    #[must_use]
    pub const fn token68(&self) -> Option<&Secret<String>> {
        self.token68.as_ref()
    }

    /// The value of the parameter `name`, whatever its case, where it was
    /// written.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&Secret<String>> {
        field::parameter(&self.parameters, name)
    }

    /// Every parameter, in the order written, each name in lower case.
    pub fn parameters(&self) -> std::slice::Iter<'_, (String, Secret<String>)> {
        self.parameters.iter()
    }

    /// The bearer token (RFC 6750, section 2.1): the token68 of credentials
    /// of the `Bearer` scheme, in any case.
    #[must_use]
    pub fn bearer(&self) -> Option<&Secret<String>> {
        self.token68.as_ref().filter(|_| self.is("Bearer"))
    }

    /// The value of an `Authorization` field of the `Basic` scheme (RFC
    /// 7617): `Basic `, then `user`, `:` and `password` as UTF-8 in base64,
    /// padded.
    ///
    /// Nothing where `user` holds a `:`, which a service reads as the end
    /// of the user, so that the pair would name another user, or where
    /// either holds one of ASCII's control characters, which RFC 7617
    /// refuses in both.
    /// The encoded pair holds the password, so it is a secret made from
    /// it: shown by the password's name where it has one, and bound to the
    /// hosts the password is bound to.
    ///
    /// ```
    /// use lunarlight_http::Authorization;
    /// use lunarlight_secret::Secret;
    ///
    /// let value = Authorization::basic_header("Aladdin", &Secret::new("open sesame".to_owned()));
    /// let value = value.expect("a user without a colon");
    /// assert_eq!(value.expose().as_str(), "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==");
    /// assert_eq!(value.redacted(), "Basic [REDACTED]");
    /// assert!(Authorization::basic_header("a:b", &Secret::new("c".to_owned())).is_none());
    /// ```
    #[must_use]
    pub fn basic_header(user: &str, password: &Secret<String>) -> Option<SecretText> {
        let carried = |text: &str| !text.chars().any(|c| c.is_ascii_control());
        if user.contains(':') || !carried(user) || !carried(password.expose()) {
            return None;
        }
        let pair: Secret<String> = Secret::new(format!("{user}:{}", password.expose()));
        let encoded = encode_base64(pair.expose().as_bytes());
        let held: Secret<String> = password.derived(encoded);
        Some(SecretText::plain("Basic ").and_secret(held))
    }

    /// The user and the password of credentials of the `Basic` scheme, in
    /// any case (RFC 7617): its token68 read as base64, padded as it
    /// writes it, and parted at the first `:`. Nothing where it is no such
    /// pair in UTF-8. The user is held as a secret too: a service that
    /// takes a key as the user and none as the password is common.
    #[must_use]
    pub fn basic(&self) -> Option<(Secret<String>, Secret<String>)> {
        let token = self.token68.as_ref().filter(|_| self.is("Basic"))?;
        let decoded: Secret<Vec<u8>> = Secret::new(decode_base64(token.expose())?);
        let text = std::str::from_utf8(decoded.expose()).ok()?;
        let (user, password) = text.split_once(':')?;
        Some((
            Secret::new(user.to_owned()),
            Secret::new(password.to_owned()),
        ))
    }
}

/// Whether `text` is one scope of an access token, as OAuth writes it in a
/// request, a challenge and an answer (RFC 6749, section 3.3): printable
/// ASCII with no space, quote or backslash, and not empty.
///
/// ```
/// use lunarlight_http::authorization::is_scope;
///
/// assert!(is_scope("repo:status"));
/// assert!(!is_scope("repo user"));
/// ```
#[must_use]
pub fn is_scope(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'"' | b'\\'))
}

/// `rest`, where it is one token68 and nothing after it (RFC 9110,
/// section 11.2): letters, digits and `-._~+/`, then any `=`.
fn token68(rest: &str) -> Option<&str> {
    let body = rest.trim_end_matches('=');
    let held = !body.is_empty()
        && body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._~+/".contains(c));
    held.then_some(rest)
}

#[cfg(test)]
mod tests;
