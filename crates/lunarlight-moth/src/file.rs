//! A file: bytes answered with what they are, the name a browser saves
//! them under, and the part of them a request asked for.

use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;

use http::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, IF_RANGE,
    RANGE, X_CONTENT_TYPE_OPTIONS,
};
use http::{HeaderName, HeaderValue, Method, StatusCode};
use lunarlight_http::multipart::safe_name;
use lunarlight_http::percent::encode;
use lunarlight_http::range::{self, ContentRange};
use lunarlight_http::{Headers, Kept, MediaType, media};

use crate::answer::{Answer, Answered, Response};
use crate::extract::Extract;
use crate::feature::FeatureRefusal;
use crate::incoming::Incoming;
use crate::refusal::Refusal;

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
/// # A part of it
///
/// A handler that takes [`Ranged`] and hands it to [`File::ranged`] answers
/// a request for one range of the bytes, as `lunarlight-http` answers a
/// `Range`: a `206` of the part with its `Content-Range`, or a `416` where
/// the range is past the end. The whole is answered to a request that
/// asks for no range, for several, or for one that cannot be read, and to
/// one with an `If-Range`: a file here carries no validator one could be
/// compared with, so the range is passed over, as RFC 9110 has it.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, File, FileError, Ranged};
///
/// async fn report(ranged: Ranged) -> Result<File, FileError> {
///     let file = File::new(b"0123456789".to_vec()).media("text/plain")?;
///     Ok(file.attachment("r\u{e9}sum\u{e9}.txt")?.ranged(ranged))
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
/// assert_eq!(
///     response.headers()["content-disposition"],
///     "attachment; filename=\"r_sum_.txt\"; filename*=UTF-8''r%C3%A9sum%C3%A9.txt"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct File {
    content: Vec<u8>,
    media: String,
    disposition: Option<String>,
    ranged: Ranged,
}

impl File {
    /// The file of `content`, said to be `application/octet-stream`.
    #[must_use]
    pub fn new(content: impl Into<Vec<u8>>) -> Self {
        Self {
            content: content.into(),
            media: media::OCTET_STREAM.to_owned(),
            disposition: None,
            ranged: Ranged::default(),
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

    /// The same file, answering the range `ranged` holds of its request.
    #[must_use]
    pub fn ranged(mut self, ranged: Ranged) -> Self {
        self.ranged = ranged;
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
        let length = u64::try_from(self.content.len()).unwrap_or(u64::MAX);
        let asked = self
            .ranged
            .0
            .as_ref()
            .map_or(range::Answer::Whole, |headers| {
                range::answer(lunarlight_http::Method::Get, headers, length)
            });
        let mut response = match asked {
            range::Answer::Whole => Response::new(self.content),
            range::Answer::Part(range) => {
                let mut response = Response::new(cut(&self.content, range));
                *response.status_mut() = StatusCode::PARTIAL_CONTENT;
                response
            }
            range::Answer::Unsatisfiable(_) => {
                let mut response = Response::new(Vec::new());
                *response.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
                response
            }
        };
        let sent = u64::try_from(response.body().len()).unwrap_or(u64::MAX);
        let headers = response.headers_mut();
        headers.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        headers.insert(CONTENT_LENGTH, HeaderValue::from(sent));
        if let Some(range) = asked.content_range() {
            said(headers, CONTENT_RANGE, &range.to_string());
        }
        if !matches!(asked, range::Answer::Unsatisfiable(_)) {
            headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
            said(headers, CONTENT_TYPE, &self.media);
            if let Some(disposition) = &self.disposition {
                said(headers, CONTENT_DISPOSITION, disposition);
            }
        }
        response.answer()
    }
}

/// `headers` with `name` saying `value`, which is printable ASCII: a media
/// type, a range, or a name written as one, each of which a header's value
/// holds as it is.
fn said(headers: &mut http::HeaderMap, name: HeaderName, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        headers.insert(name, value);
    }
}

/// The bytes of `content` that `range` names, which is a part of it.
fn cut(content: &[u8], range: ContentRange) -> Vec<u8> {
    let whole = |position: u64| usize::try_from(position).unwrap_or(usize::MAX);
    let (first, length) = range
        .part()
        .map_or((0, 0), |part| (whole(part.first()), whole(part.length())));
    content.iter().skip(first).take(length).copied().collect()
}

/// The range a request asks for, for a handler to hand to
/// [`File::ranged`]: its `Range`, where it is a `GET`, the one method a
/// range is defined for, and carries no `If-Range`.
///
/// It holds the header alone, and is read against the file's length when
/// the file answers.
#[derive(Debug, Clone, Default)]
pub struct Ranged(Option<Headers>);

impl<C> Extract<C> for Ranged {
    type Refused = Infallible;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        let headers = incoming.headers();
        let asks = incoming.method() == Method::GET && !headers.contains_key(IF_RANGE);
        Ok(Self(asks.then(|| {
            let ranges = headers.get_all(RANGE).iter();
            Headers::received_bytes(ranges.map(|range| ("range", range.as_bytes())))
        })))
    }
}

/// Why a file is not made as it was asked for.
///
/// A handler answers with it as a [`Refusal::Feature`] of the kind `file`,
/// a `500`: what a file is said to be and what it is named are the
/// application's to get right before it answers, a name a stranger gave
/// among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileError {
    /// What the file is said to be is no media type.
    Media,
    /// The file's name is not one segment of a path.
    Name,
}

impl FileError {
    /// Its kind, in `snake_case`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::Name => "name",
        }
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Media => "what a file is said to be is no media type",
            Self::Name => "a file's name is not one segment of a path",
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
                "Report it to whoever runs the application: a file is answered with a type or a name that is none.",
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
