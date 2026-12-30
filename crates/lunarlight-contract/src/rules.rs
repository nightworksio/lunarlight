//! The rules a body is held to beside its type, as a contract names them:
//! by their kinds, each a reason a place of the body may be named for,
//! for a client to match on.

use lunarlight_schema::KEYWORDS;
use lunarlight_typed::Typed;

use crate::error::{Error, Kind};

/// The reason of a place whose schema is `false`, which is no keyword and
/// names no rule either.
const NEVER: &str = "false";

/// What holds a body to rules beside its type: the type it reads, and the
/// kind of each rule. [`Operation::ruled`](crate::Operation::ruled) names
/// them in the contract, so a server's own rules say them through this,
/// and the contract never runs one.
pub trait Ruling {
    /// The type of the body the rules hold.
    type Body: Typed;

    /// The kind of each rule, in the order they run: a name the program
    /// writes, as each place it names is told by.
    fn kinds(&self) -> impl Iterator<Item = &'static str>;
}

/// Whether `kind` names a rule: a small letter, then small letters,
/// digits and `_`, and no reason a schema's own place is named for, so
/// that a client tells the two apart.
#[must_use]
pub fn is_rule_kind(kind: &str) -> bool {
    let mut bytes = kind.bytes();
    bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        && kind != NEVER
        && !KEYWORDS.contains(&kind)
}

/// Holds each of `kinds` to [`is_rule_kind`].
///
/// # Errors
///
/// [`Error`] of the kind [`Kind::Rule`] at the first that names no rule.
pub fn rule_kinds<'k>(kinds: impl IntoIterator<Item = &'k str>) -> Result<(), Error> {
    let misnamed = kinds.into_iter().find(|kind| !is_rule_kind(kind));
    misnamed.map_or(Ok(()), |kind| Err(Error::new(Kind::Rule, kind)))
}

#[cfg(test)]
mod tests;
