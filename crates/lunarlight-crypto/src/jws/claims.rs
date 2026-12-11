//! A JWT's header and claims, written as the bytes a token signs.
//!
//! A signature is made over bytes, and a writer that orders or spaces the
//! same claims otherwise signs other bytes. So they are written here with
//! no space, each member in the order it is given and each text escaped as
//! ECMAScript's `JSON.stringify` escapes it: the bytes signed are the
//! caller's, and the same in every language.

use std::fmt;

use serde_json::Value;

use crate::algorithm::Algorithm;

/// What one claim holds.
#[derive(Clone, PartialEq, Eq)]
enum Claim {
    /// A JSON string.
    Text(String),
    /// A JSON number that is a whole one, such as a time in seconds.
    Number(i64),
}

/// A JWT's claims (RFC 7519, section 4), in the order they are added.
///
/// A claim named twice is read as the first by some readers and the last
/// by others, so claims that name one twice mean two things, and are not
/// written. Its `Debug` shows the names of its claims and nothing they
/// say: a subject is often a person, and a claim may be a credential.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Claims(Vec<(String, Claim)>);

impl Claims {
    /// No claims.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// It, with the claim `name` set to the text `value`, after those it
    /// has.
    #[must_use]
    pub fn text(mut self, name: &str, value: &str) -> Self {
        self.0
            .push((name.to_owned(), Claim::Text(value.to_owned())));
        self
    }

    /// It, with the claim `name` set to the whole number `value`, after
    /// those it has: such as a time, in seconds since 1970, as RFC 7519's
    /// `NumericDate` counts it.
    #[must_use]
    pub fn number(mut self, name: &str, value: i64) -> Self {
        self.0.push((name.to_owned(), Claim::Number(value)));
        self
    }

    /// Whether it has a claim named `name`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|(named, _)| named == name)
    }

    /// The claims as a token's payload: a JSON object of each claim in the
    /// order it was added, with no space. `None` where a name is given
    /// twice.
    #[must_use]
    pub fn written(&self) -> Option<String> {
        let mut members = Vec::with_capacity(self.0.len());
        for (at, (name, claim)) in self.0.iter().enumerate() {
            if self.0.iter().take(at).any(|(seen, _)| seen == name) {
                return None;
            }
            let value = match claim {
                Claim::Text(text) => quoted(text),
                Claim::Number(number) => number.to_string(),
            };
            members.push((name.as_str(), value));
        }
        Some(object(members))
    }
}

/// Shows the names of its claims, and nothing they say.
impl fmt::Debug for Claims {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Claims")
            .field(&self.0.iter().map(|(name, _)| name).collect::<Vec<_>>())
            .finish()
    }
}

/// The header of a JWT signed under `algorithm`: `alg`, the algorithm's
/// JWS name, `typ` as `JWT` (RFC 7519, section 5.1), and `kid` as
/// `key_id` where one is given, in that order with no space. `None` where
/// JWS gives the algorithm no name.
#[must_use]
pub fn jwt_header(algorithm: Algorithm, key_id: Option<&str>) -> Option<String> {
    let mut members = vec![("alg", quoted(algorithm.jws()?)), ("typ", quoted("JWT"))];
    members.extend(key_id.map(|key_id| ("kid", quoted(key_id))));
    Some(object(members))
}

/// `text` as a JSON string. `serde_json` escapes a string as
/// `JSON.stringify` does: `"` and `\`, the controls `\b`, `\t`, `\n`,
/// `\f` and `\r` by their letters, every other control below a space as
/// `\u00XX` in lower case, and nothing else, `/` and DEL included.
fn quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// The JSON object of `members`, each a name and a value written already,
/// in their order with no space.
fn object(members: Vec<(&str, String)>) -> String {
    let written: Vec<String> = members
        .into_iter()
        .map(|(name, value)| format!("{}:{value}", quoted(name)))
        .collect();
    format!("{{{}}}", written.join(","))
}

#[cfg(test)]
mod tests;
