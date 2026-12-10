//! A JWT a client signs to assert who it is, or for whom it acts (RFC
//! 7523).

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::whole_second;
use lunarlight_crypto::{Algorithm, Signer, SigningKey, jws};
use lunarlight_json::New;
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
    /// takes an hour at most. It is issued at the whole second `at` is in,
    /// counted from 1970 and rounded down, before 1970 too.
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
    /// another it adds, its end is past the last second a timestamp
    /// holds, or JWS gives the algorithm no name.
    pub fn signing_input(&self, algorithm: Algorithm) -> Result<String, Error> {
        let (header, claims) = self.parts(algorithm)?;
        Ok(jws::signing_input(header.as_bytes(), claims.as_bytes()))
    }

    /// Its header and its claims, each as compact JSON, as
    /// [`signing_input`](Self::signing_input) writes them.
    fn parts(&self, algorithm: Algorithm) -> Result<(String, String), Error> {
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
        let issued = whole_second(self.issued);
        let ends = i64::try_from(self.lasts.as_secs())
            .ok()
            .and_then(|lasts| issued.checked_add(lasts))
            .filter(|ends| Timestamp::from_second(*ends).is_ok())
            .ok_or_else(setting)?;
        let named = algorithm.jws().ok_or_else(setting)?;
        let mut header = vec![("alg", New::String(named)), ("typ", New::String("JWT"))];
        header.extend(
            self.key_id
                .as_deref()
                .map(|key_id| ("kid", New::String(key_id))),
        );
        let (issued, ends) = (issued.to_string(), ends.to_string());
        let mut claims = vec![
            ("iss", New::String(&self.issuer)),
            ("sub", New::String(&self.subject)),
            ("aud", New::String(&self.audience)),
            ("iat", New::Number(&issued)),
            ("exp", New::Number(&ends)),
        ];
        claims.extend(self.id.as_deref().map(|id| ("jti", New::String(id))));
        claims.extend(
            self.claims
                .iter()
                .map(|(name, value)| (name.as_str(), New::String(value))),
        );
        Ok((New::Object(header).compact(), New::Object(claims).compact()))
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
        let (header, claims) = self.parts(algorithm)?;
        jws::sign(signer, algorithm, key, header.as_bytes(), claims.as_bytes())
            .await
            .map_err(Error::unsigned)
    }
}

#[cfg(test)]
mod tests;
