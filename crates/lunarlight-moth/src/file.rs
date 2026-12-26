//! A file: bytes answered with what they are, the name a browser saves
//! them under, the version they are, and the part of them a request asked
//! for.

pub(crate) mod asked;
mod written;

use std::fmt;
use std::time::SystemTime;

use http::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE,
    X_CONTENT_TYPE_OPTIONS,
};
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use lunarlight_http::conditional::not_modified_keeps;
use lunarlight_http::multipart::safe_name;
use lunarlight_http::percent::encode;
use lunarlight_http::range;
use lunarlight_http::{CacheControl, EntityTag, Kept, MediaType, Revision, media};

pub use self::asked::FileAsked;
use self::asked::Verdict;
pub use self::written::Written;
use crate::answer::{Answer, Answered, Response, empty};
use crate::feature::FeatureRefusal;
use crate::refusal::Refusal;
use crate::stream::counted;

/// A file a handler answers with: its bytes, what they are, and the name
/// they are saved under where it has one.
///
/// It answers `200` with the bytes as `application/octet-stream`, unless
/// [`File::media`] says what they are, with their length, and with
/// `X-Content-Type-Options: nosniff`, so that a browser takes the type's
/// word and does not read a stored upload as a page.
///
/// # Its name
///
/// [`File::attachment`] has a browser save the file under a name, and
/// [`File::inline`] show it and save it under the name where its user asks
/// to. The name is written twice, as RFC 6266 has it: as `filename*`, in
/// UTF-8 as RFC 8187 encodes it, which every current browser reads, and as
/// a `filename` of ASCII for a client that does not, in which each
/// character outside printable ASCII, and each `"`, `\` and `%`, is a `_`.
/// A name is one segment of a path, as
/// `lunarlight_http::multipart::safe_name` says, or the file is not
/// named: nothing is taken out of a name to make it one.
///
/// # Its version
///
/// [`File::etag`] gives the file an entity tag, and [`File::modified`] the
/// time it was last changed, which it answers as `ETag` and
/// `Last-Modified`. A handler that takes [`FileAsked`] and hands it to
/// [`File::asked`] answers what its request asks of them, as
/// `lunarlight-http` weighs a request's conditions, in the order RFC 9110,
/// section 13.2.2 gives:
///
/// - an `If-Match` no strong tag of which is the file's, or without one an
///   `If-Unmodified-Since` the file changed after, is a `412`;
/// - an `If-None-Match` a tag of which is the file's, or without one an
///   `If-Modified-Since` the file did not change after, is a `304`, with
///   the file's `ETag`, or its `Last-Modified` where it has no tag, and no
///   body.
///
/// [`File::kept`] says how long the file is kept, and by whom: a client
/// asks whether it holds the version only of a file it kept.
///
/// # A part of it
///
/// The same [`FileAsked`] answers a `GET` for one range of the bytes, as
/// `lunarlight-http` answers a `Range`: a `206` of the part with its
/// `Content-Range`, or a `416` where the range is past the end. The whole
/// is answered to a request that asks for no range, for several, or for
/// one that cannot be read, and to one whose `If-Range` does not name the
/// file: by a strong tag that is the file's, or where it says no tag by the
/// very second it was last changed at. A weak tag names no bytes, so it never
/// does.
///
/// # A file too large to be held
///
/// [`File::new`] holds the bytes. [`File::written`] holds none: it is handed
/// how long the file is, and writes what was asked of it, the whole or a part,
/// a piece at a time through an [`AnswerStream`](crate::AnswerStream).
/// Everything above is said of it alike. It is packed by nobody, so its tag
/// stays as it is.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, File, FileAsked, FileError};
///
/// async fn report(asked: FileAsked) -> Result<File, FileError> {
///     let file = File::new(b"0123456789".to_vec()).media("text/plain")?;
///     Ok(file.attachment("r\u{e9}sum\u{e9}.txt")?.etag("\"v7\"")?.asked(asked))
/// }
///
/// let app = App::new(()).get("/report", report)?;
/// let request = http::Request::get("/report").header("range", "bytes=2-4").body(Vec::new())?;
/// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!(response.status(), 206);
/// assert_eq!(response.body(), b"234");
/// assert_eq!(response.headers()["content-range"], "bytes 2-4/10");
/// assert_eq!(response.headers()["etag"], "\"v7\"");
/// assert_eq!(
///     response.headers()["content-disposition"],
///     "attachment; filename=\"r_sum_.txt\"; filename*=UTF-8''r%C3%A9sum%C3%A9.txt"
/// );
///
/// // The client that holds that version is told so, and sent no bytes.
/// let held = http::Request::get("/report").header("if-none-match", "\"v7\"").body(Vec::new())?;
/// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(held)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!((response.status().as_u16(), response.body().len()), (304, 0));
/// assert_eq!(response.headers()["etag"], "\"v7\"");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct File<B = Vec<u8>> {
    content: B,
    media: String,
    disposition: Option<String>,
    revision: Revision,
    kept: Option<CacheControl>,
    asked: FileAsked,
}

impl File {
    /// The file of `content`, said to be `application/octet-stream`.
    #[must_use]
    pub fn new(content: impl Into<Vec<u8>>) -> Self {
        Self::holding(content.into())
    }
}

impl<B> File<B> {
    /// The file of `content`, of which nothing else is said.
    fn holding(content: B) -> Self {
        Self {
            content,
            media: media::OCTET_STREAM.to_owned(),
            disposition: None,
            revision: Revision::new(),
            kept: None,
            asked: FileAsked::default(),
        }
    }

    /// The same file, said to be `media`, a media type with its
    /// parameters, such as `text/csv; charset=utf-8`.
    ///
    /// # Errors
    ///
    /// [`FileError::Media`] where `media` is no media type as
    /// `lunarlight-http` reads one strictly.
    pub fn media(mut self, media: &str) -> Result<Self, FileError> {
        if MediaType::parse(media).is_none() {
            return Err(FileError::Media);
        }
        media.clone_into(&mut self.media);
        Ok(self)
    }

    /// The same file, which a browser saves under `name`.
    ///
    /// # Errors
    ///
    /// [`FileError::Name`] where `name` is not one segment of a path: it
    /// is empty, holds a `/`, a `\` or a control character, or is made of
    /// dots alone.
    pub fn attachment(self, name: &str) -> Result<Self, FileError> {
        self.disposed("attachment", name)
    }

    /// The same file, which a browser shows, and saves under `name` where
    /// its user asks to.
    ///
    /// # Errors
    ///
    /// As [`File::attachment`].
    pub fn inline(self, name: &str) -> Result<Self, FileError> {
        self.disposed("inline", name)
    }

    /// The same file, whose version is told by `tag`, an entity tag as an
    /// `ETag` writes one: `"v7"`, or `W/"v7"` for a weak one, which says a
    /// version is as good as another and not that it is the same bytes.
    ///
    /// # Errors
    ///
    /// [`FileError::Tag`] where `tag` is not written so, in printable
    /// ASCII.
    pub fn etag(mut self, tag: &str) -> Result<Self, FileError> {
        let tag = EntityTag::read(tag).ok_or(FileError::Tag)?;
        self.revision = self.revision.tagged(tag);
        Ok(self)
    }

    /// The same file, last changed at `at`, to the second.
    ///
    /// # Errors
    ///
    /// [`FileError::Modified`] where `at` is before 1970 or past the end of
    /// the year 9999, which an HTTP date does not write.
    pub fn modified(mut self, at: SystemTime) -> Result<Self, FileError> {
        self.revision = self.revision.modified(at).ok_or(FileError::Modified)?;
        Ok(self)
    }

    /// The same file, kept as `kept` says: how long, and by whom, which a
    /// `304` says again. Without it the application says so, as
    /// [`App::admitting`](crate::App::admitting) has it: a file for someone
    /// who signed in is kept by no cache.
    #[must_use]
    pub fn kept(mut self, kept: CacheControl) -> Self {
        self.kept = Some(kept);
        self
    }

    /// The same file, answering what `asked` holds of its request: one
    /// range of it, and its conditions.
    #[must_use]
    pub fn asked(mut self, asked: FileAsked) -> Self {
        self.asked = asked;
        self
    }

    /// The same file, with a `Content-Disposition` of `kind` and `name`.
    fn disposed(mut self, kind: &str, name: &str) -> Result<Self, FileError> {
        let name = safe_name(name).ok_or(FileError::Name)?;
        // What a quoted text of a header holds as it is, and no reader takes
        // for an escape.
        let plain = |character: char| {
            (character == ' ' || character.is_ascii_graphic())
                && !matches!(character, '"' | '\\' | '%')
        };
        let fallback: String = name
            .chars()
            .map(|character| if plain(character) { character } else { '_' })
            .collect();
        let encoded = encode(name.as_bytes(), Kept::UNRESERVED);
        self.disposition = Some(format!(
            "{kind}; filename=\"{fallback}\"; filename*=UTF-8''{encoded}"
        ));
        Ok(self)
    }
}

/// Its length and what it is said to be: its bytes are the file's, and its
/// name may be a person's.
impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("File")
            .field("bytes", &self.content.len())
            .field("media", &self.media)
            .finish_non_exhaustive()
    }
}

impl Answer for File {
    fn answer(self) -> Answered {
        let length = self.content.len();
        let media = self.media.clone();
        let bytes = counted(&self.content);
        let sent = self.sent(bytes, |content, part| {
            Ok::<_, FileError>(Response::new(match part {
                Some(part) => cut(&content, part),
                None => content,
            }))
        });
        match sent {
            // The pipeline may have packed what the client holds.
            Ok(unchanged) if unchanged.status() == StatusCode::NOT_MODIFIED => {
                unchanged.answer().standing_for(length, &media)
            }
            sent => sent.answer(),
        }
    }
}

impl<B> File<B> {
    /// The answer of the file, of `length` bytes, to what was asked of it, the
    /// bytes of it that are sent, the whole or a part, `made` into a response.
    fn sent<E>(
        self,
        length: u64,
        made: impl FnOnce(B, Option<range::Part>) -> Result<Response, E>,
    ) -> Result<Response, E> {
        let asked = match self.asked.weigh(&self.revision, length) {
            Verdict::Failed => return Ok(empty(StatusCode::PRECONDITION_FAILED)),
            Verdict::NotModified => {
                // What a `200` would say of the version, which is what a
                // cache updates what it holds by.
                let mut response = empty(StatusCode::NOT_MODIFIED);
                self.version(response.headers_mut(), |name| {
                    not_modified_keeps(name, self.revision.tag().is_some())
                });
                return Ok(response);
            }
            Verdict::Sent(asked) => asked,
        };
        let part = match asked {
            range::Answer::Part(range) => range.part(),
            range::Answer::Whole | range::Answer::Unsatisfiable(_) => None,
        };
        let unsatisfiable = matches!(asked, range::Answer::Unsatisfiable(_));
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        if let Some(range) = asked.content_range() {
            said(&mut headers, CONTENT_RANGE, &range.to_string());
        }
        if !unsatisfiable {
            headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
            said(&mut headers, CONTENT_TYPE, &self.media);
            if let Some(disposition) = &self.disposition {
                said(&mut headers, CONTENT_DISPOSITION, disposition);
            }
            self.version(&mut headers, |_| true);
        }
        let (status, sent) = match part {
            Some(part) => (StatusCode::PARTIAL_CONTENT, part.length()),
            None if unsatisfiable => (StatusCode::RANGE_NOT_SATISFIABLE, 0),
            None => (StatusCode::OK, length),
        };
        headers.insert(CONTENT_LENGTH, HeaderValue::from(sent));
        let mut response = if unsatisfiable {
            Response::new(Vec::new())
        } else {
            made(self.content, part)?
        };
        *response.status_mut() = status;
        *response.headers_mut() = headers;
        Ok(response)
    }

    /// `headers` saying the version the file is, by each of its headers
    /// that `keeps` lets it say, and how long it is kept.
    fn version(&self, headers: &mut HeaderMap, keeps: impl Fn(&str) -> bool) {
        for (name, value) in self.revision.write() {
            if keeps(name) {
                said(headers, HeaderName::from_static(name), &value);
            }
        }
        if let Some(kept) = &self.kept {
            said(headers, CACHE_CONTROL, &kept.to_string());
        }
    }
}

/// `headers` with `name` saying `value`, which is printable ASCII: a media
/// type, a range, a tag, a date, or a name written as one, each of which a
/// header's value holds as it is.
pub(crate) fn said(headers: &mut HeaderMap, name: HeaderName, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        headers.insert(name, value);
    }
}

/// The bytes of `content` that are `part` of it.
fn cut(content: &[u8], part: range::Part) -> Vec<u8> {
    let whole = |position: u64| usize::try_from(position).unwrap_or(usize::MAX);
    let bytes = content.iter().skip(whole(part.first()));
    bytes.take(whole(part.length())).copied().collect()
}

/// Why a file is not made as it was asked for.
///
/// A handler answers with it as a [`Refusal::Feature`] of the kind `file`,
/// a `500`: what a file is said to be, what it is named and what version it
/// is are the application's to get right before it answers, a name a
/// stranger gave among them, and so is how long an answer may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileError {
    /// What the file is said to be is no media type.
    Media,
    /// The file's name is not one segment of a path.
    Name,
    /// The file's entity tag is not written as one.
    Tag,
    /// The time the file was last changed at is one no HTTP date writes.
    Modified,
    /// What was asked of the file is more bytes than the application's
    /// [`Limits::writing`](crate::Limits::writing) lets an answer have.
    TooLarge,
}

impl FileError {
    /// Its kind, in `snake_case`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::Name => "name",
            Self::Tag => "tag",
            Self::Modified => "modified",
            Self::TooLarge => "too_large",
        }
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Media => "what a file is said to be is no media type",
            Self::Name => "a file's name is not one segment of a path",
            Self::Tag => "a file's entity tag is not written as one",
            Self::Modified => "a file was last changed at a time no HTTP date writes",
            Self::TooLarge => "a file is longer than the application lets an answer be",
        })
    }
}

impl std::error::Error for FileError {}

impl From<FileError> for Refusal {
    fn from(refused: FileError) -> Self {
        FeatureRefusal::new(refused, "file", StatusCode::INTERNAL_SERVER_ERROR)
            .because(Some(refused.kind()))
            .explained(
                "The application could not answer with a file.",
                "The request was not acted on: the fault is the application's.",
                "Report it to whoever runs the application: a file is answered with a type, a name, a tag or a time that is none, or is longer than its answers may be.",
            )
            .into()
    }
}

/// Answered as the refusal it is.
impl Answer for FileError {
    fn answer(self) -> Answered {
        Refusal::from(self).answer()
    }
}

#[cfg(test)]
mod tests;
