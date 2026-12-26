//! The keys of a bucket, named in the order of their bytes: the request
//! that asks for them, S3's `ListObjectsV2`, and its answer read.
//!
//! The answer is XML, of which only what S3 writes is read: the keys in
//! its `Contents`, the prefixes in its `CommonPrefixes`, and whether it
//! holds more. The request asks for each key escaped as a URL writes it,
//! so a key is read whatever bytes it holds, a line end and a control
//! character among them, which XML has no way to write. An answer that
//! is not such a document, whole, is refused rather than read in part: a
//! listing cut short is a bucket taken for emptier than it is.

use std::fmt::Write as _;

use lunarlight_encoding::percent::unescape;
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::SecretText;

use super::{Bucket, MOST_KEY_BYTES, S3Error, S3Kind, element, refusal};
use crate::canonical::encoded;

/// The most keys and prefixes one answer names: as many as S3 names at
/// most.
pub const MOST_KEYS: usize = 1000;

/// The most bytes of a listing that are read: [`MOST_KEYS`] keys of
/// [`MOST_KEY_BYTES`], each byte escaped as three, with what S3 writes of
/// each object beside its key.
pub const MOST_LISTING_BYTES: usize = 4 * 1024 * 1024;

/// The most bytes of what a listing goes on after: a key, and the four
/// bytes of the last character there is, which is what sorts after every
/// key below a prefix.
pub const MOST_AFTER_BYTES: usize = 1028;

/// The element S3's answer to a listing is.
const RESULT: &str = "ListBucketResult";

/// What S3 says its keys are escaped as, where it was asked to.
const ESCAPED: &str = "url";

impl Bucket {
    /// The request for the keys that begin with `prefix` and sort after
    /// `after`, in the order of their bytes, at most [`MOST_KEYS`] of
    /// them: [`listed`] reads its answer. An empty `after` is before every
    /// key, and `after` need be no key the bucket holds.
    ///
    /// Where `deep` is `false`, a key that holds a `/` after the prefix is
    /// not named itself: what it begins with, up to and with that `/`, is
    /// named once among the answer's prefixes.
    ///
    /// # Errors
    ///
    /// [`S3Kind::Key`] where `prefix` is longer than [`MOST_KEY_BYTES`] or
    /// `after` than [`MOST_AFTER_BYTES`].
    pub fn list(&self, prefix: &str, after: &str, deep: bool) -> Result<Request, S3Error> {
        if prefix.len() > MOST_KEY_BYTES || after.len() > MOST_AFTER_BYTES {
            return Err(S3Error::new(S3Kind::Key));
        }
        // The names in the order S3 signs them in, each value escaped.
        let mut url = format!("{}?", self.url);
        if !deep {
            url.push_str("delimiter=%2F&");
        }
        // Writing into a `String` does not fail.
        let _ = write!(
            url,
            "encoding-type={ESCAPED}&list-type=2&max-keys={MOST_KEYS}&prefix={}",
            encoded(prefix.as_bytes())
        );
        if !after.is_empty() {
            let _ = write!(url, "&start-after={}", encoded(after.as_bytes()));
        }
        Ok(Request::new(Method::Get, SecretText::plain(url)).at_most(MOST_LISTING_BYTES))
    }
}

/// What the answer to [`Bucket::list`] names: the keys, the prefixes that
/// stand for the keys below them, and where to ask on.
///
/// A key may name whose a file is, so an error never holds one; this is
/// the listing itself, and shows them as any value shows what it holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    keys: Vec<String>,
    prefixes: Vec<String>,
    more: Option<String>,
}

impl Listed {
    /// The keys, in the order of their bytes.
    #[must_use]
    pub fn keys(&self) -> &[String] {
        &self.keys
    }

    /// What the keys that were not named begin with, each ending in the
    /// `/` it was cut at, in the order of their bytes: none in the answer
    /// to a request that went deep.
    #[must_use]
    pub fn prefixes(&self) -> &[String] {
        &self.prefixes
    }

    /// What to ask on after, where the bucket holds more than the answer
    /// named: the last key or prefix it named, whichever sorts last.
    #[must_use]
    pub fn more(&self) -> Option<&str> {
        self.more.as_deref()
    }

    /// The keys, the prefixes, and what to ask on after.
    #[must_use]
    pub fn into_parts(self) -> (Vec<String>, Vec<String>, Option<String>) {
        (self.keys, self.prefixes, self.more)
    }
}

/// What the answer to [`Bucket::list`] names.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused, and [`S3Kind::Listing`] where
/// its answer is no listing read whole: no `ListBucketResult` that ends,
/// one that does not say whether it holds more, a name that is not text
/// as S3 escapes it, or one that says it holds more and names nothing to
/// ask on after.
pub fn listed(response: &Response) -> Result<Listed, S3Error> {
    if !response.succeeded() {
        return Err(refusal(response));
    }
    read(response).ok_or_else(|| S3Error::new(S3Kind::Listing))
}

/// The listing `response` holds, where it holds one whole.
fn read(response: &Response) -> Option<Listed> {
    let text = std::str::from_utf8(response.body.as_deref()?).ok()?;
    let (_, result) = text.split_once(&format!("<{RESULT}"))?;
    // An answer cut at the bound it was read within does not end.
    let (result, _) = result.split_once(&format!("</{RESULT}>"))?;
    let truncated = match element(result, "IsTruncated")? {
        "true" => true,
        "false" => false,
        _ => return None,
    };
    let escaped = escapes(result);
    let keys = named(result, "Contents", "Key", escaped)?;
    let prefixes = named(result, "CommonPrefixes", "Prefix", escaped)?;
    // S3 names keys and prefixes in one order, so the last it named is
    // the one of the two that sorts last. Nothing sorts before a name.
    let last = keys.last().max(prefixes.last());
    let more = if truncated { Some(last?.clone()) } else { None };
    Some(Listed {
        keys,
        prefixes,
        more,
    })
}

/// Whether the listing `result` says its keys are escaped as a URL writes
/// them.
pub(super) fn escapes(result: &str) -> bool {
    element(result, "EncodingType") == Some(ESCAPED)
}

/// What each `block` of `text` names in its `name`, where every block
/// ends and names one.
fn named(text: &str, block: &str, name: &str, escaped: bool) -> Option<Vec<String>> {
    let (open, close) = (format!("<{block}>"), format!("</{block}>"));
    let blocks = text.split(open.as_str()).skip(1);
    blocks
        .map(|from| {
            let (inside, _) = from.split_once(close.as_str())?;
            plain(element(inside, name)?, escaped)
        })
        .collect()
}

/// The name `text` writes. One that holds a `&` or a `<` is not read:
/// escaped as a URL writes it a name holds neither, and one that is not
/// holds a reference this does not resolve, which read as it stands would
/// be another key.
pub(super) fn plain(text: &str, escaped: bool) -> Option<String> {
    if text.contains(['&', '<']) {
        return None;
    }
    if escaped {
        unescaped(text)
    } else {
        Some(text.to_owned())
    }
}

/// The text `escaped` writes as S3 escapes a key: a `+` is a space, and a
/// `%` with two hexadecimal digits the byte they name. Nothing where a
/// `%` starts no such escape, or the bytes are no UTF-8.
fn unescaped(escaped: &str) -> Option<String> {
    let mut rest = escaped.as_bytes();
    let mut bytes = Vec::with_capacity(rest.len());
    while let Some((&byte, after)) = rest.split_first() {
        let (written, more) = match byte {
            b'%' => unescape(rest)?,
            b'+' => (b' ', after),
            _ => (byte, after),
        };
        bytes.push(written);
        rest = more;
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests;
