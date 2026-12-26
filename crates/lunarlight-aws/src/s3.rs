//! Amazon S3's objects: a key read whole within a bound, asked after,
//! written whole, written only where it holds nothing, and taken away,
//! the keys of a bucket named in order, and a form by which a browser
//! uploads one, as requests to sign and answers to read.
//!
//! A platform with no file system of its own keeps its files in a bucket,
//! as a Lambda function keeps them in S3, and a service that speaks S3's
//! API stands in for it elsewhere, R2's own among them. Each request is a
//! value to sign with a [`Signer`](crate::Signer) for [`SERVICE`] under
//! [`Rules::S3`](crate::Rules::S3), and send through any client; each
//! answer is read here.
//!
//! A bucket is reached by its path, `<endpoint>/<bucket>/<key>`, which
//! every service that speaks S3's API takes, a local stand-in and a bucket
//! whose name holds a dot among them, where the bucket as the first label
//! of the host takes neither. A key is written into the path a segment at
//! a time, every byte that is not unreserved escaped, as S3 signs it.
//!
//! What S3 says of a key it does not hold depends on the caller's rights:
//! a caller that may list the bucket is answered `404`, and one that may
//! not `403`, which is read as the refusal it is. Give the role
//! `s3:ListBucket` on the bucket, so that a key that is not there is read
//! as absent.

use std::fmt;

use jiff::Timestamp;
use lunarlight_http::{Method, Request, Response, ServiceAnswer, TooLong, http_date, status};
use lunarlight_secret::SecretText;
use lunarlight_secret::withheld::Quoted;

use crate::canonical::encoded;
use crate::endpoint::Endpoint;

mod listing;
mod parts;
mod pieces;
mod upload;

pub use listing::{Listed, MOST_AFTER_BYTES, MOST_KEYS, MOST_LISTING_BYTES, listed};
pub use parts::{MOST_PARTS, MOST_UPLOADS, Unfinished, begun, joined, let_gone, part_tag, uploads};
pub use pieces::{Stored, piece, stored};
pub use upload::{FILE_FIELD, PostForm, Upload};

/// The first label of S3's host, and the name it signs with.
pub const SERVICE: &str = "s3";

/// S3's identifier, by which [`configured`](crate::configured) reads the
/// variable naming its endpoint, `AWS_ENDPOINT_URL_S3`.
pub const SERVICE_ID: &str = "S3";

/// The most bytes of UTF-8 a key is written in, as S3 takes one.
pub const MOST_KEY_BYTES: usize = 1024;

/// The most bytes of a refusal that are read: S3's error document is a few
/// hundred bytes, so this reads its code and its message whole.
pub const MOST_REFUSAL_BYTES: usize = 8 * 1024;

/// The most characters of what a refusal says that its error quotes. A
/// service's reason is a sentence; a page of HTML is not one.
pub const MOST_SAID: usize = 300;

/// The longest error code a refusal is named by.
const MOST_CODE: usize = 64;

/// The code S3 answers a key it does not hold with, where the caller may
/// list the bucket.
const NO_SUCH_KEY: &str = "NoSuchKey";

/// How many bytes a bucket's name is written in, as S3 names one.
const BUCKET_NAME: (usize, usize) = (3, 63);

/// The media type an object is written as: bytes, which S3 hands back as
/// it was given.
const OCTETS: &str = "application/octet-stream";

/// What `If-None-Match` names in a put that an object already there
/// refuses: any object at all.
const ANY: &str = "*";

/// The status S3 answers a put with where the condition it carried did not
/// hold: an object is there.
const PRECONDITION_FAILED: u16 = 412;

/// The header S3 tells when an object was last put in.
const LAST_MODIFIED: &str = "Last-Modified";

/// A bucket, reached by its path at an endpoint.
///
/// None of it is a secret: the endpoint holds no login, and the caller is
/// known to S3 by the signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bucket {
    name: String,
    url: String,
}

impl Bucket {
    /// The bucket `name` at `endpoint`: S3's own in a region,
    /// `Endpoint::regional(SERVICE, region)`, or one another service that
    /// speaks S3's API is reached at.
    ///
    /// # Errors
    ///
    /// [`S3Kind::Bucket`] where `name` is not one S3 gives a bucket: 3 to
    /// 63 bytes of lower-case ASCII letters, digits, `.` and `-`, its first
    /// and its last a letter or a digit.
    pub fn new(name: &str, endpoint: &Endpoint) -> Result<Self, S3Error> {
        let (least, most) = BUCKET_NAME;
        let byte = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
        let named = (least..=most).contains(&name.len())
            && name
                .bytes()
                .all(|each| byte(each) || each == b'.' || each == b'-')
            && name.bytes().next().is_some_and(byte)
            && name.bytes().last().is_some_and(byte);
        if !named {
            return Err(S3Error::new(S3Kind::Bucket));
        }
        Ok(Self {
            name: name.to_owned(),
            url: endpoint.at(&format!("/{name}")),
        })
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The URL of `key` in the bucket: each segment of the key escaped, every
    /// byte of it that is not unreserved written as `%` and two capital
    /// hexadecimal digits.
    ///
    /// # Errors
    ///
    /// [`S3Kind::Key`] where `key` is empty, longer than
    /// [`MOST_KEY_BYTES`], or has a segment that is `.` or `..`, which a
    /// client that reads a URL as browsers do resolves before it sends, so
    /// that another key than the one signed would be asked for.
    pub fn url(&self, key: &str) -> Result<String, S3Error> {
        let dotted = key
            .split('/')
            .any(|segment| segment == "." || segment == "..");
        if key.is_empty() || key.len() > MOST_KEY_BYTES || dotted {
            return Err(S3Error::new(S3Kind::Key));
        }
        let path: Vec<String> = key
            .split('/')
            .map(|segment| encoded(segment.as_bytes()))
            .collect();
        Ok(format!("{}/{}", self.url, path.join("/")))
    }

    /// The request for what `key` holds, reading at most `most` bytes of
    /// it, and at least [`MOST_REFUSAL_BYTES`], so that a refusal is read
    /// whatever the bound: [`object`] holds the object to `most`.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url).
    pub fn get(&self, key: &str, most: u64) -> Result<Request, S3Error> {
        let most = usize::try_from(most).unwrap_or(usize::MAX);
        Ok(self
            .request(Method::Get, key)?
            .at_most(most.max(MOST_REFUSAL_BYTES)))
    }

    /// The request that asks whether `key` holds an object, and reads none
    /// of it: [`found`] reads its answer.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url).
    pub fn head(&self, key: &str) -> Result<Request, S3Error> {
        self.request(Method::Head, key)
    }

    /// The request that puts `contents` at `key`, whole, in place of any
    /// object there: [`done`] reads its answer. S3 keeps an object whole or
    /// not at all, so a reader is answered the old object or the new one.
    ///
    /// The contents may be a secret, so the body is sealed: shown by its
    /// length alone. Sending it again puts the same bytes, so it may be sent
    /// again where it went unanswered.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url).
    pub fn put(&self, key: &str, contents: Vec<u8>) -> Result<Request, S3Error> {
        Ok(self
            .request(Method::Put, key)?
            .header("Content-Type", SecretText::plain(OCTETS))
            .sealed_body(contents)
            .repeatable())
    }

    /// The request that puts `contents` at `key`, whole, only where the
    /// bucket holds no object there: [`put_new`] reads its answer. S3
    /// decides in the one request, by its `If-None-Match: *`, so of two
    /// writers at once one is answered that it put.
    ///
    /// Sent again where it went unanswered, it is answered that an object
    /// is there, which may be the one it put itself the first time: so it
    /// is not marked as one to send again, and a caller whose request went
    /// unanswered reads the key to learn which.
    ///
    /// S3 and R2 hold to the header. A service that speaks S3's API and
    /// does not know it puts over the object there.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url).
    pub fn put_absent(&self, key: &str, contents: Vec<u8>) -> Result<Request, S3Error> {
        Ok(self
            .request(Method::Put, key)?
            .header("Content-Type", SecretText::plain(OCTETS))
            .header("If-None-Match", SecretText::plain(ANY))
            .sealed_body(contents))
    }

    /// The request that takes the object at `key` away: [`done`] reads its
    /// answer. S3 answers it alike whether or not an object was there, so
    /// it may be sent again where it went unanswered.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url).
    pub fn delete(&self, key: &str) -> Result<Request, S3Error> {
        Ok(self.request(Method::Delete, key)?.repeatable())
    }

    /// The request `method` of `key`, reading at most a refusal's bytes.
    fn request(&self, method: Method, key: &str) -> Result<Request, S3Error> {
        let url = self.url(key)?;
        Ok(Request::new(method, SecretText::plain(url)).at_most(MOST_REFUSAL_BYTES))
    }
}

/// What the answer to [`Bucket::get`] holds: the object, where it holds
/// at most `most` bytes; nothing where the bucket holds no object at the
/// key.
///
/// A `404` is a key that is not there unless it names another code than
/// `NoSuchKey`, as `NoSuchBucket`: a bucket that is not there is a
/// setting to correct, not an absent file.
///
/// # Errors
///
/// [`S3Kind::TooLarge`] where the object holds more than `most` bytes, or
/// more than the request read, naming the least of the two limits, the one
/// that held; [`S3Kind::Refused`] where S3 refused.
pub fn object(response: Response, most: u64) -> Result<Option<Vec<u8>>, S3Error> {
    if response.status == status::NOT_FOUND && absent(&response) {
        return Ok(None);
    }
    if !response.succeeded() {
        return Err(refusal(&response));
    }
    let fits = |body: &Vec<u8>| u64::try_from(body.len()).is_ok_and(|length| length <= most);
    match response.body {
        Some(body) if fits(&body) => Ok(Some(body)),
        _ => {
            let bound = usize::try_from(most).unwrap_or(usize::MAX);
            Err(TooLong::new(response.most.min(bound)).into())
        }
    }
}

/// What the answer to [`Bucket::head`] says: whether the key holds an
/// object.
///
/// The answer to a `HEAD` has no body, so a `404` is read as a key that is
/// not there whatever is missing: a bucket that is not there is told by the
/// read or the write that follows.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused.
pub fn found(response: &Response) -> Result<bool, S3Error> {
    if response.succeeded() {
        Ok(true)
    } else if response.status == status::NOT_FOUND {
        Ok(false)
    } else {
        Err(refusal(response))
    }
}

/// What the answer to [`Bucket::put`] or [`Bucket::delete`] says: that it
/// was done.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused.
pub fn done(response: &Response) -> Result<(), S3Error> {
    if response.succeeded() {
        Ok(())
    } else {
        Err(refusal(response))
    }
}

/// What the answer to [`Bucket::put_absent`] says: whether the object was
/// put, which it was not where S3 answers `412`, an object being there
/// already.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused, as it does with `409` where
/// another write of the key was under way: nothing was put, and the caller
/// asks again.
pub fn put_new(response: &Response) -> Result<bool, S3Error> {
    if response.succeeded() {
        Ok(true)
    } else if response.status == PRECONDITION_FAILED {
        Ok(false)
    } else {
        Err(refusal(response))
    }
}

/// What the answer to [`Bucket::head`] says of when the object was last
/// put: the time in its `Last-Modified`, or nothing where the key holds no
/// object, as [`found`] reads that.
///
/// # Errors
///
/// [`S3Kind::Refused`] where S3 refused, and [`S3Kind::Undated`] where it
/// answered an object and no time that is an HTTP date.
pub fn modified(response: &Response) -> Result<Option<Timestamp>, S3Error> {
    if !found(response)? {
        return Ok(None);
    }
    let told = response.headers.get(LAST_MODIFIED);
    match told.and_then(|told| http_date(told.expose().as_str())) {
        Some(put) => Ok(Some(put)),
        None => Err(S3Error::new(S3Kind::Undated)),
    }
}

/// Whether a `404` says the key is not there: its error document names
/// `NoSuchKey`, or no code at all.
fn absent(response: &Response) -> bool {
    let text = response.body.as_deref().map(said).unwrap_or_default();
    document(&text)
        .and_then(code)
        .is_none_or(|code| code == NO_SUCH_KEY)
}

/// The refusal `response` is: its status, and the code S3's error
/// document names and what its `Message` says, withheld and cut to
/// [`MOST_SAID`] characters. A body that is no such document is quoted
/// not at all: a page a proxy answered with may echo the request, and so
/// the key.
fn refusal(response: &Response) -> S3Error {
    let refused = |answered| S3Error {
        answered,
        ..S3Error::new(S3Kind::Refused)
    };
    let answered = ServiceAnswer::of(response.status);
    let text = response.body.as_deref().map(said).unwrap_or_default();
    let Some(document) = document(&text) else {
        return refused(answered);
    };
    let message = element(document, "Message")
        .filter(|message| !message.is_empty())
        .map(|message| Quoted::excerpt(message, MOST_SAID));
    refused(answered.coded(code(document)).saying(message))
}

/// What S3's error document in `text` holds, between its `<Error>` and
/// its `</Error>`, where `text` is one.
fn document(text: &str) -> Option<&str> {
    element(text, "Error")
}

/// At most [`MOST_REFUSAL_BYTES`] of `body`, read as UTF-8.
fn said(body: &[u8]) -> String {
    let read = body.get(..MOST_REFUSAL_BYTES).unwrap_or(body);
    String::from_utf8_lossy(read).into_owned()
}

/// The code an error document names, where it names one of ASCII letters
/// and digits.
fn code(text: &str) -> Option<&str> {
    element(text, "Code")
        .filter(|code| (1..=MOST_CODE).contains(&code.len()))
        .filter(|code| code.bytes().all(|byte| byte.is_ascii_alphanumeric()))
}

/// The text between the first `<name>` of `text` and the `</name>` after
/// it, as S3 writes each element of its error document: with no attribute,
/// and nothing in it but text.
fn element<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let (_, after) = text.split_once(&format!("<{name}>"))?;
    let (inside, _) = after.split_once(&format!("</{name}>"))?;
    Some(inside)
}

/// Why a request to S3 was not made, or its answer not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum S3Kind {
    /// A bucket's name is not one S3 gives a bucket.
    Bucket,
    /// A key is empty, longer than S3 takes, or has a segment that is `.`
    /// or `..`, or a listing begins with or goes on after more than a key
    /// holds, or a key to upload to holds `${`, which S3 reads as a name to
    /// fill in.
    Key,
    /// The media type an upload is held to is none, or is not one a form
    /// and a header carry as it is.
    MediaType,
    /// S3 answered with a status that is no success. A write or a removal
    /// answered with a status of 500 or more may still have been done: S3,
    /// or what stands before it, failed, which may be after it was done.
    Refused,
    /// The object holds more bytes than the read takes.
    TooLarge,
    /// S3 answered that an object is there, and not when it was last put.
    Undated,
    /// S3 answered a listing of keys that is not one, or not whole.
    Listing,
    /// A part of an upload has a number S3 gives none, an upload is joined of
    /// no part or of too many, or S3 answered one with no id or no tag.
    Part,
    /// Another object, or none, is at the key than the one whose piece was
    /// asked for: nothing of it was read.
    Changed,
    /// S3 answered that an object is there, and not how long it is or by which
    /// strong tag its version is told.
    Unversioned,
    /// S3 answered a piece of an object with other bytes than those asked for.
    Piece,
}

impl S3Kind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bucket => "bad_bucket",
            Self::Key => "bad_key",
            Self::MediaType => "bad_media_type",
            Self::Refused => "refused",
            Self::TooLarge => "too_large",
            Self::Undated => "undated",
            Self::Listing => "bad_listing",
            Self::Part => "bad_part",
            Self::Changed => "changed",
            Self::Unversioned => "unversioned",
            Self::Piece => "bad_piece",
        }
    }
}

/// Why a request to S3 was not made, or its answer not read: why, and for
/// a refusal its status, the code it names and what S3 said, withheld.
///
/// It never holds a key or what an object holds: a key may name whose a
/// file is, and an object may be a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3Error {
    kind: S3Kind,
    /// What S3 answered: the status, the code and what it said, and the
    /// limit an object too large was read within, as every client of a
    /// service holds them.
    answered: ServiceAnswer,
}

impl S3Error {
    const fn new(kind: S3Kind) -> Self {
        Self {
            kind,
            answered: ServiceAnswer::NONE,
        }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> S3Kind {
        self.kind
    }

    /// The kind's name, as [`S3Kind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }
}

/// An object larger than the read, named by the limit that held.
impl From<TooLong> for S3Error {
    fn from(long: TooLong) -> Self {
        Self {
            answered: long.into(),
            ..Self::new(S3Kind::TooLarge)
        }
    }
}

impl fmt::Display for S3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            S3Kind::Bucket => f.write_str(
                "the bucket's name is not one S3 gives a bucket: 3 to 63 lower-case letters, digits, `.` and `-`",
            ),
            S3Kind::Key => f.write_str(
                "the key is empty, longer than 1024 bytes, or has a segment that is `.` or `..`, or a listing begins with or goes on after more than a key holds, or a key to upload to holds `${`",
            ),
            S3Kind::MediaType => f.write_str(
                "the media type an upload is held to is not one in printable ASCII, such as `image/png`",
            ),
            S3Kind::Refused => {
                f.write_str("S3 answered")?;
                if let Some(status) = self.answered.status() {
                    write!(f, " {status}")?;
                }
                if let Some(code) = self.answered.code() {
                    write!(f, ", {code}")?;
                }
                if let Some(said) = self.answered.said() {
                    write!(f, ": {said}")?;
                }
                Ok(())
            }
            S3Kind::TooLarge => write!(
                f,
                "the object holds more than the read takes{}",
                self.answered.clause()
            ),
            S3Kind::Undated => {
                f.write_str("S3 answered an object and not when it was last put")
            }
            S3Kind::Listing => {
                f.write_str("S3 answered a listing of keys that is not one, or not whole")
            }
            S3Kind::Part => f.write_str(
                "an upload has 1 to 10000 parts, and S3 names each upload and tags each part",
            ),
            S3Kind::Changed => {
                f.write_str("another object, or none, is at the key than the one being read")
            }
            S3Kind::Unversioned => {
                f.write_str("S3 answered an object with no length or no strong entity tag")
            }
            S3Kind::Piece => {
                f.write_str("S3 answered other bytes of the object than those asked for")
            }
        }
    }
}

lunarlight_http::answers!(S3Error.answered:
    status,
    /// Such as `AccessDenied` or `NoSuchBucket`, where a refusal names one
    /// of ASCII letters and digits.
    code,
    /// At most [`MOST_SAID`] characters of the `Message` of a refusal's
    /// error document.
    said,
    /// For an object that held more than was read: the limit that held is
    /// the least of the request's as its client read it and the bound
    /// [`object`] was given.
    most,
);

impl std::error::Error for S3Error {}

#[cfg(test)]
mod tests;
