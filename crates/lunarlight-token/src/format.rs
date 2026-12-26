//! What a token is written as, and what of one is read.
//!
//! A token is a JWT (RFC 7519), signed in the compact form of `crypto`'s
//! JWS, which reads and writes it. What is here is what its header and its
//! claims say, held to RFC 8725: the type that names its purpose, the times
//! and the bounds of each.

use std::time::Duration;

use serde_json::{Map, Value};

use crate::error::Kind;

/// What a token's `typ` ends in, after its purpose: `invite+jwt`. Each
/// purpose has a type of its own (RFC 8725, section 3.11), so a token of one
/// passes for none of another, nor for any other JWT the same key signs.
pub const TYPE_SUFFIX: &str = "+jwt";

/// The purposes no token is for: before [`TYPE_SUFFIX`] each names the type a
/// standard gives a JWT of its own, as IANA registers them among the media
/// types that end in `+jwt`.
///
/// A token for one of them would be a real one of that type to whoever takes
/// the key it is signed with: an access token of RFC 9068, for `at`, or a
/// logout token, for `logout`. A type is read in either case (RFC 7515,
/// section 4.1.9), and so is a purpose held to these. A registered type with
/// a `.` in it is not here, as no purpose holds one.
pub const STANDARD_TYPES: [&str; 20] = [
    "at",
    "client-authentication",
    "dpop",
    "eat",
    "entity-statement",
    "explicit-registration-response",
    "jwk-set",
    "kb",
    "logout",
    "oauth-authz-req",
    "provided-claims",
    "resolve-response",
    "secevent",
    "statuslist",
    "token-introspection",
    "trust-mark",
    "trust-mark-delegation",
    "trust-mark-status-response",
    "vc",
    "vp",
];

/// The most bytes a token is read from, asked before anything of it is
/// decoded. The longest a token written here can be is 3507, with every text
/// it carries as long as it may be and escaped to six times that.
pub const MOST_TOKEN_BYTES: usize = 4096;

/// The most bytes of a key id or a purpose.
pub const MOST_NAME_BYTES: usize = 64;

/// The most bytes of a subject, and of an issuer, an audience and a token's
/// own id. Each travels in an address, so it is kept small: an id, not a
/// record.
pub const MOST_SUBJECT_BYTES: usize = 128;

/// The random bytes of a token's id, its `jti`: 128 bits, so no two tokens
/// are alike and the hash kept of one cannot be guessed back.
pub const JTI_BYTES: usize = 16;

/// The bytes of an HMAC-SHA-256 signature.
pub const HMAC_BYTES: usize = 32;

/// The bytes of an Ed25519 signature.
pub const ED25519_BYTES: usize = 64;

/// The longest a token lasts: 400 days, past the thirteen months a consent
/// is asked again after, and short enough that a token is not a password.
pub const MOST_LIFE: Duration = Duration::from_secs(MOST_LIFE_SECONDS.unsigned_abs());

/// The latest second a token is issued or expires at: the most eleven
/// digits write, in the year 5138, so every language holds it exactly and
/// every sum of it and a leeway stays within a 64-bit integer.
pub const MOST_SECOND: i64 = 99_999_999_999;

/// [`MOST_LIFE`] in seconds, as the times are written: 400 days of 86 400.
const MOST_LIFE_SECONDS: i64 = 34_560_000;

/// What a token claims, read once its signature holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Said {
    /// Who issued it, its `iss`, where it says.
    pub(crate) issuer: Option<String>,
    /// The caller's subject, its `sub`, where it has one.
    pub(crate) subject: Option<String>,
    /// Whom it is for, its `aud`, where it says.
    audiences: Option<Vec<String>>,
    /// When it was issued, its `iat`, in seconds since 1970.
    pub(crate) issued: i64,
    /// When it expires, its `exp`, in seconds since 1970.
    pub(crate) expires: i64,
    /// From when it is valid: when it was issued, or its `nbf` where that
    /// is later.
    pub(crate) begins: i64,
}

impl Said {
    /// Whether it is for `audience`, or for nobody by name where the reader
    /// names none. A token that says whom it is for is for nobody else
    /// (RFC 7519, section 4.1.3), so a reader that does not say who it is
    /// takes none that does.
    pub(crate) fn is_for(&self, audience: Option<&str>) -> bool {
        match (&self.audiences, audience) {
            (None, None) => true,
            (Some(named), Some(audience)) => named.iter().any(|one| one == audience),
            _ => false,
        }
    }
}

/// What `claims` say of a token.
///
/// A claim that is not known here is passed over, as RFC 7519 has it
/// (section 4).
///
/// # Errors
///
/// [`Kind::Malformed`] where they are not those of a token: with no `iat`,
/// `exp` or `jti`, with a life of less than a second or more than
/// [`MOST_LIFE`], or with a claim that is not of its kind or not within its
/// bounds.
pub(crate) fn said(claims: &Map<String, Value>) -> Result<Said, Kind> {
    let issued = second(claims, "iat")?.ok_or(Kind::Malformed)?;
    let expires = second(claims, "exp")?.ok_or(Kind::Malformed)?;
    // Both are at most eleven digits, so the difference is far within an
    // `i64`.
    if !(1..=MOST_LIFE_SECONDS).contains(&expires.saturating_sub(issued)) {
        return Err(Kind::Malformed);
    }
    text(claims, "jti")?.ok_or(Kind::Malformed)?;
    Ok(Said {
        issuer: text(claims, "iss")?,
        subject: text(claims, "sub")?,
        audiences: audiences(claims)?,
        issued,
        expires,
        begins: second(claims, "nbf")?.map_or(issued, |begins| begins.max(issued)),
    })
}

/// The `typ` of a token for `purpose`.
pub(crate) fn typ(purpose: &str) -> String {
    format!("{purpose}{TYPE_SUFFIX}")
}

/// Whether `text` is 1 to [`MOST_NAME_BYTES`] of the ASCII letters, digits,
/// `-` and `_`: a key id or a purpose.
pub(crate) fn name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MOST_NAME_BYTES
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Whether `text` is a purpose a token is for: a [`name`], and none of
/// [`STANDARD_TYPES`] in any case.
pub(crate) fn purposed(text: &str) -> bool {
    name(text)
        && !STANDARD_TYPES
            .iter()
            .any(|standard| standard.eq_ignore_ascii_case(text))
}

/// Whether `text` is 1 to [`MOST_SUBJECT_BYTES`] bytes, as each text a token
/// claims is.
pub(crate) fn carried(text: &str) -> bool {
    (1..=MOST_SUBJECT_BYTES).contains(&text.len())
}

/// The claim `name`, where it is there, as a text a token carries.
fn text(claims: &Map<String, Value>, name: &str) -> Result<Option<String>, Kind> {
    claims.get(name).map(written).transpose()
}

/// Whom `claims` say the token is for, where they say: one, or a list.
fn audiences(claims: &Map<String, Value>) -> Result<Option<Vec<String>>, Kind> {
    match claims.get("aud") {
        Some(Value::Array(listed)) => {
            let named: Result<Vec<String>, Kind> = listed.iter().map(written).collect();
            named.map(Some)
        }
        Some(one) => written(one).map(|one| Some(vec![one])),
        None => Ok(None),
    }
}

/// `value`, where it is a text a token carries.
fn written(value: &Value) -> Result<String, Kind> {
    value
        .as_str()
        .filter(|text| carried(text))
        .map(str::to_owned)
        .ok_or(Kind::Malformed)
}

/// The claim `name`, where it is there, as whole seconds since 1970, at most
/// [`MOST_SECOND`]. A number is judged by its value and not by how it is
/// written, as RFC 7519's `NumericDate` allows and every language reads one:
/// `1.0` and `1e9` are whole.
fn second(claims: &Map<String, Value>, name: &str) -> Result<Option<i64>, Kind> {
    let Some(value) = claims.get(name) else {
        return Ok(None);
    };
    // A whole number is displayed without a fraction, and those digits read
    // as an integer; the digits of one with a fraction do not.
    let second = value
        .as_f64()
        .and_then(|number| number.to_string().parse::<i64>().ok())
        .filter(|second| (0..=MOST_SECOND).contains(second));
    second.map(Some).ok_or(Kind::Malformed)
}

#[cfg(test)]
mod tests;
