//! The keys of a redactor's rules, as JSON gives them.

use lunarlight_redact::Keys;
use serde::Deserialize;

use crate::failure::{Failure, read};

/// The keys whose values are removed: the sets and the words, or pieces in
/// an order of their own.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum GivenKeys {
    Words(Words),
    Pieces(Vec<KeyPiece>),
}

/// One piece of keys put together in order.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(super) enum KeyPiece {
    Set(Set),
    Named(Vec<String>),
    Holding(Vec<String>),
    Ending(Vec<String>),
}

/// The sets of keys, and the words of keys of one's own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Words {
    #[serde(default)]
    sets: Vec<Set>,
    #[serde(default)]
    named: Vec<String>,
    #[serde(default)]
    holding: Vec<String>,
    #[serde(default)]
    ending: Vec<String>,
}

/// A set of keys that ships.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub(super) enum Set {
    Credentials,
    PrivateContent,
    Settings,
}

/// Whether one of the keys `written`, as the keys of rules are, is `name`:
/// whether that name alone says that what is under it is to be removed, as
/// `lunarlight_redact::Keys::holds` says.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `written` is not of the form of keys.
pub fn holds(written: &str, name: &str) -> Result<bool, Failure> {
    let given: GivenKeys = read(written)?;
    Ok(keys(&given).holds(name))
}

/// The keys `given` describe.
pub(super) fn keys(given: &GivenKeys) -> Keys {
    match given {
        GivenKeys::Words(given) => given
            .sets
            .iter()
            .fold(Keys::none(), |keys, set| keys.and(set.keys()))
            .named(&words(&given.named))
            .holding(&words(&given.holding))
            .ending(&words(&given.ending)),
        GivenKeys::Pieces(pieces) => pieces.iter().fold(Keys::none(), |keys, piece| match piece {
            KeyPiece::Set(set) => keys.and(set.keys()),
            KeyPiece::Named(names) => keys.named(&words(names)),
            KeyPiece::Holding(held) => keys.holding(&words(held)),
            KeyPiece::Ending(endings) => keys.ending(&words(endings)),
        }),
    }
}

impl Set {
    fn keys(self) -> Keys {
        match self {
            Self::Credentials => Keys::credentials(),
            Self::PrivateContent => Keys::private_content(),
            Self::Settings => Keys::settings(),
        }
    }
}

fn words(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}
