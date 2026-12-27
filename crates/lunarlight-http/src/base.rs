//! The URL a credential may be sent below, the origin of any URL, and a
//! URL a service led to, with its origin shown and the rest held.
//!
//! A client that holds a token sends it with every request below the API
//! it was given, so where that API is decides who may read the token. Its
//! URL is `https`, or `http` where the caller allows plain HTTP, and never
//! one with a login in it, which a client would send on as a credential of
//! its own. A base has no fragment, which no server is sent, and no query,
//! which the paths below it could not keep; an endpoint, a URL that is
//! itself asked and not a root of others, may have a query, which is kept
//! as parameters are added to it (RFC 6749, section 3.1).
//!
//! Plain HTTP is read by whoever is on the way, so it is refused unless the
//! caller allows it: to this machine's own loopback address alone, where a
//! native app or a test listens (RFC 8252, section 7.3), or to any host, for
//! a service reached over a network the caller trusts that serves no TLS.
//!
//! The rule is read from the text the caller gave, byte by byte, and the
//! text is kept as written, so every language refuses the same URLs and
//! sends to the same ones. The scheme is written in lower case, as a URL
//! parser writes it back; the host is compared without regard to case.
//!
//! The text is split as RFC 3986 splits a URI, and sent by a client that
//! reads it as the WHATWG URL standard does, as the `url` crate, a browser
//! and a Worker's `fetch` do. The two agree on most URLs and not on all: to
//! WHATWG a `\` in an `http` or `https` URL is a `/`, so it ends the
//! authority, and a tab or a newline anywhere is dropped. So
//! `https://evil.example\@api.example/` has the host `api.example` to RFC
//! 3986 and is sent to `evil.example`. A URL the two read differently
//! where it matters is given no origin and is below no base: what is
//! judged here is where the request goes.

use std::fmt;

use lunarlight_secret::{Secret, SecretText};

use crate::reference::split;

/// The hosts that are this machine's own, as a URL writes them.
const LOOPBACK: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// Where plain `http` may be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Plain {
    /// Nowhere: only `https`.
    #[default]
    Refused,
    /// To this machine's own loopback address alone: `localhost`,
    /// `127.0.0.1` or `[::1]`.
    Loopback,
    /// To any host, as the caller allowed.
    Allowed,
}

/// What is wrong with a text that is no base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Fault {
    /// It holds a byte that is not printable ASCII: a space, a control or a
    /// character of another script, which a URL percent-encodes.
    Character,
    /// Its host is written past ASCII, as `bücher.example` is. Such a host
    /// is not percent-encoded: it is written in its ASCII form, here
    /// `xn--bcher-kva.example`, which `lunarlight_idna::to_ascii` gives. It
    /// is not written so for the caller, so that where a credential goes is
    /// what the caller wrote.
    HostNotAscii,
    /// It is neither `https://` nor `http://`, in lower case.
    Scheme,
    /// It is `http` to a host plain HTTP may not be sent to.
    Plain,
    /// Its authority has a login: a user, and perhaps a password.
    Login,
    /// It has no host, a host that the readers of a URL read differently,
    /// or a port that is not digits or is past 65535.
    Host,
    /// It has a query, where it is a base.
    Query,
    /// It has a fragment.
    Fragment,
}

impl Fault {
    /// The fault's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Character => "character",
            Self::HostNotAscii => "host_not_ascii",
            Self::Scheme => "scheme",
            Self::Plain => "plain",
            Self::Login => "login",
            Self::Host => "host",
            Self::Query => "query",
            Self::Fragment => "fragment",
        }
    }
}

/// What is wrong, as a sentence without its full stop.
impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Character => "the URL holds a character a URL writes encoded",
            Self::HostNotAscii => {
                "the URL has a host past ASCII: write it in its ASCII form (xn--), which lunarlight-idna gives"
            }
            Self::Scheme => "the URL is neither https nor http",
            Self::Plain => "the URL is plain http to a host it may not be sent to",
            Self::Login => "the URL has a login in it",
            Self::Host => {
                "the URL has no host that every reader finds, or a port that is not a number up to 65535"
            }
            Self::Query => "the URL has a query",
            Self::Fragment => "the URL has a fragment",
        })
    }
}

/// Why a text is no base.
///
/// It holds the fault and never the text: a text that is no base may hold a
/// login, and a login is a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseError {
    fault: Fault,
}

impl BaseError {
    /// What is wrong, one of the faults [`Fault`] names.
    #[must_use]
    pub const fn reason(&self) -> Fault {
        self.fault
    }

    /// The fault's kind, in `snake_case`, as [`Fault::kind`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.fault.kind()
    }
}

impl fmt::Display for BaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.fault, f)
    }
}

impl std::error::Error for BaseError {}

/// A URL a credential may be sent below: `https`, or `http` where the
/// caller allows it, with a host, and with no login and no fragment.
///
/// It is kept as written. [`origin`](Self::origin) is the form it is
/// compared in, and [`holds`](Self::holds) says whether another URL is
/// below it, where its credential may go.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Base {
    text: String,
}

impl Base {
    /// `text` as a base: a root other URLs are below, with no query.
    ///
    /// ```
    /// use lunarlight_http::{Base, Plain};
    ///
    /// let base = Base::new("https://Git.Example:443/api/v4", Plain::Refused)?;
    /// assert_eq!(base.origin(), "https://git.example");
    /// assert!(base.holds("https://git.example/api/v4/projects"));
    /// assert!(!base.holds("https://git.example/api/v40"));
    /// assert!(Base::new("http://git.example", Plain::Loopback).is_err());
    /// assert!(Base::new("http://localhost:3000", Plain::Loopback).is_ok());
    /// # Ok::<(), lunarlight_http::BaseError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Where it is no base, as the [`Fault`] says.
    pub fn new(text: &str, plain: Plain) -> Result<Self, BaseError> {
        Self::read(text, plain, false)
    }

    /// `text` as an endpoint: a URL that is itself asked, which may have a
    /// query, kept as parameters are added to it.
    ///
    /// # Errors
    ///
    /// Where it is no endpoint, as the [`Fault`] says: as [`new`](Self::new)
    /// refuses, but for a query.
    pub fn endpoint(text: &str, plain: Plain) -> Result<Self, BaseError> {
        Self::read(text, plain, true)
    }

    fn read(text: &str, plain: Plain, query: bool) -> Result<Self, BaseError> {
        let refused = |fault| Err(BaseError { fault });
        if text.bytes().any(|byte| !byte.is_ascii_graphic()) {
            return refused(if host_past_ascii(text) {
                Fault::HostNotAscii
            } else {
                Fault::Character
            });
        }
        let parts = split(text);
        let secure = match (parts.scheme, parts.authority) {
            (Some("https"), Some(_)) => true,
            (Some("http"), Some(_)) => false,
            _ => return refused(Fault::Scheme),
        };
        if has_login(text) {
            return refused(Fault::Login);
        }
        let Some((_, host, _)) = agreed(text) else {
            return refused(Fault::Host);
        };
        if parts.fragment.is_some() {
            return refused(Fault::Fragment);
        }
        if parts.query.is_some() && !query {
            return refused(Fault::Query);
        }
        let reached = match plain {
            _ if secure => true,
            Plain::Refused => false,
            Plain::Loopback => LOOPBACK
                .iter()
                .any(|loopback| host.eq_ignore_ascii_case(loopback)),
            Plain::Allowed => true,
        };
        if !reached {
            return refused(Fault::Plain);
        }
        Ok(Self {
            text: text.to_owned(),
        })
    }

    /// The URL, as it was written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether it is plain `http`.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.text.starts_with("http:")
    }

    /// Its path, as it was written: empty where it has none.
    #[must_use]
    pub fn path(&self) -> &str {
        split(&self.text).path
    }

    /// Its query, as it was written, where it has one.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        split(&self.text).query
    }

    /// Whether it is an origin alone: a path of at most `/`, and no query.
    #[must_use]
    pub fn is_origin(&self) -> bool {
        matches!(self.path(), "" | "/") && self.query().is_none()
    }

    /// Its origin, in the form origins are compared in, as
    /// [`origin_of`] writes it.
    #[must_use]
    pub fn origin(&self) -> String {
        origin_of(&self.text).unwrap_or_default()
    }

    /// Whether `url` is below it, where its credential may go: of the same
    /// origin, with no login, with a path that is its path, its `/` at the
    /// end left out, and then a `/` and more.
    ///
    /// A URL with a login in it is below no base, as no base has one: a
    /// client sends the login on as a credential of its own, beside the
    /// base's.
    ///
    /// The path is compared as it is written, so it is below only where a
    /// client sends that path: one with a `\`, which a client reads as a
    /// `/`, a byte that is not printable ASCII, among them the tab and the
    /// newline a client drops, or a dot segment, which a client resolves,
    /// is below no base. `/api/v4/../../admin` begins with `/api/v4/` and
    /// is sent as `/admin`.
    #[must_use]
    pub fn holds(&self, url: &str) -> bool {
        let root = self.path().trim_end_matches('/');
        let path = split(url).path;
        origin_of(url).is_some_and(|origin| origin == self.origin())
            && !has_login(url)
            && sent_as_written(path)
            && path
                .strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// Whether `url` has a host with a character past ASCII in it: what is
/// after the last `@` of its authority, as RFC 3986 splits it, and before
/// the first `:` there. A login, a port or a path past ASCII is none.
fn host_past_ascii(url: &str) -> bool {
    split(url).authority.is_some_and(|authority| {
        let after = authority
            .rsplit_once('@')
            .map_or(authority, |(_, after)| after);
        let host = after.split_once(':').map_or(after, |(host, _)| host);
        !host.is_ascii()
    })
}

/// As a URL is shown, without the query an endpoint may have: a token may be
/// written there. `Display` writes it whole, for a URL below it is made so.
impl fmt::Debug for Base {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = SecretText::plain(self.text.as_str()).without_credentials();
        f.debug_tuple("Base").field(&shown).finish()
    }
}

impl fmt::Display for Base {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// The origin of `url`, its scheme, host and port as a browser compares
/// them, where it is an `http` or `https` URL with a host that every reader
/// of it finds: the scheme and the host in lower case, any login left out,
/// and the port only where it is not the scheme's own, without the zeros
/// it began with.
///
/// Nothing else is changed: a host is not decoded, mapped to its ASCII form
/// or read as an address, so two spellings of one address are two origins,
/// and a caller compares origins that one writer wrote.
///
/// A URL whose host a client could read as another has none: one with a
/// `\`, a byte that is not printable ASCII before its path, a host written
/// as a name with a `%`, `<`, `>`, `[`, `]`, `^` or `|` in it, or an
/// address in brackets with more than hexadecimal digits, `:` and `.`. It
/// is split as RFC 3986 splits a URI, and a client reads it as the WHATWG
/// URL standard does, where a `\` ends the authority as a `/` does: so
/// `https://evil.example\@blobs.example/` is sent to `evil.example`, and
/// is given no origin rather than that of `blobs.example`. A login, kept
/// apart from the host by its last `@` in both readings, is left out.
///
/// ```
/// use lunarlight_http::base::origin_of;
///
/// let origin = origin_of("HTTPS://user@Blobs.Example:443/x?y");
/// assert_eq!(origin.as_deref(), Some("https://blobs.example"));
/// assert_eq!(origin_of("http://h.example:8080/").as_deref(), Some("http://h.example:8080"));
/// assert_eq!(origin_of("https://evil.example\\@blobs.example/"), None);
/// assert_eq!(origin_of("ftp://h.example/"), None);
/// assert_eq!(origin_of("/relative"), None);
/// ```
#[must_use]
pub fn origin_of(url: &str) -> Option<String> {
    let (scheme, host, port) = agreed(url)?;
    let own = if scheme == "https" { 443 } else { 80 };
    let host = host.to_ascii_lowercase();
    Some(match port {
        Some(port) if port != own => format!("{scheme}://{host}:{port}"),
        _ => format!("{scheme}://{host}"),
    })
}

/// The GraphQL endpoint beside the REST API at `base`: the base with the
/// segment `version` its path ends in taken off, where it ends in that
/// segment, and `graphql` below what is left.
///
/// A service that answers both kinds of request puts its GraphQL endpoint
/// where its REST API's version would be: a server whose REST API is at
/// `https://git.example/api/v4` answers GraphQL at
/// `https://git.example/api/graphql`, and one whose REST API is the root
/// of a host, `https://api.example`, at `https://api.example/graphql`. The
/// caller names the version its service's REST API is under, as only it
/// knows the service: a base whose path ends in another segment keeps it.
///
/// A `/` at the end of the path is read past, the version is compared as
/// a path is, case and all, and only in the path, so a host named as the
/// version is no version; a query or a fragment, which a base has none of,
/// is left out. The rest is kept as written.
///
/// ```
/// use lunarlight_http::base::graphql_endpoint;
///
/// assert_eq!(
///     graphql_endpoint("https://git.example/api/v4/", "v4"),
///     "https://git.example/api/graphql"
/// );
/// assert_eq!(graphql_endpoint("https://api.example", "v3"), "https://api.example/graphql");
/// assert_eq!(
///     graphql_endpoint("https://git.example/api/v3", "v4"),
///     "https://git.example/api/v3/graphql"
/// );
/// ```
#[must_use]
pub fn graphql_endpoint(base: &str, version: &str) -> String {
    let end = base.find(['?', '#']).unwrap_or(base.len());
    let text = base.get(..end).unwrap_or(base);
    // What RFC 3986 splits as the path is all of the text after its
    // authority, as nothing follows it here.
    let path = split(text).path;
    let before = text.strip_suffix(path).unwrap_or(text);
    let path = path.trim_end_matches('/');
    let root = path
        .strip_suffix(version)
        .and_then(|rest| rest.strip_suffix('/'))
        .unwrap_or(path);
    format!("{before}{root}/graphql")
}

/// A URL a service led to, such as a redirect's or one it handed out: its
/// origin shown, so that an error says where it led, and the rest held as
/// a secret, because a service signs the URLs it hands out and a signature
/// in a query is a credential. The secret is named `name`, so that a caller
/// that refuses a secret with no name to say what it is takes each page a
/// listing follows as it takes the first: [`LED`] where the caller has no
/// word of its own for what led there.
///
/// The origin is shown where `url` begins with it as [`origin_of`] writes
/// it, as a URL parser writes a URL back. Anything else is held whole: a
/// URL with a login in it, one written with an upper-case scheme or host,
/// and one that is not `http` or `https`.
///
/// ```
/// use lunarlight_http::base::{LED, led};
///
/// let shown = led("https://blobs.example/a?sig=s3cr3t", LED);
/// assert_eq!(
///     shown.redacted(),
///     "https://blobs.example[REDACTED:a URL the service led to]"
/// );
/// assert_eq!(shown.expose().as_str(), "https://blobs.example/a?sig=s3cr3t");
/// assert_eq!(
///     led("data:text/plain,x", "a URL the registry led to").redacted(),
///     "[REDACTED:a URL the registry led to]"
/// );
/// ```
#[must_use]
pub fn led(url: &str, name: &str) -> SecretText {
    shown(url, |rest| Secret::named(name, rest))
}

/// `url`, a URL written from the secret `source`, shown as [`led`] shows
/// one, with what is held bound to the hosts `source` is bound to.
///
/// A URL that is itself a credential, as an incoming webhook's is, is held
/// as one secret, and is shown by its origin where a request is written
/// from it. What is held of it stays bound as the secret was, so a request
/// to the URL is held to those hosts, and so is one to a URL made from it,
/// such as the same webhook with a path or a query added.
///
/// ```
/// use lunarlight_http::base::{LED, led_from};
/// use lunarlight_secret::Secret;
///
/// let hook: Secret<String> = Secret::named("HOOK_URL", "https://hooks.example/T/s3cr3t");
/// let hook = hook.only_to(["hooks.example"])?;
/// let shown = led_from(&hook, hook.expose(), LED);
/// assert_eq!(
///     shown.redacted(),
///     "https://hooks.example[REDACTED:a URL the service led to]"
/// );
/// assert_eq!(shown.bound().as_ref(), hook.bound());
/// # Ok::<(), lunarlight_secret::BoundError>(())
/// ```
#[must_use]
pub fn led_from(source: &Secret<String>, url: &str, name: &str) -> SecretText {
    shown(url, |rest| {
        let held: Secret<String> = Secret::named(name, rest);
        match source.bound() {
            Some(bound) => held.bound_to(bound.clone()),
            None => held,
        }
    })
}

/// `url` shown by its origin, where it begins with it as [`origin_of`]
/// writes it, with the rest as `held` holds it, or all of it held.
fn shown(url: &str, held: impl Fn(&str) -> Secret<String>) -> SecretText {
    let shown = origin_of(url).and_then(|origin| {
        let rest = url.strip_prefix(&origin)?;
        Some(SecretText::plain(origin).and_secret(held(rest)))
    });
    shown.unwrap_or_else(|| SecretText::secret(held(url)))
}

/// What the secret part of a URL a service led to is named where the
/// caller has no word of its own for it, as [`led`] takes a name.
pub const LED: &str = "a URL the service led to";

/// Whether a reader of `url` finds a login in it: a user, and perhaps a
/// password, before an `@` in its authority. A client sends a login on as
/// a credential of its own, beside any it was given, so a URL a service
/// led to that carries one is followed by none, and a URL a credential may
/// be sent to has none.
///
/// It is read as RFC 3986 splits it and as the WHATWG URL standard reads
/// it, as a client does, and a login either finds is one. The two differ:
/// to WHATWG a `\` in an `http` or `https` URL ends the authority, any run
/// of `/` and `\` after the scheme opens it, so `https:u@h/` has the login
/// `u`, and a tab or a newline anywhere is dropped. A reference with no
/// scheme is taken to be read against an `http` or `https` URL, where `//`
/// or `\\` opens an authority. An empty login, as in `https://@h/`, is one
/// all the same.
///
/// ```
/// use lunarlight_http::base::has_login;
///
/// assert!(has_login("https://user:pass@registry.example/v2/"));
/// assert!(has_login("https:user@registry.example/v2/"));
/// assert!(has_login("\\\\user@registry.example/v2/"));
/// assert!(!has_login("https://registry.example/v2/@me"));
/// assert!(!has_login("mailto:user@mail.example"));
/// ```
#[must_use]
pub fn has_login(url: &str) -> bool {
    let split_login = split(url)
        .authority
        .is_some_and(|authority| authority.contains('@'));
    split_login || web_authority(url).is_some_and(|authority| authority.contains('@'))
}

/// `url` with its login left out, as [`has_login`] finds one, and as it is
/// where it has none: a URL that is read again, as a base links are read
/// against, keeps no credential it was written with.
///
/// Nothing where a login cannot be left out so that every reader finds the
/// one host after: where the authority is not printable ASCII, holds a `\`
/// or is not opened by `//` in both readings, so RFC 3986 and WHATWG's URL
/// standard would each end it elsewhere. Nothing else of the URL is
/// changed.
///
/// ```
/// use lunarlight_http::base::without_login;
///
/// assert_eq!(
///     without_login("https://reader:pass@feeds.example/a.xml").as_deref(),
///     Some("https://feeds.example/a.xml")
/// );
/// assert_eq!(
///     without_login("https://feeds.example/a.xml").as_deref(),
///     Some("https://feeds.example/a.xml")
/// );
/// assert_eq!(without_login("https:reader@feeds.example/a.xml"), None);
/// ```
#[must_use]
pub fn without_login(url: &str) -> Option<String> {
    if !has_login(url) {
        return Some(url.to_owned());
    }
    let parts = split(url);
    let authority = parts.authority?;
    if !authority
        .bytes()
        .all(|byte| byte.is_ascii_graphic() && byte != b'\\')
    {
        return None;
    }
    let (_, host) = authority.rsplit_once('@')?;
    // The authority follows the scheme and its `:`, where there is one,
    // and the `//`: each shorter than the URL, so no sum passes its length.
    let opening = parts
        .scheme
        .map_or(0, |scheme| scheme.len().saturating_add(1));
    let at = opening.saturating_add(2);
    let before = url.get(..at)?;
    let after = url.get(at.checked_add(authority.len())?..)?;
    let without = format!("{before}{host}{after}");
    (!has_login(&without)).then_some(without)
}

/// The schemes the WHATWG URL standard calls special, but `file`, whose
/// authority holds no login: after one, any run of `/` and `\` opens the
/// authority, and a `\` ends it as a `/` does.
const SPECIAL: [&str; 5] = ["http", "https", "ws", "wss", "ftp"];

/// The authority a WHATWG reader of `url` finds in it, where it finds one,
/// with a reference that names no scheme read against a special one.
///
/// The reader drops the space and the controls at either end and every tab
/// and newline before it reads. A special scheme is followed by its
/// authority after any run of `/` and `\`, none among them, and the
/// authority ends at a `/`, `\`, `?` or `#`; a reference with no scheme
/// opens one with two of `/` and `\`; any other scheme opens one with
/// `//`, and ends it at a `/`, `?` or `#`.
fn web_authority(url: &str) -> Option<String> {
    let text: String = url
        .trim_matches(|character: char| character <= ' ')
        .chars()
        .filter(|character| !matches!(character, '\t' | '\n' | '\r'))
        .collect();
    let scheme = text.split_once(':').filter(|(scheme, _)| {
        let mut bytes = scheme.bytes();
        bytes
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
    });
    let (special, rest) = match scheme {
        Some((scheme, rest)) => (
            SPECIAL
                .iter()
                .any(|special| scheme.eq_ignore_ascii_case(special)),
            rest,
        ),
        None => (true, text.as_str()),
    };
    let after = if special {
        let after = rest.trim_start_matches(['/', '\\']);
        let slashes = rest.len().saturating_sub(after.len());
        if scheme.is_none() && slashes < 2 {
            return None;
        }
        after
    } else {
        rest.strip_prefix("//")?
    };
    let end = if special {
        after.find(['/', '\\', '?', '#'])
    } else {
        after.find(['/', '?', '#'])
    };
    let authority = after.get(..end.unwrap_or(after.len()))?;
    Some(authority.to_owned())
}

/// The bytes of a host written as a name that RFC 3986 leaves in the host
/// and WHATWG's URL standard reads otherwise: `%`, which it decodes, and
/// `<`, `>`, `[`, `]`, `^` and `|`, for which it refuses the URL. They are
/// the code points it forbids in a domain, less those that end a host
/// here before they can be in one (`#`, `/`, `:`, `?`, `@`), the `\` that
/// ends the authority to WHATWG alone, and those that are not printable.
const READ_OTHERWISE: &[u8] = b"%<>[]^|";

/// The scheme in lower case, the host as written and the port of `url`,
/// where it is an `http` or `https` URL whose host every reader finds.
///
/// It is split as RFC 3986 splits it, and the host is the one a WHATWG
/// reader finds only where nothing before the path is read differently by
/// it. To WHATWG a `\` ends the authority as a `/` does, so a login
/// before it is a host; a tab or a newline is dropped, and a byte that is
/// not printable ASCII is mapped or encoded; and a host written as a name
/// is decoded, or refused for a byte no domain holds. So the authority is
/// printable ASCII with no `\`, the host after its last `@`, where both
/// readers find it, holds none of [`READ_OTHERWISE`], and an address in
/// brackets holds hexadecimal digits, `:` and `.` alone.
///
/// A login is kept apart from the host by its last `@` in both readings,
/// so it is allowed here; a caller that must not send one, as a [`Base`]
/// must not, refuses it on its own.
pub(crate) fn agreed(url: &str) -> Option<(&'static str, &str, Option<u16>)> {
    let parts = split(url);
    let written = parts.scheme?;
    let scheme = ["https", "http"]
        .into_iter()
        .find(|scheme| written.eq_ignore_ascii_case(scheme))?;
    let authority = parts.authority?;
    if !authority
        .bytes()
        .all(|byte| byte.is_ascii_graphic() && byte != b'\\')
    {
        return None;
    }
    let after = authority
        .rsplit_once('@')
        .map_or(authority, |(_, after)| after);
    let (host, port) = host_and_port(after).ok()?;
    // A host that begins with `[` ends at the first `]`, so it is one in
    // brackets with no `]` inside them.
    let found = match bracketed(host) {
        Some(address) => address
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || matches!(byte, b':' | b'.')),
        None => !host.bytes().any(|byte| READ_OTHERWISE.contains(&byte)),
    };
    found.then_some((scheme, host, port))
}

/// Whether a client sends `path` as it is written: it holds only printable
/// ASCII, no `\` and no dot segment.
///
/// A WHATWG reader of an `http` or `https` URL reads a `\` as a `/`, drops
/// a tab or a newline, and resolves a segment of `.` or `..`, each dot
/// written as itself or as `%2e`; it encodes what else is not printable
/// ASCII, which changes no segment, and this rule refuses it all the same,
/// as a base refuses it.
fn sent_as_written(path: &str) -> bool {
    path.bytes()
        .all(|byte| byte.is_ascii_graphic() && byte != b'\\')
        && !path.split('/').any(|segment| {
            let dots = segment.to_ascii_lowercase().replace("%2e", ".");
            matches!(dots.as_str(), "." | "..")
        })
}

/// The digits of the largest port, 65535, zeros before it left out.
const MOST_PORT_DIGITS: usize = 5;

/// The host of `authority`, a URL's host and port, and the port where it
/// names one: one reading of an authority for every component that dials
/// or matches a host, so that none of them reaches one place and judges
/// another.
///
/// The host is all before the first `:`, or an address in brackets, kept
/// with its brackets, to the first `]`, where a `:` or nothing follows. A
/// port is decimal digits, any zeros before it among them, and no more
/// than 65535: a port is 16 bits on the wire, and a parser that reads a
/// larger number as one wraps it or refuses it, each its own way, so the
/// digits are counted before any is read as a number and a long run of
/// them is refused without overflow. An empty port, which the readers of
/// a URL each read their own way, is none. A login, a path and anything
/// else of a URL are the caller's to take off first, and whether the host
/// is a name or an address is the caller's to read.
///
/// ```
/// use lunarlight_http::base::{AuthorityError, host_and_port};
///
/// assert_eq!(host_and_port("api.example:8443"), Ok(("api.example", Some(8443))));
/// assert_eq!(host_and_port("[::1]"), Ok(("[::1]", None)));
/// assert_eq!(host_and_port("a:b:80"), Err(AuthorityError::Port));
/// assert_eq!(host_and_port("api.example:"), Err(AuthorityError::Port));
/// assert_eq!(host_and_port(":443"), Err(AuthorityError::Host));
/// ```
///
/// # Errors
///
/// [`AuthorityError::Host`] where there is no host or the brackets of an
/// address are not closed, and [`AuthorityError::Port`] where what follows
/// the host is no `:` and a port.
pub fn host_and_port(authority: &str) -> Result<(&str, Option<u16>), AuthorityError> {
    let (host, port) = if authority.starts_with('[') {
        let end = authority
            .find(']')
            .and_then(|at| at.checked_add(1))
            .ok_or(AuthorityError::Host)?;
        let (host, after) = authority.split_at(end);
        let port = match after {
            "" => None,
            after => Some(after.strip_prefix(':').ok_or(AuthorityError::Port)?),
        };
        (host, port)
    } else {
        match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        }
    };
    if host.is_empty() || host == "[]" {
        return Err(AuthorityError::Host);
    }
    let Some(digits) = port else {
        return Ok((host, None));
    };
    let significant = digits.trim_start_matches('0');
    if digits.is_empty()
        || !digits.bytes().all(|byte| byte.is_ascii_digit())
        || significant.len() > MOST_PORT_DIGITS
    {
        return Err(AuthorityError::Port);
    }
    match significant {
        "" => Ok((host, Some(0))),
        significant => significant
            .parse()
            .map(|port| (host, Some(port)))
            .map_err(|_| AuthorityError::Port),
    }
}

/// The address `host` holds in brackets, as a URL writes an IPv6 address
/// (RFC 3986, section 3.2.2), or nothing where it is not written in them:
/// one reading of the brackets, for every component that takes a host
/// [`host_and_port`] read, or one written apart, and reads the address in
/// it. What is in the brackets is not read: whether it is an address is
/// the caller's to say.
///
/// ```
/// use lunarlight_http::base::bracketed;
///
/// assert_eq!(bracketed("[::1]"), Some("::1"));
/// assert_eq!(bracketed("::1"), None);
/// assert_eq!(bracketed("[::1"), None);
/// assert_eq!(bracketed("api.example"), None);
/// ```
#[must_use]
pub fn bracketed(host: &str) -> Option<&str> {
    host.strip_prefix('[')?.strip_suffix(']')
}

/// `host` without the brackets an IPv6 address is written in, as
/// [`bracketed`] reads them, and as it is where it has none: what a dial or
/// an address's reader is handed.
///
/// ```
/// use lunarlight_http::base::unbracketed;
///
/// assert_eq!(unbracketed("[::1]"), "::1");
/// assert_eq!(unbracketed("api.example"), "api.example");
/// ```
#[must_use]
pub fn unbracketed(host: &str) -> &str {
    bracketed(host).unwrap_or(host)
}

/// Why an authority's host and port cannot be read, as [`host_and_port`]
/// reads them.
///
/// It says which part is wrong and never what it holds: an authority may
/// have been taken from a URL that carries a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AuthorityError {
    /// There is no host, or the brackets of an address are not closed.
    Host,
    /// What follows the host is not a `:` and decimal digits that name a
    /// port of at most 65535.
    Port,
}

impl AuthorityError {
    /// The kind of the error, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::Port => "port",
        }
    }
}

impl fmt::Display for AuthorityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Host => "the authority has no host that can be read",
            Self::Port => "the authority has a port that is not a number up to 65535",
        })
    }
}

impl std::error::Error for AuthorityError {}

#[cfg(test)]
mod tests;
