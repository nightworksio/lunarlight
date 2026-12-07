//! A JWT a client signs to assert who it is, or for whom it acts (RFC
//! 7523).

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use lunarlight_crypto::{Algorithm, Signer, SigningKey};
use lunarlight_secret::Secret;

use crate::error::{Error, Reason};

/// The claims this writes itself, which [`Assertion::claim`] may not name.
const REGISTERED: [&str; 6] = ["iss", "sub", "aud", "iat", "exp", "jti"];

/// A JWT a client signs, as RFC 7523 asks of one in section 3: who issues
/// it, whom it is about, the token endpoint it is for, and when it ends.
///
/// It is presented as a grant, [`Grant::jwt_bearer`](crate::Grant::jwt_bearer),
/// by a service account that acts for a user of its domain; or as the
/// client's proof, [`Client::assertion`](crate::Client::assertion), in
/// place of a secret. Its claims are written in one order, with no space,
/// so the bytes signed are the same in every language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assertion {
    issuer: String,
    subject: String,
    audience: String,
    issued: Timestamp,
    lasts: Duration,
    id: Option<String>,
    key_id: Option<String>,
    claims: Vec<(String, String)>,
}

impl Assertion {
    /// The assertion `issuer` makes about `subject`, for `audience`,
    /// issued at `at` and lasting `lasts`.
    ///
    /// For a client's proof the issuer and the subject are both its id,
    /// and the audience is the token endpoint (RFC 7523, section 3). The
    /// lifetime a service takes is its own to say, and is short: Google
    /// takes an hour at most.
    #[must_use]
    pub fn new(
        issuer: &str,
        subject: &str,
        audience: &str,
        at: Timestamp,
        lasts: Duration,
    ) -> Self {
        Self {
            issuer: issuer.to_owned(),
            subject: subject.to_owned(),
            audience: audience.to_owned(),
            issued: at,
            lasts,
            id: None,
            key_id: None,
            claims: Vec::new(),
        }
    }

    /// It, with the identifier `id` as its `jti`, which a service that
    /// refuses an assertion it has seen remembers it by.
    #[must_use]
    pub fn id(mut self, id: &str) -> Self {
        self.id = Some(id.to_owned());
        self
    }

    /// It, naming the key it is signed with as `key_id`, in its header's
    /// `kid`.
    #[must_use]
    pub fn key_id(mut self, key_id: &str) -> Self {
        self.key_id = Some(key_id.to_owned());
        self
    }

    /// It, with the claim `name` set to the text `value`, after the claims
    /// RFC 7523 names: such as the `scope` a service account asks for.
    #[must_use]
    pub fn claim(mut self, name: &str, value: &str) -> Self {
        self.claims.push((name.to_owned(), value.to_owned()));
        self
    }

    /// What is signed: its header and its claims, each JSON in base64url,
    /// joined by a dot.
    ///
    /// The header is `alg`, `typ` as `JWT`, and `kid` where it has one. The
    /// claims are `iss`, `sub`, `aud`, `iat`, `exp` and `jti` where it has
    /// one, then its own in the order they were added; the times in whole
    /// seconds since 1970.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where the issuer, the subject or the audience is
    /// empty, a claim it adds is named as one it writes itself or as
    /// another it adds, or its end is past the last second a timestamp
    /// holds.
    pub fn signing_input(&self, algorithm: Algorithm) -> Result<String, Error> {
        let setting = || Error::new(Reason::Setting);
        let named = [&self.issuer, &self.subject, &self.audience];
        if named.iter().any(|value| value.is_empty()) {
            return Err(setting());
        }
        for (at, (name, _)) in self.claims.iter().enumerate() {
            let mut earlier = self.claims.iter().take(at);
            if REGISTERED.contains(&name.as_str()) || earlier.any(|(seen, _)| seen == name) {
                return Err(setting());
            }
        }
        let issued = self.issued.as_second();
        let ends = i64::try_from(self.lasts.as_secs())
            .ok()
            .and_then(|lasts| issued.checked_add(lasts))
            .filter(|ends| Timestamp::from_second(*ends).is_ok())
            .ok_or_else(setting)?;
        let mut header = Object::default();
        header.text("alg", algorithm.jws());
        header.text("typ", "JWT");
        if let Some(key_id) = &self.key_id {
            header.text("kid", key_id);
        }
        let mut claims = Object::default();
        claims.text("iss", &self.issuer);
        claims.text("sub", &self.subject);
        claims.text("aud", &self.audience);
        claims.number("iat", issued);
        claims.number("exp", ends);
        if let Some(id) = &self.id {
            claims.text("jti", id);
        }
        for (name, value) in &self.claims {
            claims.text(name, value);
        }
        Ok(format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.written()),
            URL_SAFE_NO_PAD.encode(claims.written())
        ))
    }

    /// The assertion, signed by `signer` with `key` under `algorithm`: its
    /// signing input, a dot, and the signature in base64url.
    ///
    /// # Errors
    ///
    /// As [`signing_input`](Self::signing_input) says, and
    /// [`Reason::Unsigned`] where the signer does not sign, with its reason
    /// in [`Error::crypto`].
    pub async fn sign<S: Signer + ?Sized>(
        &self,
        signer: &S,
        algorithm: Algorithm,
        key: SigningKey<'_>,
    ) -> Result<Secret<String>, Error> {
        let input = self.signing_input(algorithm)?;
        let signature = signer
            .sign(algorithm, key, input.as_bytes())
            .await
            .map_err(Error::unsigned)?;
        Ok(Secret::new(format!(
            "{input}.{}",
            URL_SAFE_NO_PAD.encode(signature)
        )))
    }
}

/// A JSON object written member by member, with no space, its strings
/// escaped as `JSON.stringify` escapes them: `"` and `\` with a backslash,
/// a control character as `\b`, `\t`, `\n`, `\f`, `\r` or `\u00XX` in lower
/// case, and every other character as it is.
#[derive(Debug, Default)]
struct Object(String);

impl Object {
    /// The member `name`, the string `value`.
    fn text(&mut self, name: &str, value: &str) {
        self.name(name);
        quoted(&mut self.0, value);
    }

    /// The member `name`, the integer `value`.
    fn number(&mut self, name: &str, value: i64) {
        self.name(name);
        self.0.push_str(&value.to_string());
    }

    /// A member's name and its colon, after a comma where one came before.
    fn name(&mut self, name: &str) {
        self.0.push(if self.0.is_empty() { '{' } else { ',' });
        quoted(&mut self.0, name);
        self.0.push(':');
    }

    /// The object, closed.
    fn written(&self) -> String {
        if self.0.is_empty() {
            "{}".to_owned()
        } else {
            format!("{}}}", self.0)
        }
    }
}

/// `text` as a JSON string, at the end of `into`.
fn quoted(into: &mut String, text: &str) {
    into.push('"');
    for character in text.chars() {
        match character {
            '"' => into.push_str("\\\""),
            '\\' => into.push_str("\\\\"),
            '\u{8}' => into.push_str("\\b"),
            '\t' => into.push_str("\\t"),
            '\n' => into.push_str("\\n"),
            '\u{c}' => into.push_str("\\f"),
            '\r' => into.push_str("\\r"),
            control if control < ' ' => {
                let code = u32::from(control);
                into.push_str("\\u00");
                for digit in [code >> 4, code & 0xf] {
                    into.push(char::from_digit(digit, 16).unwrap_or('0'));
                }
            }
            other => into.push(other),
        }
    }
    into.push('"');
}

#[cfg(test)]
mod tests;
