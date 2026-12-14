//! Byte ranges (RFC 9110 §14): the part of a representation a request asks
//! for in its `Range`, the part a `206` answers with in its
//! `Content-Range`, and whether an answer is the part that was asked for.
//!
//! A reader that seeks, a player or a resumed download, asks for the bytes
//! from where it stands, and must be handed exactly those: a server that
//! answers a range with the whole would hand it the wrong bytes at the
//! right place, and a picture that plays the wrong second is worse than
//! one that stops. So what comes back is held to what was asked, by
//! [`received`]. A server answers a range of a whole of known length by
//! [`answer`]: one part, the whole where it is asked for several or reads
//! none of what was asked, or `416` where nothing asked is there.
//!
//! Only `bytes` are read, the one unit RFC 9110 defines. Every position is
//! a byte counted from 0, held in 64 bits, and a part's last byte is in
//! it, as HTTP writes one.
//!
//! ```
//! use lunarlight_http::range::{self, ByteRange, Received};
//! use lunarlight_http::{ByteRanges, Headers, Method, Response};
//!
//! let asked = ByteRange::reading(100, 50).unwrap();
//! let field = ByteRanges::one(asked).to_string();
//! assert_eq!(field, "bytes=100-149");
//!
//! // A server whose whole is 120 bytes long answers what is there of it.
//! let answer = range::answer(Method::Get, &Headers::received([("Range", field)]), 120);
//! assert_eq!(answer.status(), 206);
//! let named = answer.content_range().unwrap().to_string();
//! assert_eq!(named, "bytes 100-119/120");
//!
//! // The reader holds what came back to what it asked for.
//! let headers = Headers::received([("Content-Range", named)]);
//! let response = Response::new(206, headers, vec![0; 20]);
//! let Ok(Received::Part(part)) = range::received(Some(asked), &response) else {
//!     panic!("the part asked for came back");
//! };
//! assert_eq!(part.complete(), Some(120));
//! ```

use std::fmt;

use crate::headers::Headers;
use crate::method::Method;
use crate::response::Response;
use crate::status;

/// The most ranges one `Range` is read with. A list longer than any reader
/// asks for is a client probing a server's work, which RFC 9110 §14.2 lets
/// a server refuse; this one is answered whole.
pub const MOST_RANGES: usize = 100;

/// The one unit of a range RFC 9110 defines (section 14.1.2).
const BYTES: &str = "bytes";

/// One range of bytes a request asks for (RFC 9110 §14.1.1): from a byte
/// to the end, from a byte to a byte, or the last bytes of the whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ByteRange(Spec);

/// What a range asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Spec {
    /// From the byte to the end.
    From(u64),
    /// From the first byte to the last, both in it.
    Span(u64, u64),
    /// The last this many bytes.
    Suffix(u64),
}

impl ByteRange {
    /// Every byte from `first` to the end. From byte 0 it asks for the
    /// whole, which a request asks for with no `Range` at all, and is
    /// answered `200`.
    #[must_use]
    pub const fn starting_at(first: u64) -> Self {
        Self(Spec::From(first))
    }

    /// The bytes from `first` to `last`, both in it; nothing where `last`
    /// comes before `first`.
    #[must_use]
    pub const fn span(first: u64, last: u64) -> Option<Self> {
        if last < first {
            return None;
        }
        Some(Self(Spec::Span(first, last)))
    }

    /// `length` bytes from `first`, as a reader that knows how much it
    /// wants asks; nothing where `length` is 0, which asks for no byte, or
    /// the last byte is past what 64 bits count.
    #[must_use]
    pub const fn reading(first: u64, length: u64) -> Option<Self> {
        match length.checked_sub(1) {
            Some(more) => match first.checked_add(more) {
                Some(last) => Some(Self(Spec::Span(first, last))),
                None => None,
            },
            None => None,
        }
    }

    /// The last `length` bytes of the whole; nothing where `length` is 0,
    /// which no whole can answer.
    #[must_use]
    pub const fn suffix(length: u64) -> Option<Self> {
        if length == 0 {
            return None;
        }
        Some(Self(Spec::Suffix(length)))
    }

    /// The first byte it asks for, where it names one: none for a suffix.
    #[must_use]
    pub const fn first(&self) -> Option<u64> {
        match self.0 {
            Spec::From(first) | Spec::Span(first, _) => Some(first),
            Spec::Suffix(_) => None,
        }
    }

    /// The last byte it asks for, where it names one.
    #[must_use]
    pub const fn last(&self) -> Option<u64> {
        match self.0 {
            Spec::Span(_, last) => Some(last),
            Spec::From(_) | Spec::Suffix(_) => None,
        }
    }

    /// How many of the last bytes it asks for, where it is a suffix.
    #[must_use]
    pub const fn suffix_length(&self) -> Option<u64> {
        match self.0 {
            Spec::Suffix(length) => Some(length),
            Spec::From(_) | Spec::Span(..) => None,
        }
    }

    /// The part of a whole of `length` bytes it asks for, where any byte
    /// it asks for is there (RFC 9110 §14.1.2): from its first byte to its
    /// last or the whole's, whichever comes first, or the last bytes of
    /// the whole, as many as there are.
    #[must_use]
    pub fn within(&self, length: u64) -> Option<Part> {
        let end = length.checked_sub(1)?;
        match self.0 {
            Spec::From(first) => Part::new(first, end),
            Spec::Span(first, last) => Part::new(first, last.min(end)),
            Spec::Suffix(suffix) => Part::new(length.saturating_sub(suffix), end),
        }
    }
}

/// The range as a `Range` writes it: `0-99`, `100-` or `-500`.
impl fmt::Display for ByteRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Spec::From(first) => write!(f, "{first}-"),
            Spec::Span(first, last) => write!(f, "{first}-{last}"),
            Spec::Suffix(length) => write!(f, "-{length}"),
        }
    }
}

/// The ranges of a request's `Range` (RFC 9110 §14.2), one at least, in
/// the order they were written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ByteRanges(Vec<ByteRange>);

impl ByteRanges {
    /// The one range `range`.
    #[must_use]
    pub fn one(range: ByteRange) -> Self {
        Self(vec![range])
    }

    /// `ranges`, in order; nothing where there are none, or more than
    /// [`MOST_RANGES`].
    #[must_use]
    pub fn new(ranges: impl IntoIterator<Item = ByteRange>) -> Option<Self> {
        let ranges: Vec<ByteRange> = ranges
            .into_iter()
            .take(MOST_RANGES.saturating_add(1))
            .collect();
        (!ranges.is_empty() && ranges.len() <= MOST_RANGES).then_some(Self(ranges))
    }

    /// `field` read as a `Range`: `bytes=` and a list of ranges, the unit
    /// in any case, each range `first-last`, `first-` or `-length`, the
    /// list's commas between spaces or tabs, and an empty element passed
    /// over, as RFC 9110 §5.6.1 reads a list.
    ///
    /// # Errors
    ///
    /// A [`ByteRangeError`] at the first byte of the fault: `unit` where
    /// the unit is not `bytes`, `malformed` where the text is not in the
    /// grammar, `number` where a number is past what 64 bits count,
    /// `backwards` where a range's last byte comes before its first, and
    /// `too_many` at the range past [`MOST_RANGES`].
    pub fn read(field: &str) -> Result<Self, ByteRangeError> {
        let mut reading = Reader::new(field);
        let unit = reading.at;
        if !reading
            .token()
            .is_some_and(|token| token.eq_ignore_ascii_case(BYTES))
        {
            return Err(reading.unit_or_malformed(unit));
        }
        reading.expect(b'=')?;
        let mut ranges = Vec::new();
        loop {
            reading.space();
            if reading.eat(b',') {
                continue;
            }
            if reading.done() {
                break;
            }
            if ranges.len() == MOST_RANGES {
                return Err(reading.fault(ByteRangeKind::TooMany));
            }
            ranges.push(reading.range()?);
            reading.space();
            if !reading.done() {
                reading.expect(b',')?;
            }
        }
        if ranges.is_empty() {
            return Err(reading.fault(ByteRangeKind::Malformed));
        }
        Ok(Self(ranges))
    }

    /// Each range, in the order it was written.
    #[must_use]
    pub fn ranges(&self) -> &[ByteRange] {
        &self.0
    }

    /// How a whole of `length` bytes answers these ranges.
    ///
    /// One range of them that is there is answered as that part, `206`.
    /// Where several are there, the whole is answered, `200`: RFC 9110
    /// §14.2 lets a server pass over a `Range`, and one that answers the
    /// whole writes no `multipart/byteranges` and does no work a long list
    /// asks for. Where none is there, the answer is `416` with the whole's
    /// length. A whole of no bytes has no part a `Content-Range` can name,
    /// so where a suffix asks for some of it the whole, empty, is answered.
    #[must_use]
    pub fn answer(&self, length: u64) -> Answer {
        let mut parts = self.0.iter().filter_map(|range| range.within(length));
        match (parts.next(), parts.next()) {
            (Some(part), None) => Answer::Part(ContentRange {
                part: Some(part),
                complete: Some(length),
            }),
            (Some(_), Some(_)) => Answer::Whole,
            (None, _)
                if length == 0 && self.0.iter().any(|range| range.suffix_length() > Some(0)) =>
            {
                Answer::Whole
            }
            (None, _) => Answer::Unsatisfiable(ContentRange::unsatisfied(length)),
        }
    }
}

/// The ranges as a `Range` writes them: `bytes=0-99, 200-`.
impl fmt::Display for ByteRanges {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(BYTES)?;
        self.0.iter().enumerate().try_for_each(|(at, range)| {
            let before = if at == 0 { "=" } else { ", " };
            write!(f, "{before}{range}")
        })
    }
}

/// A part of a whole: its first byte and its last, both in it, the last no
/// earlier than the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Part {
    first: u64,
    last: u64,
}

impl Part {
    /// The part from `first` to `last`; nothing where `last` comes before
    /// `first`.
    #[must_use]
    pub const fn new(first: u64, last: u64) -> Option<Self> {
        if last < first {
            return None;
        }
        Some(Self { first, last })
    }

    /// Its first byte.
    #[must_use]
    pub const fn first(&self) -> u64 {
        self.first
    }

    /// Its last byte.
    #[must_use]
    pub const fn last(&self) -> u64 {
        self.last
    }

    /// How many bytes it is, up to what 64 bits count: a part of every
    /// byte 64 bits can name is one more than that.
    #[must_use]
    pub const fn length(&self) -> u64 {
        self.last.saturating_sub(self.first).saturating_add(1)
    }
}

/// What a response's `Content-Range` says (RFC 9110 §14.4): the part it
/// holds of a whole and that whole's length where it is known, or, in a
/// `416`, the length of a whole no part asked for is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContentRange {
    /// The part, or nothing where none asked for was there.
    part: Option<Part>,
    /// The whole's length, where it is known; always where there is no
    /// part.
    complete: Option<u64>,
}

impl ContentRange {
    /// `part` of a whole of `complete` bytes, or of a whole whose length is
    /// not known; nothing where the whole ends before the part does.
    #[must_use]
    pub const fn of(part: Part, complete: Option<u64>) -> Option<Self> {
        if let Some(complete) = complete
            && complete <= part.last
        {
            return None;
        }
        Some(Self {
            part: Some(part),
            complete,
        })
    }

    /// The `Content-Range` of a `416`: a whole of `complete` bytes, which
    /// holds no part that was asked for.
    #[must_use]
    pub const fn unsatisfied(complete: u64) -> Self {
        Self {
            part: None,
            complete: Some(complete),
        }
    }

    /// `field` read as a `Content-Range`: `bytes`, in any case, a space,
    /// and `first-last/complete`, `first-last/*` where the whole's length
    /// is not known, or `*/complete`.
    ///
    /// # Errors
    ///
    /// A [`ByteRangeError`] at the first byte of the fault: `unit`,
    /// `malformed`, `number` and `backwards` as [`ByteRanges::read`] has
    /// them, and `beyond` where the whole ends before the part does, which
    /// RFC 9110 §14.4 has a recipient refuse.
    pub fn read(field: &str) -> Result<Self, ByteRangeError> {
        let mut reading = Reader::new(field);
        let unit = reading.at;
        if !reading
            .token()
            .is_some_and(|token| token.eq_ignore_ascii_case(BYTES))
        {
            return Err(reading.unit_or_malformed(unit));
        }
        reading.expect(b' ')?;
        let part = if reading.eat(b'*') {
            None
        } else {
            let first_at = reading.at;
            let first = reading.number()?;
            reading.expect(b'-')?;
            let last = reading.number()?;
            Some(Part::new(first, last).ok_or(ByteRangeError {
                kind: ByteRangeKind::Backwards,
                at: first_at,
            })?)
        };
        reading.expect(b'/')?;
        let complete_at = reading.at;
        let range = match part {
            None => Self::unsatisfied(reading.number()?),
            Some(part) => {
                let complete = if reading.eat(b'*') {
                    None
                } else {
                    Some(reading.number()?)
                };
                Self::of(part, complete).ok_or(ByteRangeError {
                    kind: ByteRangeKind::Beyond,
                    at: complete_at,
                })?
            }
        };
        if !reading.done() {
            return Err(reading.fault(ByteRangeKind::Malformed));
        }
        Ok(range)
    }

    /// The part it holds, or nothing in a `416`.
    #[must_use]
    pub const fn part(&self) -> Option<Part> {
        self.part
    }

    /// The whole's length, where it says.
    #[must_use]
    pub const fn complete(&self) -> Option<u64> {
        self.complete
    }
}

/// The range as a `Content-Range` writes it: `bytes 0-99/1000`,
/// `bytes 0-99/*` or `bytes */1000`.
impl fmt::Display for ContentRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{BYTES} ")?;
        match self.part {
            Some(part) => write!(f, "{}-{}/", part.first, part.last)?,
            None => f.write_str("*/")?,
        }
        match self.complete {
            Some(complete) => write!(f, "{complete}"),
            None => f.write_str("*"),
        }
    }
}

/// How a server answers a request for ranges of a whole of known length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Answer {
    /// The whole, `200`.
    Whole,
    /// One part, `206`, with the `Content-Range` that names it.
    Part(ContentRange),
    /// No part asked for is there, `416`, with the `Content-Range` that
    /// names the whole's length.
    Unsatisfiable(ContentRange),
}

impl Answer {
    /// The status it is answered with.
    #[must_use]
    pub const fn status(&self) -> u16 {
        match self {
            Self::Whole => status::OK,
            Self::Part(_) => status::PARTIAL_CONTENT,
            Self::Unsatisfiable(_) => status::RANGE_NOT_SATISFIABLE,
        }
    }

    /// The `Content-Range` it is answered with, where it has one.
    #[must_use]
    pub const fn content_range(&self) -> Option<ContentRange> {
        match self {
            Self::Whole => None,
            Self::Part(range) | Self::Unsatisfiable(range) => Some(*range),
        }
    }
}

/// How a server answers a request made with `method` and `headers` for a
/// whole of `length` bytes, as [`ByteRanges::answer`] answers its `Range`.
///
/// The whole is answered to any method but `GET`, the one RFC 9110 §14.2
/// defines a range for, and where the request has no `Range`, more than
/// one, or one that cannot be read, which the same section has a server
/// pass over. An `If-Range` is the caller's to weigh first: where it does
/// not hold, the caller answers the whole without asking this.
#[must_use]
pub fn answer(method: Method, headers: &Headers, length: u64) -> Answer {
    let mut fields = headers.all("range");
    let field = match (fields.next(), fields.next()) {
        (Some(field), None) if method == Method::Get => field.expose(),
        _ => return Answer::Whole,
    };
    ByteRanges::read(&field).map_or(Answer::Whole, |ranges| ranges.answer(length))
}

/// What came back for a request that asked for `asked`, where it is what
/// was asked for: the whole where nothing was asked, or the part asked for
/// with what its `Content-Range` says of the whole.
///
/// A part answers a range that starts where the range starts and ends
/// where it ends, or at the whole's end where the whole is shorter: so the
/// last byte of a part that ends early is the last of a whole of known
/// length, and a suffix is the last bytes of a whole whose length is said.
/// A whole whose length is not said holds any part that starts where it
/// was asked and ends no later.
///
/// # Errors
///
/// A [`PartError`]: `partial` where a part came back and none was asked,
/// `whole` where a part was asked and the whole came back, which RFC 9110
/// lets a server answer and which a reader that seeks takes from the
/// start, `unsatisfiable` for a `416`, `status` for any other status but
/// `200` and `206`, `content_range` where a `206` has no `Content-Range`
/// that names a part, more than one, or one that cannot be read, and
/// `other_part` where it names another part than the one asked for.
pub fn received(asked: Option<ByteRange>, response: &Response) -> Result<Received, PartError> {
    let refused = |kind| Err(PartError(kind));
    match (asked, response.status) {
        (None, status::OK) => Ok(Received::Whole),
        (None, status::PARTIAL_CONTENT) => refused(PartKind::Partial),
        (Some(_), status::OK) => refused(PartKind::Whole),
        (Some(_), status::RANGE_NOT_SATISFIABLE) => refused(PartKind::Unsatisfiable),
        (Some(asked), status::PARTIAL_CONTENT) => {
            let mut fields = response.headers.all("content-range");
            let range = match (fields.next(), fields.next()) {
                (Some(field), None) => ContentRange::read(&field.expose()).ok(),
                _ => None,
            };
            let Some((range, part)) = range.and_then(|range| Some((range, range.part?))) else {
                return refused(PartKind::ContentRange);
            };
            if answers(asked, part, range.complete) {
                Ok(Received::Part(range))
            } else {
                refused(PartKind::OtherPart)
            }
        }
        _ => refused(PartKind::Status),
    }
}

/// Whether `part` of a whole of `complete` bytes, where that is said, is
/// the part `asked` asks for.
fn answers(asked: ByteRange, part: Part, complete: Option<u64>) -> bool {
    let ends_the_whole =
        |part: Part| complete.is_none_or(|complete| part.last.checked_add(1) == Some(complete));
    match asked.0 {
        Spec::From(first) => part.first == first && ends_the_whole(part),
        Spec::Span(first, last) => {
            part.first == first && part.last <= last && (part.last == last || ends_the_whole(part))
        }
        Spec::Suffix(length) => complete
            .is_some_and(|complete| ends_the_whole(part) && part.length() == length.min(complete)),
    }
}

/// What came back for a request, where it is what was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Received {
    /// The whole, as it was asked for.
    Whole,
    /// The part asked for, and the whole's length where it is said.
    Part(ContentRange),
}

/// Why a `Range` or a `Content-Range` was not read, and the byte of the
/// field the fault is at. A field holds nothing secret, and the error
/// holds nothing of it all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ByteRangeError {
    kind: ByteRangeKind,
    at: usize,
}

impl ByteRangeError {
    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> ByteRangeKind {
        self.kind
    }

    /// The kind's name, as [`ByteRangeKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The byte of the field the fault is at, the first being 0.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl fmt::Display for ByteRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, at byte {}", self.kind, self.at)
    }
}

impl std::error::Error for ByteRangeError {}

/// What makes a `Range` or a `Content-Range` one that is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ByteRangeKind {
    /// Its unit is a token other than `bytes`.
    Unit,
    /// It is not written as its grammar has it.
    Malformed,
    /// A number in it is past what 64 bits count.
    Number,
    /// A range's last byte comes before its first.
    Backwards,
    /// The whole a `Content-Range` names ends before its part does.
    Beyond,
    /// A `Range` names more than [`MOST_RANGES`] ranges.
    TooMany,
}

impl ByteRangeKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::Malformed => "malformed",
            Self::Number => "number",
            Self::Backwards => "backwards",
            Self::Beyond => "beyond",
            Self::TooMany => "too_many",
        }
    }
}

impl fmt::Display for ByteRangeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unit => "a range is counted in bytes, and no other unit is read",
            Self::Malformed => "the range is not written as RFC 9110 writes one",
            Self::Number => "a byte of a range is past what 64 bits count",
            Self::Backwards => "a range's last byte comes before its first",
            Self::Beyond => "the whole ends before the part it is said to hold",
            Self::TooMany => "a Range names more ranges than are read",
        })
    }
}

/// Why what came back is not what was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PartError(PartKind);

impl PartError {
    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> PartKind {
        self.0
    }

    /// The kind's name, as [`PartKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.0.name()
    }
}

impl fmt::Display for PartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for PartError {}

/// What makes an answer another than the one asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PartKind {
    /// A part came back, `206`, where the whole was asked for.
    Partial,
    /// The whole came back, `200`, where a part was asked for.
    Whole,
    /// No part asked for is there, `416`.
    Unsatisfiable,
    /// The status is none of `200`, `206` and `416`.
    Status,
    /// A `206` has no one `Content-Range` that names a part.
    ContentRange,
    /// The part a `206` names is not the part asked for.
    OtherPart,
}

impl PartKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Partial => "partial",
            Self::Whole => "whole",
            Self::Unsatisfiable => "unsatisfiable",
            Self::Status => "status",
            Self::ContentRange => "content_range",
            Self::OtherPart => "other_part",
        }
    }
}

impl fmt::Display for PartKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Partial => "a part came back where the whole was asked for",
            Self::Whole => "the whole came back where a part was asked for",
            Self::Unsatisfiable => "no part asked for is in the whole",
            Self::Status => "the status answers no request for bytes",
            Self::ContentRange => "a partial answer has no one Content-Range that names a part",
            Self::OtherPart => "the part that came back is not the part asked for",
        })
    }
}

/// A field being read, and the byte of it next.
struct Reader<'t> {
    field: &'t str,
    at: usize,
    end: usize,
}

impl<'t> Reader<'t> {
    /// `field`, past the spaces and tabs at either end of it.
    fn new(field: &'t str) -> Self {
        let blank = [' ', '\t'];
        let at = field
            .len()
            .saturating_sub(field.trim_start_matches(blank).len());
        let end = field.trim_end_matches(blank).len().max(at);
        Self { field, at, end }
    }

    /// The byte next, where one is before the end.
    fn peek(&self) -> Option<u8> {
        (self.at < self.end)
            .then(|| self.field.as_bytes().get(self.at).copied())
            .flatten()
    }

    /// Whether every byte has been read.
    fn done(&self) -> bool {
        self.at >= self.end
    }

    /// Past `byte`, where it is next.
    fn eat(&mut self, byte: u8) -> bool {
        let next = self.peek() == Some(byte);
        if next {
            self.at = self.at.saturating_add(1);
        }
        next
    }

    /// Past `byte`, which must be next.
    fn expect(&mut self, byte: u8) -> Result<(), ByteRangeError> {
        if self.eat(byte) {
            Ok(())
        } else {
            Err(self.fault(ByteRangeKind::Malformed))
        }
    }

    /// Past any spaces and tabs.
    fn space(&mut self) {
        while self.eat(b' ') || self.eat(b'\t') {}
    }

    /// The token next, where one is.
    fn token(&mut self) -> Option<&'t str> {
        let start = self.at;
        while self
            .peek()
            .is_some_and(|byte| crate::field::tchar(char::from(byte)))
        {
            self.at = self.at.saturating_add(1);
        }
        self.field
            .get(start..self.at)
            .filter(|token| !token.is_empty())
    }

    /// The fault of a unit read from `start`: another token is another
    /// unit, and anything else no unit at all.
    fn unit_or_malformed(&self, start: usize) -> ByteRangeError {
        let kind = if self.at > start {
            ByteRangeKind::Unit
        } else {
            ByteRangeKind::Malformed
        };
        ByteRangeError { kind, at: start }
    }

    /// The decimal number next.
    fn number(&mut self) -> Result<u64, ByteRangeError> {
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.at = self.at.saturating_add(1);
        }
        let digits = self.field.get(start..self.at).unwrap_or_default();
        if digits.is_empty() {
            return Err(self.fault(ByteRangeKind::Malformed));
        }
        digits.parse().map_err(|_| ByteRangeError {
            kind: ByteRangeKind::Number,
            at: start,
        })
    }

    /// The range of a `Range` next: `first-last`, `first-` or `-length`.
    fn range(&mut self) -> Result<ByteRange, ByteRangeError> {
        let start = self.at;
        if self.eat(b'-') {
            // A suffix of no bytes is in the grammar, and no whole holds
            // it: it is read, and answers nothing.
            return Ok(ByteRange(Spec::Suffix(self.number()?)));
        }
        let first = self.number()?;
        self.expect(b'-')?;
        if !self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            return Ok(ByteRange::starting_at(first));
        }
        let last = self.number()?;
        ByteRange::span(first, last).ok_or(ByteRangeError {
            kind: ByteRangeKind::Backwards,
            at: start,
        })
    }

    /// The error of `kind` at the byte next.
    const fn fault(&self, kind: ByteRangeKind) -> ByteRangeError {
        ByteRangeError { kind, at: self.at }
    }
}

#[cfg(test)]
mod tests;
