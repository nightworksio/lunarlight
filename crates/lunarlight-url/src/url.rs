//! A URL: its text as the URL Standard's serializer writes it, and where
//! each of its parts starts and ends in that text.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::ops::{Bound, RangeBounds};
use std::str::FromStr;

use lunarlight_secret::withheld::without_credentials;
use lunarlight_secret::{REDACTED, Secret};

use crate::error::Error;
use crate::host::Host;
use crate::origin::Origin;
use crate::parse::{self, Path, Record, default_port, is_special};

/// A URL, read as the URL Standard reads one (WHATWG, section 4), as a
/// browser, a Worker's `fetch` and Node's `URL` read it.
///
/// It is held as the text the standard's serializer writes, its `href`,
/// with where each part of it starts and ends, so each part is a slice of
/// that text and [`Url::slice`] takes any run of parts at once.
///
/// A login it holds is given by nothing but a method whose name starts
/// with `expose`: [`Url::slice`] gives no run of parts that holds a
/// username or a password. Its `Debug` and `Display` write the URL as every
/// type that holds one does, by [`without_credentials`]: the login, the
/// whole query, a fragment of parameters and a key in the path as
/// `[REDACTED]`, so it can be logged as it is. A caller that shows a query
/// takes it by [`Url::query`]. A URL that holds a login holds its text as
/// a [`Secret`], so the login is zeroed in memory once no URL holds it.
///
/// ```
/// use lunarlight_url::Url;
///
/// let url = Url::parse("HTTPS://user:pa55@EXAMPLE.com:443/a/../b?q#f").unwrap();
/// assert_eq!(url.expose_href(), "https://user:pa55@example.com/b?q#f");
/// assert_eq!(url.to_string(), "https://[REDACTED]@example.com/b?[REDACTED]");
/// assert_eq!(url.scheme(), "https");
/// assert_eq!(url.host_str(), Some("example.com"));
/// assert_eq!(url.port(), None);
/// assert_eq!(url.path(), "/b");
/// assert_eq!(url.query(), Some("q"));
/// assert_eq!(url.fragment(), Some("f"));
///
/// let joined = url.join("../c?d").unwrap();
/// assert_eq!(joined.to_string(), "https://[REDACTED]@example.com/c?[REDACTED]");
/// ```
#[derive(Clone)]
pub struct Url {
    serialization: Text,
    /// Where the scheme ends: the place of its `:`.
    scheme_end: usize,
    /// Where the username ends, and where the password starts and ends
    /// where there is one.
    username_end: usize,
    after_colon: Option<(usize, usize)>,
    host_start: usize,
    host_end: usize,
    host: Option<HostKind>,
    port: Option<u16>,
    port_end: usize,
    path_start: usize,
    opaque_path: bool,
    /// The places of the `?` and the `#`.
    query_start: Option<usize>,
    fragment_start: Option<usize>,
}

/// A URL's text: held as a [`Secret`] where it holds a login, so that the
/// login is zeroed in memory once no URL holds it, and as a plain `String`
/// where it holds none.
#[derive(Clone)]
enum Text {
    /// A text with no username and no password in it.
    Plain(String),
    /// A text with a username or a password in it.
    Login(Secret<String>),
}

impl Text {
    /// `text`, held as one with a login where `login` says it holds one.
    fn of(text: String, login: bool) -> Self {
        if login {
            Self::Login(Secret::new(text))
        } else {
            Self::Plain(text)
        }
    }

    /// The text, its login among it.
    fn as_str(&self) -> &str {
        match self {
            Self::Plain(text) => text,
            Self::Login(text) => text.expose(),
        }
    }
}

/// What a URL's host is; its text is the URL's own, between its bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostKind {
    Domain,
    Ipv4(Ipv4Addr),
    Ipv6(Ipv6Addr),
    Opaque,
    Empty,
}

/// A place in a URL's text, before or after one of its parts, as the
/// bounds of a run [`Url::slice`] takes. A part that is absent starts and
/// ends where the one before it ends: a URL without a port has its
/// `BeforePort` and `AfterPort` at its host's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Position {
    /// The start of the text.
    BeforeScheme,
    /// The end of the scheme, before its `:`.
    AfterScheme,
    /// The start of the username, after `://`.
    BeforeUsername,
    /// The end of the username.
    AfterUsername,
    /// The start of the password, after its `:`.
    BeforePassword,
    /// The end of the password, before the `@`.
    AfterPassword,
    /// The start of the host, after the `@` of a login.
    BeforeHost,
    /// The end of the host.
    AfterHost,
    /// The start of the port, after its `:`.
    BeforePort,
    /// The end of the port.
    AfterPort,
    /// The start of the path.
    BeforePath,
    /// The end of the path.
    AfterPath,
    /// The start of the query, after its `?`.
    BeforeQuery,
    /// The end of the query.
    AfterQuery,
    /// The start of the fragment, after its `#`.
    BeforeFragment,
    /// The end of the text.
    AfterFragment,
}

/// A URL's username and password, shown by nothing but a method whose name
/// starts with `expose`: its `Debug` and `Display` write `[REDACTED]`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Userinfo<'a> {
    name: &'a str,
    word: Option<&'a str>,
}

impl<'a> Userinfo<'a> {
    /// The username, percent-encoded as the URL writes it.
    #[must_use]
    pub const fn expose_username(&self) -> &'a str {
        self.name
    }

    /// The password, percent-encoded as the URL writes it, where there is
    /// one.
    #[must_use]
    pub const fn expose_password(&self) -> Option<&'a str> {
        self.word
    }

    /// Whether it holds a password.
    #[must_use]
    pub const fn has_password(&self) -> bool {
        self.word.is_some()
    }
}

impl fmt::Debug for Userinfo<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

impl fmt::Display for Userinfo<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

impl Url {
    /// The URL `input` writes, on its own.
    ///
    /// # Errors
    ///
    /// When `input` is no URL: it has no scheme, or its host or port is
    /// none a URL holds.
    pub fn parse(input: &str) -> Result<Self, Error> {
        parse::parse(input, None).map(|record| Self::written(&record))
    }

    /// The URL `input` writes, resolved against this one, as a browser
    /// resolves a link against the page it is on.
    ///
    /// ```
    /// use lunarlight_url::Url;
    ///
    /// let base = Url::parse("https://example.com/a/b?c").unwrap();
    /// assert_eq!(base.join("d").unwrap().expose_href(), "https://example.com/a/d");
    /// assert_eq!(base.join("//other/x").unwrap().expose_href(), "https://other/x");
    /// assert_eq!(base.join("?e").unwrap().expose_href(), "https://example.com/a/b?e");
    /// assert_eq!(base.join("mailto:x").unwrap().expose_href(), "mailto:x");
    /// ```
    ///
    /// # Errors
    ///
    /// When `input` is no URL, even against this one.
    pub fn join(&self, input: &str) -> Result<Self, Error> {
        parse::parse(input, Some(&self.record())).map(|record| Self::written(&record))
    }

    /// The URL's text, its login among it: the standard's `href`. It is
    /// what is sent, and what may hold a credential.
    #[must_use]
    pub fn expose_href(&self) -> &str {
        self.serialization.as_str()
    }

    /// The scheme, in lower case, without its `:`.
    #[must_use]
    pub fn scheme(&self) -> &str {
        self.at(0, self.scheme_end)
    }

    /// Whether the scheme is special: `ftp`, `file`, `http`, `https`, `ws`
    /// or `wss`, whose URLs the standard reads by rules of their own.
    #[must_use]
    pub fn is_special(&self) -> bool {
        is_special(self.scheme())
    }

    /// The username and password, where the URL holds either.
    #[must_use]
    pub fn userinfo(&self) -> Option<Userinfo<'_>> {
        let name = self.at(self.position(Position::BeforeUsername), self.username_end);
        let word = self.after_colon.map(|(start, end)| self.at(start, end));
        (!name.is_empty() || word.is_some()).then_some(Userinfo { name, word })
    }

    /// The host, where the URL has one.
    #[must_use]
    pub fn host(&self) -> Option<Host<&str>> {
        let text = self.at(self.host_start, self.host_end);
        Some(match self.host? {
            HostKind::Domain => Host::Domain(text),
            HostKind::Ipv4(address) => Host::Ipv4(address),
            HostKind::Ipv6(address) => Host::Ipv6(address),
            HostKind::Opaque => Host::Opaque(text),
            HostKind::Empty => Host::Empty,
        })
    }

    /// The host as the URL writes it, an IPv6 address in brackets: the
    /// standard's `hostname`.
    #[must_use]
    pub fn host_str(&self) -> Option<&str> {
        self.host.map(|_| self.at(self.host_start, self.host_end))
    }

    /// The port, where the URL names one other than its scheme's default.
    #[must_use]
    pub const fn port(&self) -> Option<u16> {
        self.port
    }

    /// The port, or the default port of a special scheme where it names
    /// none.
    #[must_use]
    pub fn port_or_known_default(&self) -> Option<u16> {
        self.port.or_else(|| default_port(self.scheme()))
    }

    /// The path, as the URL writes it: the standard's `pathname`.
    #[must_use]
    pub fn path(&self) -> &str {
        self.at(self.path_start, self.position(Position::AfterPath))
    }

    /// Whether the path is opaque, as that of `mailto:x` or `data:,x` is:
    /// it has no segments, and nothing is resolved against the URL but a
    /// fragment.
    #[must_use]
    pub const fn has_opaque_path(&self) -> bool {
        self.opaque_path
    }

    /// The path's segments, parted by `/`, where the path is not opaque.
    #[must_use]
    pub fn path_segments(&self) -> Option<std::str::Split<'_, char>> {
        if self.opaque_path {
            return None;
        }
        Some(self.path().strip_prefix('/').unwrap_or_default().split('/'))
    }

    /// The query, without its `?`, where the URL has one.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        self.query_start.map(|_| {
            self.at(
                self.position(Position::BeforeQuery),
                self.position(Position::AfterQuery),
            )
        })
    }

    /// The fragment, without its `#`, where the URL has one.
    #[must_use]
    pub fn fragment(&self) -> Option<&str> {
        self.fragment_start.map(|_| {
            self.at(
                self.position(Position::BeforeFragment),
                self.serialization.as_str().len(),
            )
        })
    }

    /// The URL's origin (HTML, section 7.1.1, as the URL Standard's
    /// section 4.5 reads it).
    #[must_use]
    pub fn origin(&self) -> Origin {
        Origin::of(self)
    }

    /// The run of the URL's text between two places, or `None` where the
    /// run holds a byte of the username or the password, or ends before it
    /// starts.
    ///
    /// ```
    /// use lunarlight_url::{Position, Url};
    ///
    /// let url = Url::parse("https://user@example.com:8080/a?b#c").unwrap();
    /// assert_eq!(url.slice(Position::BeforeHost..Position::AfterPort), Some("example.com:8080"));
    /// assert_eq!(url.slice(Position::BeforePath..), Some("/a?b#c"));
    /// assert_eq!(url.slice(..Position::AfterScheme), Some("https"));
    /// assert_eq!(url.slice(..Position::BeforeHost), None);
    /// ```
    #[must_use]
    pub fn slice(&self, range: impl RangeBounds<Position>) -> Option<&str> {
        let (start, end) = self.bounds(&range)?;
        let login = (
            self.position(Position::BeforeUsername),
            self.position(Position::AfterPassword),
        );
        let holds = login.0 < login.1 && start < login.1 && end > login.0;
        (!holds).then(|| self.at(start, end))
    }

    /// The run of the URL's text between two places, a login among it, or
    /// `None` where the run ends before it starts.
    #[must_use]
    pub fn expose_slice(&self, range: impl RangeBounds<Position>) -> Option<&str> {
        let (start, end) = self.bounds(&range)?;
        Some(self.at(start, end))
    }

    fn bounds(&self, range: &impl RangeBounds<Position>) -> Option<(usize, usize)> {
        let start = match range.start_bound() {
            Bound::Included(position) | Bound::Excluded(position) => self.position(*position),
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(position) | Bound::Excluded(position) => self.position(*position),
            Bound::Unbounded => self.serialization.as_str().len(),
        };
        (start <= end).then_some((start, end))
    }

    /// Where `position` is in the text.
    fn position(&self, position: Position) -> usize {
        let length = self.serialization.as_str().len();
        let after_path = self.query_start.or(self.fragment_start).unwrap_or(length);
        match position {
            Position::BeforeScheme => 0,
            Position::AfterScheme => self.scheme_end,
            Position::BeforeUsername => {
                let separator = if self.host.is_some() { 3 } else { 1 };
                self.scheme_end
                    .saturating_add(separator)
                    .min(self.username_end)
            }
            Position::AfterUsername => self.username_end,
            Position::BeforePassword => self
                .after_colon
                .map_or(self.username_end, |(start, _)| start),
            Position::AfterPassword => self.after_colon.map_or(self.username_end, |(_, end)| end),
            Position::BeforeHost => self.host_start,
            Position::AfterHost => self.host_end,
            Position::BeforePort => {
                if self.port.is_some() {
                    self.host_end.saturating_add(1)
                } else {
                    self.host_end
                }
            }
            Position::AfterPort => self.port_end,
            Position::BeforePath => self.path_start,
            Position::AfterPath => after_path,
            Position::BeforeQuery => self
                .query_start
                .map_or(after_path, |at| at.saturating_add(1)),
            Position::AfterQuery => match self.query_start {
                Some(_) => self.fragment_start.unwrap_or(length),
                None => after_path,
            },
            Position::BeforeFragment => self
                .fragment_start
                .map_or(length, |at| at.saturating_add(1)),
            Position::AfterFragment => length,
        }
    }

    /// The text from `start` to `end`, which are always the bounds of its
    /// parts.
    fn at(&self, start: usize, end: usize) -> &str {
        self.serialization
            .as_str()
            .get(start..end)
            .unwrap_or_default()
    }

    /// The URL's text as the standard's serializer writes `record`
    /// (section 4.5), with where each part starts and ends.
    fn written(record: &Record) -> Self {
        let mut text = String::new();
        text.push_str(&record.scheme);
        let scheme_end = text.len();
        text.push(':');
        let mut url = Self {
            serialization: Text::Plain(String::new()),
            scheme_end,
            username_end: text.len(),
            after_colon: None,
            host_start: text.len(),
            host_end: text.len(),
            host: None,
            port: None,
            port_end: text.len(),
            path_start: text.len(),
            opaque_path: matches!(record.path, Path::Opaque(_)),
            query_start: None,
            fragment_start: None,
        };
        if let Some(host) = &record.host {
            text.push_str("//");
            text.push_str(&record.username);
            url.username_end = text.len();
            if !record.password.expose().is_empty() {
                text.push(':');
                let start = text.len();
                text.push_str(record.password.expose());
                url.after_colon = Some((start, text.len()));
            }
            if !record.username.is_empty() || !record.password.expose().is_empty() {
                text.push('@');
            }
            url.host_start = text.len();
            text.push_str(&host.to_string());
            url.host_end = text.len();
            url.host = Some(match host {
                Host::Domain(_) => HostKind::Domain,
                Host::Ipv4(address) => HostKind::Ipv4(*address),
                Host::Ipv6(address) => HostKind::Ipv6(*address),
                Host::Opaque(_) => HostKind::Opaque,
                Host::Empty => HostKind::Empty,
            });
            if let Some(port) = record.port {
                text.push(':');
                text.push_str(&port.to_string());
                url.port = Some(port);
            }
            url.port_end = text.len();
        }
        match &record.path {
            Path::Opaque(path) => {
                url.path_start = text.len();
                text.push_str(path);
            }
            Path::Segments(segments) => {
                // A path whose first segment is empty and that has no host
                // would read as a host: `/.` keeps it a path.
                if record.host.is_none()
                    && segments.len() > 1
                    && segments.first().is_some_and(String::is_empty)
                {
                    text.push_str("/.");
                }
                url.path_start = text.len();
                for segment in segments {
                    text.push('/');
                    text.push_str(segment);
                }
            }
        }
        if let Some(query) = &record.query {
            url.query_start = Some(text.len());
            text.push('?');
            text.push_str(query);
        }
        if let Some(fragment) = &record.fragment {
            url.fragment_start = Some(text.len());
            text.push('#');
            text.push_str(fragment);
        }
        let login = !record.username.is_empty() || !record.password.expose().is_empty();
        url.serialization = Text::of(text, login);
        url
    }

    /// The record this URL was written from, to read another against.
    fn record(&self) -> Record {
        let path = if self.opaque_path {
            Path::Opaque(self.path().to_owned())
        } else {
            Path::Segments(match self.path().strip_prefix('/') {
                Some(rest) => rest.split('/').map(str::to_owned).collect(),
                None => Vec::new(),
            })
        };
        let userinfo = self.userinfo();
        Record {
            scheme: self.scheme().to_owned(),
            username: userinfo
                .map(|login| login.expose_username().to_owned())
                .unwrap_or_default(),
            password: Secret::new(
                userinfo
                    .and_then(|login| login.expose_password())
                    .unwrap_or_default(),
            ),
            host: self.host().map(|host| host.to_owned()),
            port: self.port,
            path,
            query: self.query().map(str::to_owned),
            fragment: self.fragment().map(str::to_owned),
        }
    }
}

impl fmt::Display for Url {
    /// The URL's text with every place a credential may stand in written as
    /// `[REDACTED]`: `https://[REDACTED]@example.com/a?[REDACTED]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&without_credentials(self.serialization.as_str()))
    }
}

impl fmt::Debug for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Url(\"{self}\")")
    }
}

impl PartialEq for Url {
    fn eq(&self, other: &Self) -> bool {
        self.serialization.as_str() == other.serialization.as_str()
    }
}

impl Eq for Url {}

impl Hash for Url {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.serialization.as_str().hash(state);
    }
}

impl FromStr for Url {
    type Err = Error;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Self::parse(input)
    }
}

#[cfg(test)]
mod tests;
