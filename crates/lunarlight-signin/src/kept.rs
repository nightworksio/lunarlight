//! What this crate keeps in the application's key-value store, where, and
//! how it is read back.
//!
//! Everything is kept under the SHA-256 of the token that names it, never
//! under the token: a copy of the store, or a log of its keys, names no
//! session and opens no sign-in. Each record is a JSON object, written by
//! `lunarlight-json` and read back with every key once.

use lunarlight_json::{Document, Options, Step, Value, parse_object};
use lunarlight_session::SessionKey;
use lunarlight_store::{FailedKind, Kv, Stamped, Versionstamp};
use lunarlight_token::Hash;

use crate::refused::{SignInRefusal, stored};

/// How many times a record is read again to remove it or to write it,
/// where another request wrote it in between: a session touched by a
/// request beside the one that ends it.
pub(crate) const TRIES: usize = 3;

/// What a record that other requests wrote each of the [`TRIES`] is refused
/// as: the store answers, and will take the write once they are done.
pub(crate) const CONTENDED: SignInRefusal = SignInRefusal::Store {
    failed: FailedKind::Unavailable,
};

/// The part of the store one kind of record is kept in: the application's
/// prefix, then the kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    prefix: String,
    kind: &'static str,
}

impl Place {
    /// Where records of `kind` are kept below `prefix`.
    pub(crate) fn new(prefix: &str, kind: &'static str) -> Self {
        Self {
            prefix: prefix.to_owned(),
            kind,
        }
    }

    /// The same kind, below `prefix`.
    pub(crate) fn below(&self, prefix: &str) -> Self {
        Self::new(prefix, self.kind)
    }

    /// The prefix they are kept below.
    pub(crate) fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The key of the record whose hash `hex` writes.
    pub(crate) fn named(&self, hex: &str) -> Vec<String> {
        vec![self.prefix.clone(), self.kind.to_owned(), hex.to_owned()]
    }

    /// The key of the session record kept by `key`: the prefix, the kind,
    /// and the key's hex digits, so a session is kept under the hash
    /// `lunarlight-session` says it is.
    pub(crate) fn of_session(&self, key: &SessionKey) -> Vec<String> {
        self.named(&key.hex())
    }

    /// The key of the record `token` names: the prefix, the kind, and the
    /// token's SHA-256 in hex, as `token` keeps a token's hash.
    pub(crate) fn of_token(&self, token: &str) -> Vec<String> {
        self.of_hash(&Hash::of(token))
    }

    /// The key of the record `named` names below the one `token` names:
    /// one of several kept for one subject, which a listing of
    /// [`of_token`](Self::of_token)'s key answers.
    #[cfg(feature = "access-key")]
    pub(crate) fn of_each(&self, token: &str, named: &Hash) -> Vec<String> {
        let mut key = self.of_token(token);
        key.push(named.hex());
        key
    }

    /// The key of the record the token whose hash is `hash` names, as
    /// [`of_token`](Self::of_token) names it: for a token that was read,
    /// and says its own hash.
    pub(crate) fn of_hash(&self, hash: &Hash) -> Vec<String> {
        self.named(&hash.hex())
    }
}

/// `value` written at `key`, where nothing is there yet.
///
/// A key is the hash of 256 random bits, so one that is there already is
/// a source of random bytes that repeats itself.
///
/// # Errors
///
/// [`SignInRefusal::Store`] where the store did not answer, and
/// [`SignInRefusal::Unrandom`] where the key was taken.
pub(crate) async fn put<K: Kv + ?Sized>(
    kv: &K,
    key: &[String],
    value: String,
) -> Result<Versionstamp, SignInRefusal> {
    kv.set_if(key, value.into_bytes(), None)
        .await
        .map_err(|error| stored(&error))?
        .ok_or(SignInRefusal::Unrandom)
}

/// The record at `key` and its versionstamp, where there is one.
///
/// # Errors
///
/// [`SignInRefusal::Store`] where the store did not answer.
pub(crate) async fn read<K: Kv + ?Sized>(
    kv: &K,
    key: &[String],
) -> Result<Option<Stamped>, SignInRefusal> {
    kv.get(key).await.map_err(|error| stored(&error))
}

/// The record at `key`, taken: read and removed in one step that only one
/// of any number of requests wins, so what it holds is used once.
///
/// None where there is none, or another request took it first.
///
/// # Errors
///
/// [`SignInRefusal::Store`] where the store did not answer.
#[cfg(any(feature = "oauth", feature = "passkey", feature = "password"))]
pub(crate) async fn take<K: Kv + ?Sized>(
    kv: &K,
    key: &[String],
) -> Result<Option<Vec<u8>>, SignInRefusal> {
    let Some(stamped) = read(kv, key).await? else {
        return Ok(None);
    };
    let removed = kv
        .delete_if(key, stamped.versionstamp)
        .await
        .map_err(|error| stored(&error))?;
    Ok(removed.then_some(stamped.value))
}

/// The record at `key` removed, whatever it holds; nothing where there is
/// none.
///
/// # Errors
///
/// [`SignInRefusal::Store`] where the store did not answer.
pub(crate) async fn remove<K: Kv + ?Sized>(kv: &K, key: &[String]) -> Result<(), SignInRefusal> {
    // One written again by another request each time it was read is left:
    // what is there is one write newer, and opens as little as what was
    // read. Where somebody is told that it is gone, or it opens something
    // still, `gone` and `ended` say whether it is.
    removed(kv, key).await?;
    Ok(())
}

/// The record at `key` removed, and refused where it is still there: for
/// one whose holder is told that it opens nothing any more.
///
/// # Errors
///
/// [`SignInRefusal::Store`] where the store did not answer, or another
/// request wrote the record each time it was read.
pub(crate) async fn gone<K: Kv + ?Sized>(kv: &K, key: &[String]) -> Result<(), SignInRefusal> {
    ended(kv, key).await?;
    Ok(())
}

/// The record at `key` removed as [`gone`] removes it, and whether it was
/// this request that did: not where there was none, or another took it.
///
/// # Errors
///
/// As [`gone`] says.
pub(crate) async fn ended<K: Kv + ?Sized>(kv: &K, key: &[String]) -> Result<bool, SignInRefusal> {
    removed(kv, key).await?.ok_or(CONTENDED)
}

/// Whether it was this request that removed what was kept at `key`; none
/// where it is kept still.
async fn removed<K: Kv + ?Sized>(kv: &K, key: &[String]) -> Result<Option<bool>, SignInRefusal> {
    for _ in 0..TRIES {
        let Some(stamped) = read(kv, key).await? else {
            return Ok(Some(false));
        };
        let deleted = kv
            .delete_if(key, stamped.versionstamp)
            .await
            .map_err(|error| stored(&error))?;
        if deleted {
            return Ok(Some(true));
        }
    }
    Ok(None)
}

/// `value` written at `key`, over whatever is there.
///
/// # Errors
///
/// [`SignInRefusal::Store`] where the store did not answer, or another
/// request wrote the record each time it was read.
pub(crate) async fn put_over<K: Kv + ?Sized>(
    kv: &K,
    key: &[String],
    value: &str,
) -> Result<(), SignInRefusal> {
    for _ in 0..TRIES {
        let stamp = read(kv, key).await?.map(|stamped| stamped.versionstamp);
        if written(kv, key, value, stamp).await? {
            return Ok(());
        }
    }
    Err(CONTENDED)
}

/// Whether `value` was written at `key`, where what is there is still what
/// was read under `stamp`.
///
/// # Errors
///
/// [`SignInRefusal::Store`] where the store did not answer.
pub(crate) async fn written<K: Kv + ?Sized>(
    kv: &K,
    key: &[String],
    value: &str,
    stamp: Option<Versionstamp>,
) -> Result<bool, SignInRefusal> {
    kv.set_if(key, value.as_bytes().to_vec(), stamp)
        .await
        .map(|stamp| stamp.is_some())
        .map_err(|error| stored(&error))
}

/// A record read back: one JSON object, each key once.
pub(crate) struct Record<'t>(Document<'t>);

impl<'t> Record<'t> {
    /// The record `text` holds, where it is one JSON object with each key
    /// once.
    pub(crate) fn read(text: &'t str) -> Option<Self> {
        parse_object(text.as_bytes(), &Options::new())
            .ok()
            .map(Self)
    }

    /// The value of `name`, as JSON writes it.
    fn member(&self, name: &str) -> Option<Value<'_>> {
        self.0
            .root()
            .get(Step::Key(name))
            .map(|member| member.value())
    }

    /// The text `name` holds, where it holds one.
    pub(crate) fn text(&self, name: &str) -> Option<&str> {
        match self.member(name)? {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    /// The whole number `name` holds, where it holds one an `i64` holds.
    pub(crate) fn number(&self, name: &str) -> Option<i64> {
        match self.member(name)? {
            Value::Number(written) => written.parse().ok(),
            _ => None,
        }
    }

    /// The JSON `name` holds, as it is written.
    #[cfg(feature = "passkey")]
    pub(crate) fn raw(&self, name: &str) -> Option<&str> {
        self.0
            .root()
            .get(Step::Key(name))
            .map(|member| member.raw())
    }
}

#[cfg(test)]
mod tests;
