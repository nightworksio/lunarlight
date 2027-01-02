//! An object put in parts, S3's multipart upload: the requests that begin it,
//! put a part, join the parts or let go of them, those that name the uploads
//! nobody finished, and their answers read.
//!
//! The parts stand at no key until they are joined, so a reader is answered
//! the old object or the new one. An upload that is neither joined nor let go
//! of is kept, and paid for, until it is: [`Bucket::uploads`] names them.
//!
//! Every part but the last holds 5 MiB at least, and they are numbered from
//! one to [`MOST_PARTS`].

use std::fmt::Write as _;

use jiff::Timestamp;
use lunarlight_http::{Method, Request, Response, status};
use lunarlight_secret::SecretText;
use lunarlight_xml::Escape;

use super::listing::{escapes, plain};
use super::{
    Bucket, MOST_KEY_BYTES, MOST_LISTING_BYTES, MOST_REFUSAL_BYTES, OCTETS, S3Error, S3Kind, code,
    document, element, refusal, said,
};
use crate::canonical::encoded;

/// The most parts an upload has, as S3 numbers them.
pub const MOST_PARTS: u16 = 10_000;

/// The most uploads one answer names: as many as S3 names at most.
pub const MOST_UPLOADS: usize = 1000;

/// The code S3 answers an upload it does not know with: one that was joined or
/// let go of.
const NO_SUCH_UPLOAD: &str = "NoSuchUpload";

/// The namespace of the document the parts are joined by.
const NAMESPACE: &str = "http://s3.amazonaws.com/doc/2006-03-01/";

impl Bucket {
    /// The request that begins an upload in parts to `key`: [`begun`] reads
    /// its answer. Each begins one more, so it is not one to send again where
    /// it went unanswered.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url).
    pub fn begin(&self, key: &str) -> Result<Request, S3Error> {
        let request = self.queried(Method::Post, key, "uploads=")?;
        Ok(request.header("Content-Type", SecretText::plain(OCTETS)))
    }

    /// The request that puts `contents` as the part `number` of `upload` to
    /// `key`: [`part_tag`] reads its answer. The contents may be a secret, so
    /// the body is sealed. Sending it again puts the same part.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url), and [`S3Kind::Part`] where `number` is not one
    /// S3 gives a part.
    pub fn put_part(
        &self,
        key: &str,
        upload: &str,
        number: u16,
        contents: Vec<u8>,
    ) -> Result<Request, S3Error> {
        if !(1..=MOST_PARTS).contains(&number) {
            return Err(S3Error::new(S3Kind::Part));
        }
        let query = format!("partNumber={number}&{}", identified(upload));
        let request = self.queried(Method::Put, key, &query)?;
        Ok(request.sealed_body(contents).repeatable())
    }

    /// The request that joins the parts of `upload` to `key`, whose `tags` are
    /// in the order of their numbers, from one: [`joined`] reads its answer.
    ///
    /// Sent again once it was done, S3 answers that it knows no such upload,
    /// so it is not one to send again where it went unanswered.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url), and [`S3Kind::Part`] where there is no tag, or
    /// more than [`MOST_PARTS`], or one holds a character no XML does.
    pub fn join(&self, key: &str, upload: &str, tags: &[String]) -> Result<Request, S3Error> {
        let mut body = format!("<CompleteMultipartUpload xmlns=\"{NAMESPACE}\">");
        if tags.is_empty() || tags.len() > usize::from(MOST_PARTS) {
            return Err(S3Error::new(S3Kind::Part));
        }
        for (number, tag) in (1_u16..).zip(tags) {
            let tag = Escape::new().greater(true).text(tag);
            let tag = tag.map_err(|_| S3Error::new(S3Kind::Part))?;
            // Writing into a `String` does not fail.
            let _ = write!(
                body,
                "<Part><PartNumber>{number}</PartNumber><ETag>{tag}</ETag></Part>"
            );
        }
        body.push_str("</CompleteMultipartUpload>");
        let request = self.queried(Method::Post, key, &identified(upload))?;
        Ok(request
            .header("Content-Type", SecretText::plain("application/xml"))
            .body(body))
    }

    /// The request that lets go of `upload` to `key` and every part of it:
    /// [`let_gone`] reads its answer.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url).
    pub fn let_go(&self, key: &str, upload: &str) -> Result<Request, S3Error> {
        let request = self.queried(Method::Delete, key, &identified(upload))?;
        Ok(request.repeatable())
    }

    /// The request for the uploads to a key that begins with `prefix`, begun
    /// and neither joined nor let go of, by key and then by when they were
    /// begun, at most [`MOST_UPLOADS`] of them, those after `after` where it
    /// names one by its key and its id: [`uploads`] reads its answer. An empty
    /// `prefix` is every upload of the bucket, whoever began it.
    ///
    /// # Errors
    ///
    /// [`S3Kind::Key`] where `prefix`, or the key it goes on after, is longer
    /// than [`MOST_KEY_BYTES`].
    pub fn uploads(&self, prefix: &str, after: Option<(&str, &str)>) -> Result<Request, S3Error> {
        let (key, upload) = after.unwrap_or_default();
        if key.len() > MOST_KEY_BYTES || prefix.len() > MOST_KEY_BYTES {
            return Err(S3Error::new(S3Kind::Key));
        }
        // The names in the order S3 signs them in, each value escaped.
        let mut url = format!("{}?encoding-type=url", self.url);
        // Writing into a `String` does not fail.
        if after.is_some() {
            let _ = write!(url, "&key-marker={}", encoded(key.as_bytes()));
        }
        let prefix = encoded(prefix.as_bytes());
        let _ = write!(url, "&max-uploads={MOST_UPLOADS}&prefix={prefix}");
        if after.is_some() {
            let _ = write!(url, "&upload-id-marker={}", encoded(upload.as_bytes()));
        }
        url.push_str("&uploads=");
        Ok(Request::new(Method::Get, SecretText::plain(url)).at_most(MOST_LISTING_BYTES))
    }

    /// The request `method` of `key` with `query`, its names in the order S3
    /// signs them in.
    fn queried(&self, method: Method, key: &str, query: &str) -> Result<Request, S3Error> {
        let url = format!("{}?{query}", self.url(key)?);
        Ok(Request::new(method, SecretText::plain(url)).at_most(MOST_REFUSAL_BYTES))
    }
}

/// The query's name of `upload`.
fn identified(upload: &str) -> String {
    format!("uploadId={}", encoded(upload.as_bytes()))
}

/// What the answer to [`Bucket::begin`] calls the upload.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused, and [`S3Kind::Part`] where its
/// answer names no upload.
pub fn begun(response: &Response) -> Result<String, S3Error> {
    if !response.succeeded() {
        return Err(refusal(response));
    }
    let text = response.body.as_deref().map(said).unwrap_or_default();
    headed(&text, "InitiateMultipartUploadResult")
        .and_then(|result| plain(element(result, "UploadId")?, false))
        .filter(|upload| !upload.is_empty())
        .ok_or_else(|| S3Error::new(S3Kind::Part))
}

/// The tag the answer to [`Bucket::put_part`] gave the part.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused, and [`S3Kind::Part`] where its
/// answer has no `ETag`.
pub fn part_tag(response: &Response) -> Result<String, S3Error> {
    if !response.succeeded() {
        return Err(refusal(response));
    }
    let tag = response.headers.get("ETag");
    tag.map(|tag| tag.expose().as_str().to_owned())
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| S3Error::new(S3Kind::Part))
}

/// What the answer to [`Bucket::join`] says: that the object is there, whole.
///
/// S3 may begin its answer with a `200` before the parts are joined and say
/// in its body that they were not, so a body that names no object is a
/// refusal whatever the status.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused.
pub fn joined(response: &Response) -> Result<(), S3Error> {
    let text = response.body.as_deref().map(said).unwrap_or_default();
    if response.succeeded() && headed(&text, "CompleteMultipartUploadResult").is_some() {
        Ok(())
    } else {
        Err(refusal(response))
    }
}

/// What the answer to [`Bucket::let_go`] says: that S3 keeps no such upload,
/// which it does not where it knows none either.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused.
pub fn let_gone(response: &Response) -> Result<(), S3Error> {
    let text = response.body.as_deref().map(said).unwrap_or_default();
    let unknown = response.status == status::NOT_FOUND
        && document(&text).and_then(code) == Some(NO_SUCH_UPLOAD);
    if response.succeeded() || unknown {
        Ok(())
    } else {
        Err(refusal(response))
    }
}

/// An upload begun and neither joined nor let go of.
///
/// A key may name whose a file is: this is the listing itself, and shows it
/// as any value shows what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unfinished {
    /// The key it is to.
    pub key: String,
    /// What S3 calls it.
    pub upload: String,
    /// When it was begun.
    pub begun: Timestamp,
}

/// The uploads the answer to [`Bucket::uploads`] names: none where S3 has no
/// more of them.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused, and [`S3Kind::Listing`] where its
/// answer is no such listing read whole, or names an upload with no key, no id
/// or no time.
pub fn uploads(response: &Response) -> Result<Vec<Unfinished>, S3Error> {
    if !response.succeeded() {
        return Err(refusal(response));
    }
    read(response).ok_or_else(|| S3Error::new(S3Kind::Listing))
}

/// The uploads `response` names, where it is a listing of them, whole.
fn read(response: &Response) -> Option<Vec<Unfinished>> {
    let text = std::str::from_utf8(response.body.as_deref()?).ok()?;
    let result = headed(text, "ListMultipartUploadsResult")?;
    let escaped = escapes(result);
    let uploads = result.split("<Upload>").skip(1);
    uploads
        .map(|from| {
            let (inside, _) = from.split_once("</Upload>")?;
            Some(Unfinished {
                key: plain(element(inside, "Key")?, escaped)?,
                upload: plain(element(inside, "UploadId")?, false)?,
                begun: element(inside, "Initiated")?.parse().ok()?,
            })
        })
        .collect()
}

/// What the document `text` holds in its element `name`, whose start may have
/// attributes, where the element ends.
fn headed<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let (_, inside) = text.split_once(&format!("<{name}"))?;
    let (inside, _) = inside.split_once(&format!("</{name}>"))?;
    Some(inside)
}

#[cfg(test)]
mod tests;
