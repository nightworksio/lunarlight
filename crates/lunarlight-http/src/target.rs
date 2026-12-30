//! A request's target as its bytes arrived, held to the one normal form
//! every reader of it agrees on.
//!
//! A gate in front of a service checks the path it is asked for, and the
//! service reads the path again. Where the two read it differently, as
//! one decoding `%2e%2e` and the other not, or one trimming a trailing dot
//! and the other not, the gate checks one path and the service serves
//! another. So a target is taken only in a form that decodes to one path:
//! no dot segment, no doubled slash, no `;` parameter, no encoded
//! backslash or control character, no percent-encoding of a byte that
//! needs none, no byte outside what a URL's path and query are made of, no
//! segment that a server trimming dots or spaces reads as another, and no
//! query parameter whose name is encoded. An encoded slash is kept inside
//! its segment, as `AC%2FDC` names one artist, but a server that decodes
//! it before it resolves dot segments reads `a%2F..%2Fb` as `b`: so what
//! stands between encoded slashes is held to the rules of a segment too.
//! What a gate and a service read in it can then differ only by the
//! reserved characters an encoding keeps.
//!
//! A query is held to what a URL's query is made of, as the path is, or,
//! for a gate in front of services whose clients write `?x=a|b` or
//! `?ids[]=1` as it stands, [left as it was written](QueryReading::AsWritten).
//! The path is held to the same form either way.

use std::fmt;

use lunarlight_encoding::percent;
use lunarlight_secret::withheld::path_without_credentials;

/// The most bytes of a target that are read where the caller sets no
/// other bound: what RFC 9112 asks every server to take (section 3).
pub const MOST_BYTES: usize = 8000;

/// How the query of a [`Target`] is read. Its path is read one way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum QueryReading {
    /// As RFC 3986 writes a query: path characters, `/`, `?`, and a `%` only
    /// before two hexadecimal digits.
    #[default]
    Strict,
    /// As its client wrote it: every byte of ASCII that is seen, `!` to `~`
    /// (21 to 7E in hexadecimal), but the `#` of a fragment. So `|`, `[`, `]`,
    /// `{`, `}`, `"`, `<`, `>`, `\`, `^` and a backquote pass, and so does a
    /// `%` whatever follows it in a value.
    ///
    /// A control byte, a blank and a byte past ASCII are refused as they are
    /// in a strict query: no line can end in one and no request line be cut
    /// by one, so a target handed on as it is starts no second header and no
    /// second request. A parameter whose name holds a `%` is refused too, as
    /// a gate would read one name in it and the service another.
    AsWritten,
}

impl QueryReading {
    /// The reading's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::AsWritten => "as_written",
        }
    }

    /// Whether `byte` may stand in a query so read.
    const fn holds(self, byte: u8) -> bool {
        match self {
            Self::Strict => in_path(byte) || byte == b'?',
            Self::AsWritten => byte.is_ascii_graphic() && byte != b'#',
        }
    }
}

/// A request's target in origin form (RFC 9112, section 3.2.1), held to
/// the normal form, as its bytes arrived.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Target {
    written: String,
    /// Where the path ends: at the `?`, or at the end.
    path_end: usize,
}

impl Target {
    /// `raw` read as a request's target, within [`MOST_BYTES`], its query
    /// strictly.
    ///
    /// # Errors
    ///
    /// As [`read_as`](Self::read_as) says.
    pub fn read(raw: &str) -> Result<Self, TargetError> {
        Self::read_within(raw, MOST_BYTES)
    }

    /// `raw` read as a request's target, within `most` bytes, its query
    /// strictly.
    ///
    /// # Errors
    ///
    /// As [`read_as`](Self::read_as) says.
    pub fn read_within(raw: &str, most: usize) -> Result<Self, TargetError> {
        Self::read_as(raw, most, QueryReading::Strict)
    }

    /// `raw` read as a request's target, within `most` bytes, its query as
    /// `query` says.
    ///
    /// ```
    /// use lunarlight_http::QueryReading;
    /// use lunarlight_http::target::{MOST_BYTES, Target};
    ///
    /// let asked = "/items?ids[]=1&sort=name|asc";
    /// assert!(Target::read(asked).is_err());
    /// let target = Target::read_as(asked, MOST_BYTES, QueryReading::AsWritten)?;
    /// assert_eq!(target.query(), Some("ids[]=1&sort=name|asc"));
    /// assert_eq!(target.pairs()[0], ("ids[]", Some("1")));
    /// # Ok::<(), lunarlight_http::TargetError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`TargetError`], naming the first rule of the normal form the target
    /// breaks, in the order [`TargetKind`] lists them, and the first byte
    /// that breaks it.
    pub fn read_as(raw: &str, most: usize, query: QueryReading) -> Result<Self, TargetError> {
        let fault = |kind, at| Err(TargetError { kind, at });
        if raw.len() > most {
            return fault(TargetKind::TooLong, most);
        }
        if !raw.starts_with('/') {
            return fault(TargetKind::NotOrigin, 0);
        }
        if let Some(at) = raw.find('#') {
            return fault(TargetKind::NotOrigin, at);
        }
        let path_end = raw.find('?').unwrap_or(raw.len());
        let path = raw.get(..path_end).unwrap_or_default();
        if let Some(at) = segment_fault(path) {
            return fault(TargetKind::Segment, at);
        }
        let asked = raw.get(path_end..).unwrap_or_default();
        let made_of = path.bytes().position(|byte| !in_path(byte)).or_else(|| {
            asked
                .bytes()
                .position(|byte| !query.holds(byte))
                .map(|at| at.saturating_add(path_end))
        });
        if let Some(at) = made_of {
            return fault(TargetKind::Character, at);
        }
        if let Some((kind, at)) = escape_fault(raw, path_end, query) {
            return fault(kind, at);
        }
        let target = Self {
            written: raw.to_owned(),
            path_end,
        };
        if let Some(at) = target.text_fault() {
            return fault(TargetKind::Text, at);
        }
        if let Some(at) = target.trimmed_fault() {
            return fault(TargetKind::Trimmed, at);
        }
        if let Some(at) = target.encoded_name() {
            return fault(TargetKind::EncodedName, at);
        }
        Ok(target)
    }

    /// The target, as its bytes arrived.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }

    /// The path, everything before the first `?`, as it arrived.
    #[must_use]
    pub fn path(&self) -> &str {
        self.written.get(..self.path_end).unwrap_or_default()
    }

    /// The query, everything after the first `?`, as it arrived; nothing
    /// where there is no `?`.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        self.written.get(self.path_end..)?.strip_prefix('?')
    }

    /// Each segment of the path after its leading `/`, decoded once: a
    /// `%2F` stays inside its segment, as a `/` it names is no separator.
    #[must_use]
    pub fn segments(&self) -> Vec<String> {
        self.raw_segments()
            .map(|(_, segment)| String::from_utf8_lossy(&percent::decode(segment)).into_owned())
            .collect()
    }

    /// The query's parameters in the order they came, each its name and
    /// its value where it carries an `=`, as they arrived; an empty one, as
    /// `&&` writes it, is left out.
    #[must_use]
    pub fn pairs(&self) -> Vec<(&str, Option<&str>)> {
        self.query()
            .unwrap_or_default()
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (pair, None),
            })
            .collect()
    }

    /// Each segment of the path and the byte it starts at.
    fn raw_segments(&self) -> impl Iterator<Item = (usize, &str)> {
        let mut at: usize = 1;
        self.path()
            .get(1..)
            .unwrap_or_default()
            .split('/')
            .map(move |segment| {
                let start = at;
                at = at.saturating_add(segment.len()).saturating_add(1);
                (start, segment)
            })
    }

    /// The first byte of a segment's escapes that decode to no UTF-8.
    fn text_fault(&self) -> Option<usize> {
        self.raw_segments().find_map(|(start, segment)| {
            crate::percent::decode_text(segment)
                .err()
                .map(|refused| start.saturating_add(refused.at()))
        })
    }

    /// The first byte of a segment that a server trimming a trailing dot or
    /// space reads as another: one whose decoding ends in either, before an
    /// encoded slash or backslash or at its end.
    fn trimmed_fault(&self) -> Option<usize> {
        self.raw_segments().find_map(|(start, segment)| {
            let decoded = percent::decode(segment);
            pieces(&decoded)
                .iter()
                .any(|piece| matches!(piece.last(), Some(b'.' | b' ')))
                .then_some(start)
        })
    }

    /// The first byte of a query parameter whose name is encoded.
    fn encoded_name(&self) -> Option<usize> {
        let query = self.query()?;
        let mut at = self.path_end.saturating_add(1);
        for pair in query.split('&') {
            let name = pair.split_once('=').map_or(pair, |(name, _)| name);
            if name.contains('%') {
                return Some(at);
            }
            at = at.saturating_add(pair.len()).saturating_add(1);
        }
        None
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

/// Its path without a key in a segment of it, and its query withheld: a
/// query may carry a token, as the `code` of an OAuth callback or an
/// `access_token` does.
impl fmt::Debug for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Target")
            .field("path", &path_without_credentials(self.path()))
            .field("query", &self.query().map(|_| lunarlight_secret::REDACTED))
            .finish()
    }
}

/// The first byte of a dot segment, an empty one or a `;` in `path`, or
/// of a segment that an encoded slash or backslash parts into such a
/// piece.
fn segment_fault(path: &str) -> Option<usize> {
    let mut at: usize = 1;
    for segment in path.get(1..).unwrap_or_default().split('/') {
        let last = at.saturating_add(segment.len()) == path.len();
        let decoded = percent::decode(segment);
        let pieces = pieces(&decoded);
        let parted = pieces.len() > 1
            && pieces
                .iter()
                .any(|piece| matches!(*piece, b"" | b"." | b".."));
        if matches!(segment, "." | "..") || (segment.is_empty() && !last) || parted {
            return Some(at);
        }
        if let Some(semicolon) = segment.find(';') {
            return Some(at.saturating_add(semicolon));
        }
        at = at.saturating_add(segment.len()).saturating_add(1);
    }
    None
}

/// What a decoded segment holds between its slashes and backslashes, as a
/// server that decodes them before it reads the path parts it.
fn pieces(decoded: &[u8]) -> Vec<&[u8]> {
    decoded.split(|byte| matches!(byte, b'/' | b'\\')).collect()
}

/// The first fault of an escape in `raw`: a `%` without two hexadecimal
/// digits, a backslash or a control character in the path, or a byte that
/// needs no escape. An escape of the query is held to its two digits alone,
/// and to nothing where the query is read as it was written.
fn escape_fault(raw: &str, path_end: usize, query: QueryReading) -> Option<(TargetKind, usize)> {
    let path = raw.get(..path_end).unwrap_or(raw);
    let in_path = path.match_indices('%').find_map(|(at, _)| {
        let named = match escaped(raw, at) {
            Ok(named) => named,
            Err(fault) => return Some(fault),
        };
        if named == b'\\' {
            return Some((TargetKind::Segment, at));
        }
        if named.is_ascii_control() {
            return Some((TargetKind::Control, at));
        }
        let needless = percent::Kept::UNRESERVED.keeps(named) || named == b'%';
        needless.then_some((TargetKind::NeedlessEscape, at))
    });
    in_path.or_else(|| {
        if query == QueryReading::AsWritten {
            return None;
        }
        let after = raw.get(path_end..).unwrap_or_default();
        after
            .match_indices('%')
            .find_map(|(at, _)| escaped(raw, path_end.saturating_add(at)).err())
    })
}

/// The byte the escape whose `%` is at `at` in `raw` names, or the fault
/// where it has no two hexadecimal digits. The digits are read from the
/// whole of `raw`, so an escape that the query's `?` cuts short is one.
fn escaped(raw: &str, at: usize) -> Result<u8, (TargetKind, usize)> {
    let digits = raw
        .get(at.saturating_add(1)..at.saturating_add(3))
        .unwrap_or_default();
    match u8::from_str_radix(digits, 16) {
        Ok(named) if digits.bytes().all(|byte| byte.is_ascii_hexdigit()) => Ok(named),
        _ => Err((TargetKind::Escape, at)),
    }
}

/// Whether `byte` may stand in a path as it is: a path character, `/` or
/// the `%` of an escape (RFC 3986, section 3.3).
const fn in_path(byte: u8) -> bool {
    percent::Kept::UNRESERVED.keeps(byte)
        || matches!(
            byte,
            b'!' | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
                | b':'
                | b'@'
                | b'/'
                | b'%'
        )
}

/// Which rule of the normal form a target breaks, in the order they are
/// asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TargetKind {
    /// It is longer than is read.
    TooLong,
    /// It is not a path from the root, or carries a fragment.
    NotOrigin,
    /// A `.` or `..` segment, an empty segment but the last, a `;`, or an
    /// encoded backslash in the path; or a segment that an encoded slash or
    /// backslash parts into a `.`, a `..` or an empty piece.
    Segment,
    /// A byte a URL's path or query is not made of.
    Character,
    /// A `%` not followed by two hexadecimal digits, in the path or in a
    /// query read strictly.
    Escape,
    /// A percent-encoding in the path of a control character, `%00` to
    /// `%1F` or `%7F`, which a server may end a path at or split a line at.
    Control,
    /// A percent-encoding in the path of an unreserved character or of
    /// `%` itself.
    NeedlessEscape,
    /// A segment's escapes decode to no UTF-8.
    Text,
    /// A segment whose decoding ends in a dot or a space, at its end or
    /// before an encoded slash or backslash, which a server trimming either
    /// reads as another.
    Trimmed,
    /// A query parameter whose name holds a percent-encoding.
    EncodedName,
}

impl TargetKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::NotOrigin => "not_origin",
            Self::Segment => "segment",
            Self::Character => "character",
            Self::Escape => "escape",
            Self::Control => "control",
            Self::NeedlessEscape => "needless_escape",
            Self::Text => "text",
            Self::Trimmed => "trimmed",
            Self::EncodedName => "encoded_name",
        }
    }
}

impl fmt::Display for TargetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "the target is longer than is read",
            Self::NotOrigin => "a target is a path from the root, without a fragment",
            Self::Segment => {
                "a target's path holds no dot segment, empty segment, `;` or encoded backslash, \
                 encoded slashes included"
            }
            Self::Character => "a target holds only what a URL's path and query are made of",
            Self::Escape => "a `%` is not followed by two hexadecimal digits",
            Self::Control => "a target's path escapes no control character",
            Self::NeedlessEscape => "a target's path escapes no unreserved character and no `%`",
            Self::Text => "a segment of the target's path decodes to no UTF-8",
            Self::Trimmed => {
                "a segment of the target's path ends in a dot or a space, encoded slashes included"
            }
            Self::EncodedName => "a query parameter's name holds no escape",
        })
    }
}

/// Why a target is not in the normal form, and where. It holds the place
/// and never the target: a query may carry a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TargetError {
    kind: TargetKind,
    at: usize,
}

impl TargetError {
    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> TargetKind {
        self.kind
    }

    /// The kind's name, as [`TargetKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The byte of the target the fault is at, the first being 0: the byte
    /// that breaks the rule, the `%` of an escape, the first byte of the
    /// segment or the parameter, or the first byte past the bound.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl fmt::Display for TargetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, at byte {}", self.kind, self.at)
    }
}

impl std::error::Error for TargetError {}

#[cfg(test)]
mod tests;
