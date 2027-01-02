//! An object read a piece at a time, for one too large to be held whole: what
//! S3 says of it before it is read, and one range of its bytes, of the version
//! it said and of no other.
//!
//! Each piece names the version by its entity tag, in an `If-Match`, and S3
//! answers `412` where another object is at the key. The tag of the answer is
//! held to it as well, so that a service that passes the condition over is not
//! read as one that kept it.

use jiff::Timestamp;
use lunarlight_http::range::{ByteRange, Part, Received, received};
use lunarlight_http::{EntityTag, Method, Request, Response, status};
use lunarlight_secret::SecretText;

use super::{
    Bucket, LAST_MODIFIED, MOST_REFUSAL_BYTES, PRECONDITION_FAILED, S3Error, S3Kind, absent, found,
    refusal,
};

impl Bucket {
    /// The request for the bytes `piece` is of what `key` holds, where the
    /// object there has the entity tag `tag`, as [`stored`] says it:
    /// [`piece`] reads its answer.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url).
    pub fn get_piece(&self, key: &str, tag: &str, piece: Part) -> Result<Request, S3Error> {
        let most = usize::try_from(piece.length()).unwrap_or(usize::MAX);
        let range = format!("bytes={}-{}", piece.first(), piece.last());
        Ok(self
            .request(Method::Get, key)?
            .header("Range", SecretText::plain(range))
            .header("If-Match", SecretText::plain(tag))
            .at_most(most.max(MOST_REFUSAL_BYTES)))
    }
}

/// What S3 says of an object without sending it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stored {
    /// How many bytes it is.
    pub length: u64,
    /// Its entity tag, as an `ETag` writes one: a strong one, which every
    /// object put in its place has another of.
    pub tag: String,
    /// When it was last put, where S3 says.
    pub modified: Option<Timestamp>,
}

/// What the answer to [`Bucket::head`] says of the object; nothing where the
/// key holds none, as [`found`] reads that.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused, and [`S3Kind::Unversioned`] where it
/// answered an object with no length or no strong tag, whose pieces could not
/// be told from another's.
pub fn stored(response: &Response) -> Result<Option<Stored>, S3Error> {
    if !found(response)? {
        return Ok(None);
    }
    let header = |name| response.headers.get(name);
    let told = header(LAST_MODIFIED);
    let tag = header("ETag").map(|tag| tag.expose().as_str().to_owned());
    let strong = |tag: &String| EntityTag::read(tag).is_some_and(|tag| !tag.is_weak());
    match (response.announced_length(), tag.filter(strong)) {
        (Some(length), Some(tag)) => Ok(Some(Stored {
            length,
            tag,
            modified: told.and_then(|told| lunarlight_http::http_date(told.expose().as_str())),
        })),
        _ => Err(S3Error::new(S3Kind::Unversioned)),
    }
}

/// The bytes the answer to [`Bucket::get_piece`] holds: every one of `piece`,
/// of the object tagged `tag`.
///
/// # Errors
///
/// [`S3Kind::Changed`] where another object, or none, is at the key;
/// [`S3Kind::Piece`] where the answer is not those bytes, as of a service that
/// answers no range; and [`S3Kind::Refused`] where S3 refused.
pub fn piece(response: Response, tag: &str, piece: Part) -> Result<Vec<u8>, S3Error> {
    let gone = response.status == status::NOT_FOUND && absent(&response);
    if gone || response.status == PRECONDITION_FAILED {
        return Err(S3Error::new(S3Kind::Changed));
    }
    if !response.succeeded() {
        return Err(refusal(&response));
    }
    let answered = response.headers.get("ETag");
    if answered.is_some_and(|answered| answered.expose().as_str() != tag) {
        return Err(S3Error::new(S3Kind::Changed));
    }
    let range = received(ByteRange::span(piece.first(), piece.last()), &response);
    let whole = |body: &Vec<u8>| u64::try_from(body.len()) == Ok(piece.length());
    match (range, response.body.filter(whole)) {
        (Ok(Received::Part(range)), Some(body)) if range.part() == Some(piece) => Ok(body),
        _ => Err(S3Error::new(S3Kind::Piece)),
    }
}

#[cfg(test)]
mod tests;
