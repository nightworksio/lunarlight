//! A form posted as `multipart/form-data` (RFC 7578): its parts, each a
//! field's value or a file, read whole from a body within bounds, with the
//! boundary rules of RFC 2046 §5.1.
//!
//! A browser posts a form that holds a file this way, and every reader of
//! one has to decide what a line that almost is a boundary means, what a
//! part without a name is, and how much it reads. Two readers that decide
//! differently read two forms from one body, and what the one checked is
//! not what the other acts on. So a body is read one way here, and what is
//! not written as the two RFCs write it is refused by its kind and its
//! place, never repaired:
//!
//! - A line ends in CR LF and nothing else. The boundary is found at the
//!   start of a line alone, as `--` and the boundary.
//! - What follows the boundary is the line's end, which starts a part, or
//!   `--`, which ends the body. Anything else, padding among it, is
//!   refused: a reader that takes the line as content and one that takes
//!   it as a boundary would part ways there.
//! - What comes before the first boundary and after the last is passed
//!   over, and a boundary after the last is refused.
//! - A part has headers, an empty line and its content. Its one
//!   `Content-Disposition` is `form-data` with a `name`, and may have a
//!   `filename`.
//!
//! # Names
//!
//! A field's name and a file's name are text a stranger wrote. Each is
//! held as it was sent, with nothing taken out, and means no path: a file
//! is stored under a name the application makes. [`Part::safe_name`]
//! answers the file's name only where it can be one segment of a path, and
//! [`safe_name`] holds any text to the same rule.
//!
//! A quoted name is read as a browser writes one, which is how the HTML
//! standard encodes a form as `multipart/form-data`: `%22` is a `"`, `%0D`
//! a carriage return and `%0A` a line feed, and every other character is
//! itself, a `\` and any other `%` among them.
//!
//! The `filename*` of RFC 8187 is not read: RFC 7578 §4.2 says it must not
//! be sent in a form. A part that has it, or any other parameter with a
//! `*` in its name, is refused, since a reader that takes it would name the
//! file otherwise than this one.
//!
//! ```
//! use lunarlight_http::multipart::{Boundary, Limits, Multipart};
//!
//! let said = "multipart/form-data; boundary=x1";
//! let boundary = Boundary::of(said).ok_or("the type names no boundary")?;
//! let body = b"--x1\r\n\
//!     Content-Disposition: form-data; name=\"title\"\r\n\r\n\
//!     Minutes\r\n\
//!     --x1\r\n\
//!     Content-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\n\
//!     Content-Type: text/plain\r\n\r\n\
//!     hello\r\n\
//!     --x1--\r\n";
//! let form = Multipart::read(body, &boundary, Limits::new())?;
//! let title = form.get("title")?.ok_or("no title")?;
//! assert_eq!(title.text(), Some("Minutes"));
//! let file = form.get("file")?.ok_or("no file")?;
//! assert_eq!(file.safe_name(), Some("a.txt"));
//! assert_eq!(file.content_type(), Some("text/plain"));
//! assert_eq!(file.content(), b"hello");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::fmt;

use lunarlight_said::Sentence;

use crate::messages;

use crate::capped::Capped;
use crate::field::{self, Reading};
use crate::media::MediaType;

/// The media type of a form posted in parts, without its boundary.
pub const MEDIA: &str = "multipart/form-data";

/// The most bytes of a body that are read unless a caller says otherwise:
/// 32 mebibytes, the most a request sends.
pub const MOST_BYTES: usize = 32 << 20;

/// The most parts that are read unless a caller says otherwise: a
/// thousand, as a form's fields are bounded.
pub const MOST_PARTS: usize = 1000;

/// The most bytes of one part's headers that are read unless a caller says
/// otherwise: eight kibibytes, which holds any name a browser sends.
pub const MOST_HEADER_BYTES: usize = 8 * 1024;

/// The most bytes of one part's content that are read unless a caller says
/// otherwise: as many as of the whole body.
pub const MOST_PART_BYTES: usize = MOST_BYTES;

/// The most bytes of a part's name that are read unless a caller says
/// otherwise.
pub const MOST_NAME_BYTES: usize = 256;

/// The most characters of a boundary (RFC 2046 §5.1.1).
pub const MOST_BOUNDARY_BYTES: usize = 70;

/// The characters a boundary is made of besides letters and digits
/// (RFC 2046 §5.1.1).
const BOUNDARY_MARKS: &str = "'()+_,-./:=? ";

/// What a line's end is.
const LINE_END: &[u8] = b"\r\n";

/// What ends a part's headers: the end of the last of them, and an empty
/// line.
const HEADERS_END: &[u8] = b"\r\n\r\n";

/// What stands before a boundary, and after the last.
const DASHES: &[u8] = b"--";

/// How much of a body is read: its bytes, its parts, and of each part its
/// headers, its content and its name.
///
/// Each is checked before the work it bounds, so a body made to cost its
/// reader much is refused at the bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    parts: usize,
    header_bytes: usize,
    part_bytes: usize,
    name_bytes: usize,
}

impl Limits {
    /// The reader's own limits: [`MOST_BYTES`], [`MOST_PARTS`],
    /// [`MOST_HEADER_BYTES`], [`MOST_PART_BYTES`] and [`MOST_NAME_BYTES`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: MOST_BYTES,
            parts: MOST_PARTS,
            header_bytes: MOST_HEADER_BYTES,
            part_bytes: MOST_PART_BYTES,
            name_bytes: MOST_NAME_BYTES,
        }
    }

    /// The same limits, reading at most `bytes` bytes of a body.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `parts` parts.
    #[must_use]
    pub const fn parts(mut self, parts: usize) -> Self {
        self.parts = parts;
        self
    }

    /// The same limits, reading at most `bytes` bytes of one part's
    /// headers: its header lines and the line ends between them.
    #[must_use]
    pub const fn header_bytes(mut self, bytes: usize) -> Self {
        self.header_bytes = bytes;
        self
    }

    /// The same limits, reading at most `bytes` bytes of one part's
    /// content.
    #[must_use]
    pub const fn part_bytes(mut self, bytes: usize) -> Self {
        self.part_bytes = bytes;
        self
    }

    /// The same limits, reading at most `bytes` bytes of a part's name, in
    /// UTF-8.
    #[must_use]
    pub const fn name_bytes(mut self, bytes: usize) -> Self {
        self.name_bytes = bytes;
        self
    }

    /// The most bytes of a body that are read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most parts that are read.
    #[must_use]
    pub const fn most_parts(self) -> usize {
        self.parts
    }

    /// The most bytes of one part's headers that are read.
    #[must_use]
    pub const fn most_header_bytes(self) -> usize {
        self.header_bytes
    }

    /// The most bytes of one part's content that are read.
    #[must_use]
    pub const fn most_part_bytes(self) -> usize {
        self.part_bytes
    }

    /// The most bytes of a part's name that are read.
    #[must_use]
    pub const fn most_name_bytes(self) -> usize {
        self.name_bytes
    }
}

/// The reader's own limits, as [`Limits::new`] gives them.
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// The boundary a body's parts are told apart by, checked as RFC 2046
/// §5.1.1 writes one: from one to seventy letters, digits, spaces and
/// `'()+_,-./:=?`, with no space at its end.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Boundary(String);

impl Boundary {
    /// `text` as a boundary; nothing where it is none.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let mark = |c: char| c.is_ascii_alphanumeric() || BOUNDARY_MARKS.contains(c);
        let fits = !text.is_empty() && text.len() <= MOST_BOUNDARY_BYTES;
        (fits && text.chars().all(mark) && !text.ends_with(' ')).then(|| Self(text.to_owned()))
    }

    /// The boundary a `Content-Type` names: `content_type` read as a media
    /// type, which is [`MEDIA`] and has one `boundary` parameter that is a
    /// boundary. Nothing where it is another type, cannot be read, or
    /// names no boundary or more than one: of two, which parts the body
    /// cannot be told.
    #[must_use]
    pub fn of(content_type: &str) -> Option<Self> {
        let media = MediaType::parse(content_type)?;
        let mut named = media
            .parameters()
            .filter(|(name, _)| name == "boundary")
            .map(|(_, value)| value);
        let (Some(boundary), None) = (named.next(), named.next()) else {
            return None;
        };
        (media.essence() == MEDIA)
            .then(|| Self::new(boundary))
            .flatten()
    }

    /// The boundary, as it was given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What parts two parts of a body: a line's end, `--` and the
    /// boundary.
    fn delimiter(&self) -> Vec<u8> {
        [LINE_END, DASHES, self.0.as_bytes()].concat()
    }
}

/// The parts of a form posted as `multipart/form-data`, in the order they
/// were written.
///
/// A name given to more than one part is kept as often as it is given, as
/// a field named twice in a form is: [`Multipart::all`] reads each, and
/// [`Multipart::get`] refuses the name where one part is asked for.
///
/// Its `Debug` shows each part's name and length, and no content.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Multipart {
    parts: Vec<Part>,
}

impl Multipart {
    /// The parts `body` holds between the lines of `boundary`, read within
    /// `limits`.
    ///
    /// # Errors
    ///
    /// A [`MultipartError`] of the first fault from the start of the body,
    /// by its kind, the byte of the body it is at and the part it is in, as
    /// [`MultipartKind`] says of each.
    pub fn read(body: &[u8], boundary: &Boundary, limits: Limits) -> Result<Self, MultipartError> {
        if body.len() > limits.bytes {
            return Err(MultipartError::whole(MultipartKind::TooLong, limits.bytes));
        }
        let reading = Body {
            sent: body,
            delimiter: boundary.delimiter(),
            limits,
        };
        let mut parts = Vec::new();
        let mut next = reading.opened()?;
        while let Some(start) = next {
            let (part, after) = reading.part(start, parts.len())?;
            parts.push(part);
            next = after;
        }
        Ok(Self { parts })
    }

    /// The parts of a body read a piece at a time into `body`, as
    /// [`Multipart::read`] reads them.
    ///
    /// # Errors
    ///
    /// As [`Multipart::read`], and [`MultipartKind::TooLong`] at the most
    /// bytes `body` takes where it was refused for being longer.
    pub fn read_capped(
        body: Capped,
        boundary: &Boundary,
        limits: Limits,
    ) -> Result<Self, MultipartError> {
        let most = body.most();
        match body.finish() {
            Some(read) => Self::read(&read, boundary, limits),
            None => Err(MultipartError::whole(MultipartKind::TooLong, most)),
        }
    }

    /// Each part, in the order it was written.
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// The parts, taken out of the form, in the order they were written.
    #[must_use]
    pub fn into_parts(self) -> Vec<Part> {
        self.parts
    }

    /// Each part named `name`, as it is written, in the order they were
    /// written.
    pub fn all<'m>(&'m self, name: &str) -> impl Iterator<Item = &'m Part> {
        self.parts.iter().filter(move |part| part.name == name)
    }

    /// The part named `name`, or nothing where no part is.
    ///
    /// # Errors
    ///
    /// [`MultipartKind::Repeated`] where more than one part is named
    /// `name`, at the second of them: which is meant cannot be told.
    pub fn get(&self, name: &str) -> Result<Option<&Part>, MultipartError> {
        let mut named = self
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| part.name == name);
        let first = named.next();
        match named.next() {
            Some((index, again)) => Err(MultipartError {
                kind: MultipartKind::Repeated,
                at: again.at,
                part: Some(index),
            }),
            None => Ok(first.map(|(_, part)| part)),
        }
    }

    /// The first name, in the order written, that more than one part is
    /// named, or nothing where each is named once.
    #[must_use]
    pub fn repeated(&self) -> Option<&str> {
        self.parts.iter().enumerate().find_map(|(at, part)| {
            let later = self.parts.get(at.saturating_add(1)..).unwrap_or_default();
            later
                .iter()
                .any(|other| other.name == part.name)
                .then_some(part.name.as_str())
        })
    }
}

/// One part of a form: a field's value, or a file.
///
/// Its `Debug` shows its name, whether it is a file and how long its
/// content is, and never the content: a field may be a password.
#[derive(Clone, PartialEq, Eq)]
pub struct Part {
    name: String,
    file_name: Option<String>,
    headers: Vec<(String, String)>,
    content: Vec<u8>,
    at: usize,
}

impl Part {
    /// The field's name, as it was sent: text a stranger wrote.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The file's name, as it was sent, where the part is a file: text a
    /// stranger wrote, which may hold a path's separators, `..` or a
    /// control character, and names no place to store it.
    #[must_use]
    pub fn file_name(&self) -> Option<&str> {
        self.file_name.as_deref()
    }

    /// The file's name where the part is a file and its name can be one
    /// segment of a path, as [`safe_name`] says; nothing otherwise.
    #[must_use]
    pub fn safe_name(&self) -> Option<&str> {
        self.file_name().and_then(safe_name)
    }

    /// What the part's one `Content-Type` says, as it is written; nothing
    /// where it has none, or more than one: of two, which is meant cannot
    /// be told. It is the sender's word alone for what the content is.
    #[must_use]
    pub fn content_type(&self) -> Option<&str> {
        let mut said = self
            .headers
            .iter()
            .filter(|(name, _)| name == "content-type");
        match (said.next(), said.next()) {
            (Some((_, value)), None) => Some(value.as_str()),
            _ => None,
        }
    }

    /// Each header of the part, its name in lower case and its value
    /// without the space around it, in the order written.
    pub fn headers(&self) -> impl Iterator<Item = (&str, &str)> {
        self.headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    /// The part's content: every byte between its headers and the line of
    /// the boundary after it.
    #[must_use]
    pub fn content(&self) -> &[u8] {
        &self.content
    }

    /// The part's content, taken out of it.
    #[must_use]
    pub fn into_content(self) -> Vec<u8> {
        self.content
    }

    /// The part's content as text, where it is UTF-8.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        std::str::from_utf8(&self.content).ok()
    }

    /// The byte of the body the part starts at, after the line of its
    /// boundary.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

/// Its name, whether it is a file and its length, and no content. Its
/// headers are left out with it: they are a stranger's text as well, of
/// any length.
impl fmt::Debug for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Part")
            .field("name", &self.name)
            .field("file", &self.file_name.is_some())
            .field("bytes", &self.content.len())
            .finish_non_exhaustive()
    }
}

/// `name` where it can be one segment of a path, whole and as it is;
/// nothing where it is empty, holds a `/`, a `\` or a control character,
/// NUL among them, or is made of dots alone, as `.` and `..` are.
///
/// Nothing is taken out of a name to make it safe: a name that is not is
/// refused, and the application stores the file under a name of its own.
/// A name it answers is still a stranger's text, and says nothing of what
/// the file holds.
#[must_use]
pub fn safe_name(name: &str) -> Option<&str> {
    let unsafe_character = |c: char| c == '/' || c == '\\' || c.is_control();
    let dots = name.chars().all(|c| c == '.');
    (!dots && !name.contains(unsafe_character)).then_some(name)
}

/// A body being read, the line that parts its parts and the limits it is
/// read within.
struct Body<'b> {
    sent: &'b [u8],
    delimiter: Vec<u8>,
    limits: Limits,
}

impl Body<'_> {
    /// Where the first part starts, or nothing where the body ends at its
    /// first boundary: past whatever comes before the first line of the
    /// boundary, which is the body's first line or one after it.
    fn opened(&self) -> Result<Option<usize>, MultipartError> {
        let line = self.delimiter.get(LINE_END.len()..).unwrap_or_default();
        let dashes = if self.sent.starts_with(line) {
            0
        } else {
            let found = find(self.sent, &self.delimiter, 0);
            let Some(at) = found else {
                return Err(MultipartError::whole(
                    MultipartKind::Unopened,
                    self.sent.len(),
                ));
            };
            at.saturating_add(LINE_END.len())
        };
        self.after(dashes)
    }

    /// What follows the line of the boundary whose `--` is at `dashes`:
    /// where the next part starts, or nothing where the line ends the
    /// body and no line of the boundary follows it.
    fn after(&self, dashes: usize) -> Result<Option<usize>, MultipartError> {
        let line = self.delimiter.len().saturating_sub(LINE_END.len());
        let end = dashes.saturating_add(line);
        let rest = self.sent.get(end..).unwrap_or_default();
        if rest.starts_with(LINE_END) {
            return Ok(Some(end.saturating_add(LINE_END.len())));
        }
        let closed = rest
            .strip_prefix(DASHES)
            .is_some_and(|after| after.is_empty() || after.starts_with(LINE_END));
        if !closed {
            return Err(MultipartError::whole(MultipartKind::Delimiter, dashes));
        }
        match find(self.sent, &self.delimiter, end.saturating_add(DASHES.len())) {
            Some(again) => Err(MultipartError::whole(
                MultipartKind::AfterClose,
                again.saturating_add(LINE_END.len()),
            )),
            None => Ok(None),
        }
    }

    /// The part that starts at `start`, the `index`th from 0, and what
    /// follows the line of the boundary that ends it.
    fn part(&self, start: usize, index: usize) -> Result<(Part, Option<usize>), MultipartError> {
        let fault = |kind, at| MultipartError {
            kind,
            at,
            part: Some(index),
        };
        if index >= self.limits.parts {
            return Err(fault(MultipartKind::TooMany, start));
        }
        let end = self
            .headers_end(start)
            .map_err(|(kind, at)| fault(kind, at))?;
        let block = self.sent.get(start..end).unwrap_or_default();
        let headers = headers(block, start).map_err(|at| fault(MultipartKind::Header, at))?;
        let (name, file_name) =
            disposition(&headers).ok_or_else(|| fault(MultipartKind::Disposition, start))?;
        if name.len() > self.limits.name_bytes {
            return Err(fault(MultipartKind::NameTooLong, start));
        }
        // The line of the boundary may follow the headers at once, where
        // the part has no content: its line end is then the empty line's.
        let from = end.saturating_add(LINE_END.len());
        let close = find(self.sent, &self.delimiter, from)
            .ok_or_else(|| fault(MultipartKind::Unclosed, self.sent.len()))?;
        let content_start = end.saturating_add(HEADERS_END.len());
        let content = self.sent.get(content_start..close).unwrap_or_default();
        if content.len() > self.limits.part_bytes {
            return Err(fault(MultipartKind::PartTooLong, content_start));
        }
        let part = Part {
            name,
            file_name,
            headers,
            content: content.to_vec(),
            at: start,
        };
        Ok((part, self.after(close.saturating_add(LINE_END.len()))?))
    }

    /// Where the headers of the part that starts at `start` end: the byte
    /// their last line's end is at, which the empty line follows. A part
    /// with no headers starts with the empty line, whose first line end is
    /// then the one before `start`.
    fn headers_end(&self, start: usize) -> Result<usize, (MultipartKind, usize)> {
        let most = start.saturating_add(self.limits.header_bytes);
        let left = self.sent.len().saturating_sub(start);
        match find(self.sent, HEADERS_END, start.saturating_sub(LINE_END.len())) {
            Some(end) if end <= most => Ok(end),
            None if left <= self.limits.header_bytes => {
                Err((MultipartKind::Unclosed, self.sent.len()))
            }
            _ => Err((MultipartKind::HeaderTooLong, start)),
        }
    }
}

/// Where `needle` first is in `body` at or after the byte `from`.
fn find(body: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    body.get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at.saturating_add(from))
}

/// The headers `block` holds, a part's header lines from the byte `start`
/// of its body, each its name in lower case and its value; or the byte of
/// the first line that is no header.
///
/// A header is a name that is a token, a `:` and a value in UTF-8, with no
/// control character but a tab: a line end that is not CR LF is one, so a
/// header written with a bare line feed is refused, and so is a line that
/// carries another on.
fn headers(block: &[u8], start: usize) -> Result<Vec<(String, String)>, usize> {
    let mut held = Vec::new();
    let mut rest = block;
    let mut at = start;
    while !rest.is_empty() {
        let cut = find(rest, LINE_END, 0).unwrap_or(rest.len());
        let line = rest.get(..cut).unwrap_or_default();
        held.push(header(line).ok_or(at)?);
        let past = cut.saturating_add(LINE_END.len());
        rest = rest.get(past..).unwrap_or_default();
        at = at.saturating_add(past);
    }
    Ok(held)
}

/// The header `line` is, its name in lower case and its value without the
/// space around it.
fn header(line: &[u8]) -> Option<(String, String)> {
    if line
        .iter()
        .any(|byte| byte.is_ascii_control() && *byte != b'\t')
    {
        return None;
    }
    let (name, value) = std::str::from_utf8(line).ok()?.split_once(':')?;
    field::is_token(name).then(|| {
        let value = value.trim_matches([' ', '\t']);
        (name.to_ascii_lowercase(), value.to_owned())
    })
}

/// The name and the file name the one `Content-Disposition` among
/// `headers` gives its part, where it is `form-data` with a `name`.
///
/// Each parameter is a name, `=` and a token or a quoted text, after a
/// `;`. One named twice, and one with a `*` in its name, as RFC 8187
/// writes `filename*`, is no disposition this reads.
fn disposition(headers: &[(String, String)]) -> Option<(String, Option<String>)> {
    let mut given = headers
        .iter()
        .filter(|(name, _)| name == "content-disposition");
    let (Some((_, value)), None) = (given.next(), given.next()) else {
        return None;
    };
    let mut reading = Reading(value.as_str());
    if !reading.token()?.eq_ignore_ascii_case("form-data") {
        return None;
    }
    let mut parameters: Vec<(String, String)> = Vec::new();
    loop {
        reading.space();
        if reading.done() {
            break;
        }
        if !reading.eat(';') {
            return None;
        }
        reading.space();
        let name = reading.token()?.to_ascii_lowercase();
        let known = parameters.iter().any(|(held, _)| *held == name);
        if known || name.contains('*') || !reading.eat('=') {
            return None;
        }
        let value = if reading.eat('"') {
            quoted(&mut reading)?
        } else {
            reading.token()?.to_owned()
        };
        parameters.push((name, value));
    }
    let name = field::parameter(&parameters, "name")?.clone();
    Some((name, field::parameter(&parameters, "filename").cloned()))
}

/// The rest of a quoted text, after its opening quote, as a browser
/// writes one in a form: up to the next `"`, with `%22` a `"`, `%0D` a
/// carriage return and `%0A` a line feed, and every other character
/// itself. Nothing where it is not closed.
fn quoted(reading: &mut Reading<'_>) -> Option<String> {
    let (written, rest) = reading.0.split_once('"')?;
    reading.0 = rest;
    Some(
        written
            .replace("%22", "\"")
            .replace("%0D", "\r")
            .replace("%0A", "\n"),
    )
}

/// Why a body is not read as a form's parts, or one part of a name is not
/// answered, and where: the byte of the body the fault is at, and the part
/// it is in. It holds nothing of the body, which may carry a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MultipartError {
    kind: MultipartKind,
    at: usize,
    part: Option<usize>,
}

impl MultipartError {
    /// A fault of `kind` at the byte `at`, in no one part.
    const fn whole(kind: MultipartKind, at: usize) -> Self {
        Self {
            kind,
            at,
            part: None,
        }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> MultipartKind {
        self.kind
    }

    /// The kind's name, as [`MultipartKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The byte of the body the fault is at, the first being 0, as
    /// [`MultipartKind`] says of each kind.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// The part the fault is in, the first being 0, where it is in one.
    #[must_use]
    pub const fn part(&self) -> Option<usize> {
        self.part
    }
}

impl MultipartError {
    /// What it says, with its id, for whoever puts it into another language.
    #[must_use]
    pub fn message(&self) -> Sentence<'static> {
        let fault = self.kind.message();
        match self.part {
            Some(part) => messages::multipart_in_part(&fault, self.at, part).into_owned(),
            None => messages::multipart_at(&fault, self.at).into_owned(),
        }
    }
}

lunarlight_said::says!(MultipartError);

impl std::error::Error for MultipartError {}

/// What makes a body one that is not read, or a part one that is not
/// answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MultipartKind {
    /// The body is longer than the limits read: at the first byte past
    /// them, in no part.
    TooLong,
    /// No line of the body starts with `--` and the boundary: at the
    /// body's end, in no part.
    Unopened,
    /// What follows the boundary on its line is neither the line's end
    /// nor `--` and the body's end or a line's: at the line's `--`, in no
    /// part.
    Delimiter,
    /// A line of the boundary follows the one that ends the body: at that
    /// line's `--`, in no part.
    AfterClose,
    /// The body holds more parts than the limits read: at the start of
    /// the first part past them.
    TooMany,
    /// A part's headers are longer than the limits read: at the part's
    /// start.
    HeaderTooLong,
    /// A line of a part's headers is no header: at the line's start.
    Header,
    /// A part has no `Content-Disposition`, more than one, or one that is
    /// not `form-data` with one `name` and parameters this reads: at the
    /// part's start.
    Disposition,
    /// A part's name is longer than the limits read: at the part's start.
    NameTooLong,
    /// A part's content is longer than the limits read: at the content's
    /// start.
    PartTooLong,
    /// The body ends within a part, before the line of the boundary that
    /// ends it: at the body's end.
    Unclosed,
    /// One part was asked for, and more than one has the name: at the
    /// start of the second.
    Repeated,
}

impl MultipartKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::Unopened => "unopened",
            Self::Delimiter => "delimiter",
            Self::AfterClose => "after_close",
            Self::TooMany => "too_many",
            Self::HeaderTooLong => "header_too_long",
            Self::Header => "header",
            Self::Disposition => "disposition",
            Self::NameTooLong => "name_too_long",
            Self::PartTooLong => "part_too_long",
            Self::Unclosed => "unclosed",
            Self::Repeated => "repeated",
        }
    }

    /// Whether the fault is that something is longer than is read, which
    /// a server answers `413`: the body, or one part's content.
    #[must_use]
    pub const fn is_too_long(self) -> bool {
        matches!(self, Self::TooLong | Self::PartTooLong)
    }
}

impl MultipartKind {
    /// What it says, with its id, for whoever puts it into another language.
    #[must_use]
    pub const fn message(self) -> Sentence<'static> {
        match self {
            Self::TooLong => messages::multipart_fault_too_long(),
            Self::Unopened => messages::multipart_fault_unopened(),
            Self::Delimiter => messages::multipart_fault_delimiter(),
            Self::AfterClose => messages::multipart_fault_after_close(),
            Self::TooMany => messages::multipart_fault_too_many(),
            Self::HeaderTooLong => messages::multipart_fault_header_too_long(),
            Self::Header => messages::multipart_fault_header(),
            Self::Disposition => messages::multipart_fault_disposition(),
            Self::NameTooLong => messages::multipart_fault_name_too_long(),
            Self::PartTooLong => messages::multipart_fault_part_too_long(),
            Self::Unclosed => messages::multipart_fault_unclosed(),
            Self::Repeated => messages::multipart_fault_repeated(),
        }
    }
}

lunarlight_said::says!(MultipartKind);

#[cfg(test)]
mod tests;
