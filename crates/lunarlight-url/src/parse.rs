//! The URL Standard's basic URL parser (section 4.4), without a state
//! override, its input always UTF-8: a text read into a URL's record, on
//! its own or against a base.
//!
//! The parser is the standard's state machine, state for state, so that
//! what a browser makes of a text this makes of it too. Each state reads
//! the character at the pointer, or the end, and may step the pointer back
//! to read a character again in another state.

use lunarlight_secret::Secret;

use crate::error::Error;
use crate::host::{self, Host};
use crate::percent::{self, Set};

/// The special schemes and their default ports (section 4.1). `file` has
/// none.
pub const SPECIAL_SCHEMES: [(&str, Option<u16>); 6] = [
    ("ftp", Some(21)),
    ("file", None),
    ("http", Some(80)),
    ("https", Some(443)),
    ("ws", Some(80)),
    ("wss", Some(443)),
];

/// The most bytes of a text read as a URL, counted as it is given, before
/// the spaces at its ends and the breaks within are taken out. A text
/// longer is refused before it is read, as a URL a stranger chose may be
/// any length and each character read costs a few times its bytes.
///
/// 64 KiB is many times what a server takes in a request's line, from 8
/// to 16 KiB in the common ones, so a URL a request could be sent to is
/// not refused by it.
pub const MOST_URL_BYTES: usize = 65_536;

/// Whether `scheme` is special.
pub(crate) fn is_special(scheme: &str) -> bool {
    SPECIAL_SCHEMES
        .iter()
        .any(|(special, _)| *special == scheme)
}

/// The default port of `scheme`, where it is special and has one.
#[must_use]
pub fn default_port(scheme: &str) -> Option<u16> {
    SPECIAL_SCHEMES
        .iter()
        .find(|(special, _)| *special == scheme)
        .and_then(|(_, port)| *port)
}

/// A URL's path: opaque, as a URL whose scheme is followed by neither `/`
/// nor a host has, or a list of segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Path {
    Opaque(String),
    Segments(Vec<String>),
}

/// A URL's record (section 4.1), each part as the serializer writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Record {
    pub(crate) scheme: String,
    pub(crate) username: String,
    /// The password, held as a `Secret` so that no `Debug` of a record
    /// prints it.
    pub(crate) password: Secret<String>,
    pub(crate) host: Option<Host>,
    pub(crate) port: Option<u16>,
    pub(crate) path: Path,
    pub(crate) query: Option<String>,
    pub(crate) fragment: Option<String>,
}

impl Record {
    fn new() -> Self {
        Self {
            scheme: String::new(),
            username: String::new(),
            password: Secret::new(String::new()),
            host: None,
            port: None,
            path: Path::Segments(Vec::new()),
            query: None,
            fragment: None,
        }
    }

    fn special(&self) -> bool {
        is_special(&self.scheme)
    }

    /// The standard's *shorten a URL's path*: the last segment taken off,
    /// but a `file` URL's drive letter, which stays.
    fn shorten(&mut self) {
        let file = self.scheme == "file";
        if let Path::Segments(segments) = &mut self.path
            && !(file
                && segments.len() == 1
                && segments
                    .first()
                    .is_some_and(|first| normalized_drive(first)))
        {
            segments.pop();
        }
    }

    fn push(&mut self, segment: String) {
        if let Path::Segments(segments) = &mut self.path {
            segments.push(segment);
        }
    }

    fn segments_empty(&self) -> bool {
        matches!(&self.path, Path::Segments(segments) if segments.is_empty())
    }

    /// The login, host, port, path and query of `base`, taken over.
    fn take_from(&mut self, base: &Self) {
        self.username.clone_from(&base.username);
        self.password.clone_from(&base.password);
        self.host.clone_from(&base.host);
        self.port = base.port;
        self.path.clone_from(&base.path);
        self.query.clone_from(&base.query);
    }
}

/// The parser's states (section 4.4), but those of a state override.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    SchemeStart,
    Scheme,
    NoScheme,
    SpecialRelativeOrAuthority,
    PathOrAuthority,
    Relative,
    RelativeSlash,
    SpecialAuthoritySlashes,
    SpecialAuthorityIgnoreSlashes,
    Authority,
    Host,
    Port,
    File,
    FileSlash,
    FileHost,
    PathStart,
    Path,
    OpaquePath,
    Query,
    Fragment,
}

/// Whether `character` is a C0 control or the space, which the parser
/// takes off both ends of its input.
const fn control_or_space(character: char) -> bool {
    character <= ' '
}

/// The parser's input: without the C0 controls and spaces at either end,
/// and without any tab or line break.
fn prepared(input: &str) -> Vec<char> {
    input
        .trim_matches(control_or_space)
        .chars()
        .filter(|character| !matches!(character, '\t' | '\n' | '\r'))
        .collect()
}

/// The record `input` writes, against `base` where one is given.
pub(crate) fn parse(input: &str, base: Option<&Record>) -> Result<Record, Error> {
    if input.len() > MOST_URL_BYTES {
        return Err(Error::TooLong);
    }
    let mut parser = Parser {
        input: prepared(input),
        base,
        url: Record::new(),
        state: State::SchemeStart,
        buffer: String::new(),
        at_sign_seen: false,
        inside_brackets: false,
        password_token_seen: false,
        password: String::new(),
        pointer: 0,
    };
    loop {
        let c = parser.input.get(parser.pointer).copied();
        // A state that answers `true` keeps the pointer where it is, so the
        // next state reads the same character: the standard's *decrease
        // pointer by 1*.
        if parser.step(c)? {
            continue;
        }
        if parser.pointer >= parser.input.len() {
            return Ok(parser.url);
        }
        parser.pointer = parser.pointer.saturating_add(1);
    }
}

/// The basic URL parser's variables (section 4.4), each state a method that
/// reads the character `c` at the pointer, or the end, and answers whether
/// the next state reads that character again.
struct Parser<'b> {
    input: Vec<char>,
    base: Option<&'b Record>,
    url: Record,
    state: State,
    buffer: String,
    at_sign_seen: bool,
    inside_brackets: bool,
    password_token_seen: bool,
    /// The password as the authority state writes it, each `@` adding to
    /// it in place. It goes into the record's `Secret` once, where the
    /// authority ends: taken out of the secret and put back at each `@`,
    /// it would be copied whole each time, and a run of `@` would cost the
    /// square of its length.
    password: String,
    pointer: usize,
}

impl Parser<'_> {
    /// The character after the pointer, which a few states look ahead to.
    fn next(&self) -> Option<char> {
        self.input.get(self.pointer.saturating_add(1)).copied()
    }

    /// Reads `c` in the state the parser is in.
    fn step(&mut self, c: Option<char>) -> Result<bool, Error> {
        match self.state {
            State::SchemeStart => Ok(self.scheme_start(c)),
            State::Scheme => Ok(self.scheme(c)),
            State::NoScheme => self.no_scheme(c),
            State::SpecialRelativeOrAuthority => Ok(self.special_relative_or_authority(c)),
            State::PathOrAuthority => Ok(self.path_or_authority(c)),
            State::Relative => self.relative(c),
            State::RelativeSlash => Ok(self.relative_slash(c)),
            State::SpecialAuthoritySlashes => Ok(self.special_authority_slashes(c)),
            State::SpecialAuthorityIgnoreSlashes => Ok(self.special_authority_ignore_slashes(c)),
            State::Authority => self.authority(c),
            State::Host => self.host(c),
            State::Port => self.port(c),
            State::File => Ok(self.file(c)),
            State::FileSlash => Ok(self.file_slash(c)),
            State::FileHost => self.file_host(c),
            State::PathStart => Ok(self.path_start(c)),
            State::Path => Ok(self.path(c)),
            State::OpaquePath => Ok(self.opaque_path(c)),
            State::Query => Ok(self.query(c)),
            State::Fragment => Ok(self.fragment(c)),
        }
    }

    /// The standard's *scheme start state*.
    fn scheme_start(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        match c {
            Some(letter) if letter.is_ascii_alphabetic() => {
                self.buffer.push(letter.to_ascii_lowercase());
                self.state = State::Scheme;
            }
            _ => {
                self.state = State::NoScheme;
                again = true;
            }
        }
        again
    }

    /// The standard's *scheme state*.
    fn scheme(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        match c {
            Some(letter) if letter.is_ascii_alphanumeric() || matches!(letter, '+' | '-' | '.') => {
                self.buffer.push(letter.to_ascii_lowercase());
            }
            Some(':') => {
                self.url.scheme = std::mem::take(&mut self.buffer);
                if self.url.scheme == "file" {
                    self.state = State::File;
                } else if self.url.special()
                    && self.base.is_some_and(|base| base.scheme == self.url.scheme)
                {
                    self.state = State::SpecialRelativeOrAuthority;
                } else if self.url.special() {
                    self.state = State::SpecialAuthoritySlashes;
                } else if self.next() == Some('/') {
                    self.state = State::PathOrAuthority;
                    self.pointer = self.pointer.saturating_add(1);
                } else {
                    self.url.path = Path::Opaque(String::new());
                    self.state = State::OpaquePath;
                }
            }
            _ => {
                // No scheme after all: the text is read again from its
                // start as one without.
                self.buffer.clear();
                self.state = State::NoScheme;
                self.pointer = 0;
                again = true;
            }
        }
        again
    }

    /// The standard's *no scheme state*.
    fn no_scheme(&mut self, c: Option<char>) -> Result<bool, Error> {
        let mut again = false;
        let base = self.base.ok_or(Error::NoBase)?;
        let opaque = matches!(base.path, Path::Opaque(_));
        if opaque && c != Some('#') {
            return Err(Error::NoBase);
        }
        if opaque {
            self.url.scheme.clone_from(&base.scheme);
            self.url.path.clone_from(&base.path);
            self.url.query.clone_from(&base.query);
            self.url.fragment = Some(String::new());
            self.state = State::Fragment;
        } else if base.scheme != "file" {
            self.state = State::Relative;
            again = true;
        } else {
            self.state = State::File;
            again = true;
        }
        Ok(again)
    }

    /// The standard's *special relative or authority state*.
    fn special_relative_or_authority(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        if c == Some('/') && self.next() == Some('/') {
            self.state = State::SpecialAuthorityIgnoreSlashes;
            self.pointer = self.pointer.saturating_add(1);
        } else {
            self.state = State::Relative;
            again = true;
        }
        again
    }

    /// The standard's *path or authority state*.
    fn path_or_authority(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        if c == Some('/') {
            self.state = State::Authority;
        } else {
            self.state = State::Path;
            again = true;
        }
        again
    }

    /// The standard's *relative state*.
    fn relative(&mut self, c: Option<char>) -> Result<bool, Error> {
        let mut again = false;
        let base = self.base.ok_or(Error::NoBase)?;
        self.url.scheme.clone_from(&base.scheme);
        if c == Some('/') || (self.url.special() && c == Some('\\')) {
            self.state = State::RelativeSlash;
        } else {
            self.url.take_from(base);
            match c {
                Some('?') => {
                    self.url.query = Some(String::new());
                    self.state = State::Query;
                }
                Some('#') => {
                    self.url.fragment = Some(String::new());
                    self.state = State::Fragment;
                }
                Some(_) => {
                    self.url.query = None;
                    self.url.shorten();
                    self.state = State::Path;
                    again = true;
                }
                None => {}
            }
        }
        Ok(again)
    }

    /// The standard's *relative slash state*.
    fn relative_slash(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        if self.url.special() && matches!(c, Some('/' | '\\')) {
            self.state = State::SpecialAuthorityIgnoreSlashes;
        } else if c == Some('/') {
            self.state = State::Authority;
        } else {
            if let Some(base) = self.base {
                self.url.username.clone_from(&base.username);
                self.url.password.clone_from(&base.password);
                self.url.host.clone_from(&base.host);
                self.url.port = base.port;
            }
            self.state = State::Path;
            again = true;
        }
        again
    }

    /// The standard's *special authority slashes state*.
    fn special_authority_slashes(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        if c == Some('/') && self.next() == Some('/') {
            self.pointer = self.pointer.saturating_add(1);
        } else {
            again = true;
        }
        self.state = State::SpecialAuthorityIgnoreSlashes;
        again
    }

    /// The standard's *special authority ignore slashes state*.
    fn special_authority_ignore_slashes(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        if !matches!(c, Some('/' | '\\')) {
            self.state = State::Authority;
            again = true;
        }
        again
    }

    /// The standard's *authority state*.
    fn authority(&mut self, c: Option<char>) -> Result<bool, Error> {
        let mut again = false;
        let ends =
            matches!(c, None | Some('/' | '?' | '#')) || (self.url.special() && c == Some('\\'));
        if c == Some('@') {
            if self.at_sign_seen {
                self.buffer.insert_str(0, "%40");
            }
            self.at_sign_seen = true;
            for character in self.buffer.chars() {
                if character == ':' && !self.password_token_seen {
                    self.password_token_seen = true;
                    continue;
                }
                let part = if self.password_token_seen {
                    &mut self.password
                } else {
                    &mut self.url.username
                };
                percent::encode(part, character, Set::Userinfo);
            }
            self.buffer.clear();
        } else if ends {
            // The authority state is the only one that writes a password,
            // and a URL's is empty until it does, so the one written is the
            // URL's. It is moved, not copied, and moved before a refusal
            // too, so that the secret wipes it wherever the parse ends.
            self.url.password = Secret::new(std::mem::take(&mut self.password));
            if self.at_sign_seen && self.buffer.is_empty() {
                return Err(Error::HostMissing);
            }
            // Back to where the host starts, to read it again.
            self.pointer = self.pointer.saturating_sub(self.buffer.chars().count());
            self.buffer.clear();
            self.state = State::Host;
            again = true;
        } else if let Some(character) = c {
            self.buffer.push(character);
        }
        Ok(again)
    }

    /// The standard's *host state*.
    fn host(&mut self, c: Option<char>) -> Result<bool, Error> {
        let mut again = false;
        let ends =
            matches!(c, None | Some('/' | '?' | '#')) || (self.url.special() && c == Some('\\'));
        if c == Some(':') && !self.inside_brackets {
            if self.buffer.is_empty() {
                return Err(Error::HostMissing);
            }
            self.url.host = Some(host::parse(&self.buffer, !self.url.special())?);
            self.buffer.clear();
            self.state = State::Port;
        } else if let Some(character) = c.filter(|_| !ends) {
            if character == '[' {
                self.inside_brackets = true;
            } else if character == ']' {
                self.inside_brackets = false;
            }
            self.buffer.push(character);
        } else {
            again = true;
            if self.url.special() && self.buffer.is_empty() {
                return Err(Error::HostMissing);
            }
            self.url.host = Some(host::parse(&self.buffer, !self.url.special())?);
            self.buffer.clear();
            self.state = State::PathStart;
        }
        Ok(again)
    }

    /// The standard's *port state*.
    fn port(&mut self, c: Option<char>) -> Result<bool, Error> {
        let mut again = false;
        let ends =
            matches!(c, None | Some('/' | '?' | '#')) || (self.url.special() && c == Some('\\'));
        match c {
            Some(digit) if digit.is_ascii_digit() => self.buffer.push(digit),
            _ if ends => {
                if !self.buffer.is_empty() {
                    let port = port(&self.buffer).ok_or(Error::Port)?;
                    self.url.port = (default_port(&self.url.scheme) != Some(port)).then_some(port);
                    self.buffer.clear();
                }
                self.state = State::PathStart;
                again = true;
            }
            _ => return Err(Error::Port),
        }
        Ok(again)
    }

    /// The standard's *file state*.
    fn file(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        "file".clone_into(&mut self.url.scheme);
        self.url.host = Some(Host::Empty);
        if matches!(c, Some('/' | '\\')) {
            self.state = State::FileSlash;
        } else if let Some(base) = self.base.filter(|base| base.scheme == "file") {
            self.url.host.clone_from(&base.host);
            self.url.path.clone_from(&base.path);
            self.url.query.clone_from(&base.query);
            match c {
                Some('?') => {
                    self.url.query = Some(String::new());
                    self.state = State::Query;
                }
                Some('#') => {
                    self.url.fragment = Some(String::new());
                    self.state = State::Fragment;
                }
                Some(_) => {
                    self.url.query = None;
                    if starts_with_drive(self.input.get(self.pointer..).unwrap_or_default()) {
                        self.url.path = Path::Segments(Vec::new());
                    } else {
                        self.url.shorten();
                    }
                    self.state = State::Path;
                    again = true;
                }
                None => {}
            }
        } else {
            self.state = State::Path;
            again = true;
        }
        again
    }

    /// The standard's *file slash state*.
    fn file_slash(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        if matches!(c, Some('/' | '\\')) {
            self.state = State::FileHost;
        } else {
            if let Some(base) = self.base.filter(|base| base.scheme == "file") {
                self.url.host.clone_from(&base.host);
                if !starts_with_drive(self.input.get(self.pointer..).unwrap_or_default())
                    && let Path::Segments(segments) = &base.path
                    && let Some(first) = segments.first().filter(|first| normalized_drive(first))
                {
                    self.url.push(first.clone());
                }
            }
            self.state = State::Path;
            again = true;
        }
        again
    }

    /// The standard's *file host state*.
    fn file_host(&mut self, c: Option<char>) -> Result<bool, Error> {
        let mut again = false;
        if matches!(c, None | Some('/' | '\\' | '?' | '#')) {
            again = true;
            if drive(&self.buffer) {
                // The drive letter is the path's first segment,
                // and the buffer is read on in the path's state.
                self.state = State::Path;
            } else if self.buffer.is_empty() {
                self.url.host = Some(Host::Empty);
                self.state = State::PathStart;
            } else {
                let mut parsed = host::parse(&self.buffer, false)?;
                if parsed == Host::Domain("localhost".to_owned()) {
                    parsed = Host::Empty;
                }
                self.url.host = Some(parsed);
                self.buffer.clear();
                self.state = State::PathStart;
            }
        } else if let Some(character) = c {
            self.buffer.push(character);
        }
        Ok(again)
    }

    /// The standard's *path start state*.
    fn path_start(&mut self, c: Option<char>) -> bool {
        let mut again = false;
        if self.url.special() {
            self.state = State::Path;
            if !matches!(c, Some('/' | '\\')) {
                again = true;
            }
        } else if c == Some('?') {
            self.url.query = Some(String::new());
            self.state = State::Query;
        } else if c == Some('#') {
            self.url.fragment = Some(String::new());
            self.state = State::Fragment;
        } else if c.is_some() {
            // The host and the port end at the end, a `/`, a `?` or a `#`
            // where the scheme is not special, so what is left here is the
            // `/` the path starts with, which the path's state skips.
            self.state = State::Path;
        }
        again
    }

    /// The standard's *path state*.
    fn path(&mut self, c: Option<char>) -> bool {
        let slash = c == Some('/') || (self.url.special() && c == Some('\\'));
        if c.is_none() || slash || matches!(c, Some('?' | '#')) {
            if double_dot(&self.buffer) {
                self.url.shorten();
                if !slash {
                    self.url.push(String::new());
                }
            } else if single_dot(&self.buffer) {
                if !slash {
                    self.url.push(String::new());
                }
            } else {
                if self.url.scheme == "file" && self.url.segments_empty() && drive(&self.buffer) {
                    self.buffer = self.buffer.chars().take(1).chain([':']).collect();
                }
                self.url.push(std::mem::take(&mut self.buffer));
            }
            self.buffer.clear();
            if c == Some('?') {
                self.url.query = Some(String::new());
                self.state = State::Query;
            } else if c == Some('#') {
                self.url.fragment = Some(String::new());
                self.state = State::Fragment;
            }
        } else if let Some(character) = c {
            percent::encode(&mut self.buffer, character, Set::Path);
        }
        false
    }

    /// The standard's *opaque path state*, which reads a path that is not a
    /// list of segments. The path is written in the buffer, which is empty
    /// where this state starts, and is the URL's where it ends.
    fn opaque_path(&mut self, c: Option<char>) -> bool {
        match c {
            Some('?') => {
                self.end_opaque_path();
                self.url.query = Some(String::new());
                self.state = State::Query;
            }
            Some('#') => {
                self.end_opaque_path();
                self.url.fragment = Some(String::new());
                self.state = State::Fragment;
            }
            // A space before a query or a fragment is escaped, so that the
            // path does not end in one.
            Some(' ') if matches!(self.next(), Some('?' | '#')) => {
                self.buffer.push_str("%20");
            }
            Some(character) => percent::encode(&mut self.buffer, character, Set::Control),
            None => self.end_opaque_path(),
        }
        false
    }

    /// The opaque path the buffer holds, made the URL's.
    fn end_opaque_path(&mut self) {
        self.url.path = Path::Opaque(std::mem::take(&mut self.buffer));
    }

    /// The standard's *query state*.
    fn query(&mut self, c: Option<char>) -> bool {
        if matches!(c, None | Some('#')) {
            let set = if self.url.special() {
                Set::SpecialQuery
            } else {
                Set::Query
            };
            let query = self.url.query.get_or_insert_with(String::new);
            for character in self.buffer.chars() {
                percent::encode(query, character, set);
            }
            self.buffer.clear();
            if c == Some('#') {
                self.url.fragment = Some(String::new());
                self.state = State::Fragment;
            }
        } else if let Some(character) = c {
            self.buffer.push(character);
        }
        false
    }

    /// The standard's *fragment state*.
    fn fragment(&mut self, c: Option<char>) -> bool {
        if let Some(character) = c {
            percent::encode(
                self.url.fragment.get_or_insert_with(String::new),
                character,
                Set::Fragment,
            );
        }
        false
    }
}

/// A port written in decimal, at most 65535, however many zeros lead it.
fn port(digits: &str) -> Option<u16> {
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        return Some(0);
    }
    if significant.len() > 5 {
        return None;
    }
    significant.parse().ok()
}

/// Whether `text` is a Windows drive letter: a letter and `:` or `|`.
fn drive(text: &str) -> bool {
    let mut characters = text.chars();
    matches!(
        (characters.next(), characters.next(), characters.next()),
        (Some(letter), Some(':' | '|'), None) if letter.is_ascii_alphabetic()
    )
}

/// Whether `text` is a normalized Windows drive letter: a letter and `:`.
fn normalized_drive(text: &str) -> bool {
    drive(text) && text.ends_with(':')
}

/// Whether `text` starts with a Windows drive letter: one, then the end,
/// `/`, `\`, `?` or `#`.
fn starts_with_drive(text: &[char]) -> bool {
    let start: String = text.iter().take(2).collect();
    drive(&start) && matches!(text.get(2), None | Some('/' | '\\' | '?' | '#'))
}

/// Whether a path's segment is `.` or its escape, in either case.
fn single_dot(segment: &str) -> bool {
    segment == "." || segment.eq_ignore_ascii_case("%2e")
}

/// Whether a path's segment is `..`, a dot or both of them escaped.
fn double_dot(segment: &str) -> bool {
    ["..", ".%2e", "%2e.", "%2e%2e"]
        .iter()
        .any(|dots| segment.eq_ignore_ascii_case(dots))
}

#[cfg(test)]
mod tests;
