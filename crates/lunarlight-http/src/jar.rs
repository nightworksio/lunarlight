//! A cookie jar: the cookies responses set, kept within bounds and offered
//! back to the requests they belong to.
//!
//! RFC 6265 scopes a cookie to a host and leaves its port out, so a store
//! that follows it hands a session that one service set to every other
//! service on the same address. Where many services run behind one host,
//! each on a port of its own, that is a live credential handed to code
//! the session was never meant for, on every request. So a [`Jar`] keeps
//! cookies by [`Scope::Origin`] unless asked otherwise: each held to the
//! scheme, host and port that set it, and sent back to that origin alone.
//! It is narrower than the RFC on purpose, and the cost of being wrong in
//! that direction is a login made again. [`Scope::Host`] keeps them as the
//! RFC does, for a client that talks to a site which shares its cookies
//! across its hosts.
//!
//! Either way a cookie is checked as RFC 6265bis checks one before it is
//! kept (section 5.7): a `Secure` cookie set over plain `http`, a `Domain`
//! the host is not within, a public suffix, `SameSite=None` without
//! `Secure`, a `__Secure-` or `__Host-` name without what it promises,
//! and a control character are each refused. In origin scope a `Domain`
//! the host is within widens nothing: the cookie is held to its origin.
//!
//! Which names are public suffixes is the Public Suffix List's to say. A
//! jar knows only that a name of one label is one until it is handed the
//! list's rules ([`Jar::public_suffixes`]), or takes the list the `psl`
//! feature carries (`Jar::public_suffix_list`). In host scope, without
//! them, a `Domain` of `co.uk` set from `evil.co.uk` is kept and sent to
//! every site under `co.uk`; a client that keeps cookies by host takes the
//! list.
//!
//! A cookie lives as its `Max-Age`, or else its `Expires`, says, read on a
//! [`Clock`] and never past 400 days; one with neither lives as long as the
//! jar. Every value is a [`Secret`], because a cookie is a session more
//! often than not, and nothing the jar says shows a name or a value.

use std::fmt;
use std::num::NonZeroUsize;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_idna::host::is_number;
use lunarlight_secret::{Secret, SecretText};

use self::suffixes::Suffixes;
use crate::base::{agreed, origin_of};
use crate::cookie::{MOST_BYTES, MOST_MAX_AGE, SameSite, SetCookie, is_control};
use crate::reference::split;
use crate::response::Response;
use crate::shared::Shared;

/// How many cookies one origin, or one domain in host scope, may hold
/// unless the caller says otherwise: RFC 6265 asks a user agent to hold at
/// least 50 (section 6.1).
pub const PER_KEY: NonZeroUsize = match NonZeroUsize::new(50) {
    Some(most) => most,
    None => NonZeroUsize::MIN,
};

/// How many cookies a jar may hold in all unless the caller says otherwise:
/// RFC 6265 asks a user agent to hold at least 3000 (section 6.1).
pub const TOTAL: NonZeroUsize = match NonZeroUsize::new(3000) {
    Some(most) => most,
    None => NonZeroUsize::MIN,
};

/// Which requests a cookie is sent with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Scope {
    /// Those to the scheme, host and port that set it, and no other. A
    /// `Domain` widens nothing, and a `Path` narrows as it says.
    #[default]
    Origin,
    /// Those RFC 6265 sends it with: to the host that set it on any port and
    /// over either scheme, or, where its `Domain` names one, to that domain
    /// and every host under it, below its `Path`, and over `https` alone
    /// where it is `Secure`.
    Host,
}

impl Scope {
    /// The scope's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Origin => "origin",
            Self::Host => "host",
        }
    }
}

/// The cookies responses set, kept for the requests they belong to, as its
/// [`Scope`] says.
///
/// It holds at most so many cookies for one origin, or one domain in host
/// scope, and so many in all: RFC 6265's minimums by default, 50 and 3000
/// (section 6.1). Past either, the expired go first and then the one sent
/// or set longest ago. Each method takes `&self`, so one jar is shared by
/// every request a client sends.
///
/// Its `Debug` says how it keeps cookies and how many it holds, and shows
/// no name and no value.
pub struct Jar<C> {
    clock: C,
    scope: Scope,
    per_key: NonZeroUsize,
    total: NonZeroUsize,
    suffixes: Suffixes,
    held: Shared<Held>,
}

/// The cookies held, and a count that orders what happens to them.
#[derive(Default)]
struct Held {
    cookies: Vec<Kept>,
    /// Counts each cookie set and each header written: when a cookie was
    /// made and last used, told apart where a clock that stands still
    /// would not.
    tick: u64,
}

/// One cookie held.
struct Kept {
    /// What its limit is counted by: its origin, or its domain in host scope.
    key: String,
    name: String,
    value: Secret<String>,
    /// The host that set it, or the domain its `Domain` named; lower case.
    domain: String,
    /// Whether it goes to `domain` alone, and to no host under it.
    host_only: bool,
    path: String,
    secure: bool,
    expires: Option<Timestamp>,
    created: u64,
    used: u64,
}

impl<C> fmt::Debug for Jar<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jar")
            .field("scope", &self.scope)
            .field("per_key", &self.per_key)
            .field("total", &self.total)
            .field("suffixes", &self.suffixes.len())
            .field("held", &self.held.lock().cookies.len())
            .finish_non_exhaustive()
    }
}

/// Where a request goes, as a cookie is matched against it.
struct Place {
    origin: String,
    host: String,
    path: String,
    secure: bool,
}

impl Place {
    /// The place of `url`, where it is an `http` or `https` URL with a
    /// host that every reader of it finds: its origin, its host in lower
    /// case, its path (`/` where it has none), and whether it is `https`.
    fn of(url: &str) -> Option<Self> {
        let origin = origin_of(url)?;
        let (scheme, host, _) = agreed(url)?;
        let path = split(url).path;
        let path = if path.is_empty() { "/" } else { path };
        Some(Self {
            secure: scheme == "https",
            origin,
            host: host.to_ascii_lowercase(),
            path: path.to_owned(),
        })
    }
}

impl<C: Clock> Jar<C> {
    /// An empty jar that keeps cookies by origin, reads the time from
    /// `clock`, holds [`PER_KEY`] and [`TOTAL`] cookies, and names no
    /// public suffix beyond a domain of one label.
    #[must_use]
    pub fn new(clock: C) -> Self {
        Self {
            clock,
            scope: Scope::Origin,
            per_key: PER_KEY,
            total: TOTAL,
            suffixes: Suffixes::default(),
            held: Shared::default(),
        }
    }

    /// The same, keeping cookies as `scope` says.
    #[must_use]
    pub fn scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }

    /// The same, holding at most `per_key` cookies for one origin, or one
    /// domain in host scope, and `total` in all.
    #[must_use]
    pub fn limits(mut self, per_key: NonZeroUsize, total: NonZeroUsize) -> Self {
        self.per_key = per_key;
        self.total = total;
        self
    }

    /// The same, refusing a `Domain` that `rules` make a public suffix,
    /// such as `co.uk`, unless it is the host itself, beside a domain of
    /// one label, which is always one. The rules are added to those it
    /// holds.
    ///
    /// A cookie for a public suffix would go to every site under it, so RFC
    /// 6265bis refuses one (section 5.7). Which names are public is the
    /// Public Suffix List's to say, and it changes, so the caller may hand
    /// over the list it keeps, a line to a rule, as the list's own file
    /// writes them: a name, a `*.` wildcard of every name of one label under
    /// one, or a `!` exception to a wildcard, read up to the first white
    /// space, with comments (`//`) and blank lines skipped and a name in
    /// Unicode matched by its A-label. In origin scope a `Domain` widens
    /// nothing, and the list only refuses what it names.
    #[must_use]
    pub fn public_suffixes<I, S>(mut self, rules: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for rule in rules {
            self.suffixes.add(rule.as_ref());
        }
        self
    }

    /// The same, refusing a `Domain` that the Public Suffix List the crate
    /// carries makes a public suffix, as
    /// [`public_suffixes`](Self::public_suffixes) reads its rules: for a
    /// client that keeps cookies by host and keeps no list of its own.
    ///
    /// The list is the one of the day [`public_suffix_list`] was taken on,
    /// newer with each release of the crate; a caller that needs a newer one
    /// hands it to [`public_suffixes`](Self::public_suffixes) instead.
    #[cfg(feature = "psl")]
    #[must_use]
    pub fn public_suffix_list(self) -> Self {
        self.public_suffixes(public_suffix_list())
    }

    /// How it keeps cookies.
    #[must_use]
    pub const fn kept_by(&self) -> Scope {
        self.scope
    }

    /// Every cookie `response` sets, as [`Response::cookies`] reads them,
    /// kept for `url`, the URL the request that it answered was sent to;
    /// each refused, with why, in the order they were sent.
    pub fn store(&self, url: &str, response: &Response) -> Vec<JarError> {
        response
            .cookies()
            .into_iter()
            .filter_map(|cookie| self.set(url, &cookie).err())
            .collect()
    }

    /// `cookie` kept, as the answer to a request sent to `url` set it.
    ///
    /// It takes the place of one of the same name, domain and path, and
    /// keeps when that one was made. One that has expired by then, as a
    /// `Max-Age` of 0 has, takes the one it names away and is not kept.
    ///
    /// # Errors
    ///
    /// [`JarError`], of the kind that says why RFC 6265bis would not keep
    /// it (section 5.7), where it is not kept; nothing held changes then.
    pub fn set(&self, url: &str, cookie: &SetCookie) -> Result<(), JarError> {
        let place = Place::of(url).ok_or(JarError(JarKind::Url))?;
        let now = self.clock.now();
        let name = cookie.name();
        let value = cookie.value().expose();
        let path = path_of(&place, cookie);
        // A cookie holds no control character as it is read or made, so
        // only the path the URL gives one without a `Path` can.
        if path.bytes().any(is_control) {
            return Err(JarError(JarKind::Character));
        }
        if name.len().saturating_add(value.len()) > MOST_BYTES {
            return Err(JarError(JarKind::TooLong));
        }
        let named = cookie.domain_named();
        let (key, domain, host_only) = self.held_under(&place, named)?;
        let secure = cookie.is_secure();
        if secure && !place.secure {
            return Err(JarError(JarKind::Secure));
        }
        let mut held = self.held.lock();
        held.prune(now);
        // Plain `http` may not set a cookie that would stand beside a
        // `Secure` one where that one goes (RFC 6265bis, section 5.7, step
        // 16). In origin scope the two never go to the same place.
        let shadows = self.scope == Scope::Host
            && !secure
            && !place.secure
            && held.cookies.iter().any(|old| {
                old.secure
                    && old.name == name
                    && (domains_match(&old.domain, &domain) || domains_match(&domain, &old.domain))
                    && paths_match(&path, &old.path)
            });
        if shadows {
            return Err(JarError(JarKind::Overwrite));
        }
        if cookie.same_site_named() == Some(SameSite::None) && !secure {
            return Err(JarError(JarKind::SameSite));
        }
        let lowered = name.to_ascii_lowercase();
        let prefixed = (lowered.starts_with("__secure-") && !secure)
            || (lowered.starts_with("__host-")
                && !(secure && named.is_none() && cookie.path_named() == Some("/")));
        if prefixed {
            return Err(JarError(JarKind::Prefix));
        }
        let expires = expiry(cookie, now);
        let same = held
            .cookies
            .iter()
            .position(|old| old.is(&key, name, &domain, host_only, &path));
        held.tick = held.tick.saturating_add(1);
        let tick = held.tick;
        let created = same.map_or(tick, |at| held.cookies.remove(at).created);
        if expires.is_some_and(|at| at <= now) {
            return Ok(());
        }
        held.cookies.push(Kept {
            key: key.clone(),
            name: name.to_owned(),
            value: cookie.value().clone(),
            domain,
            host_only,
            path,
            secure,
            expires,
            created,
            used: tick,
        });
        held.evict(&key, self.per_key.get(), self.total.get());
        Ok(())
    }

    /// The `Cookie` header a request to `url` carries: every cookie it holds
    /// for it, those of the longest path first and of a path as long the
    /// one made first first (RFC 6265bis, section 5.8.3), each value held
    /// as a secret. Nothing where it holds none, or `url` is no `http` or
    /// `https` URL with a host.
    ///
    /// A client is no browser, and every request it sends is its own, as a
    /// page's request to its own site is: so `SameSite` holds nothing back,
    /// and `HttpOnly` neither, since the jar is no page's script.
    pub fn header(&self, url: &str) -> Option<SecretText> {
        let place = Place::of(url)?;
        let now = self.clock.now();
        let mut held = self.held.lock();
        held.prune(now);
        held.tick = held.tick.saturating_add(1);
        let tick = held.tick;
        let mut sent: Vec<&mut Kept> = held
            .cookies
            .iter_mut()
            .filter(|kept| self.goes(kept, &place))
            .collect();
        if sent.is_empty() {
            return None;
        }
        sent.sort_by(|one, other| {
            other
                .path
                .len()
                .cmp(&one.path.len())
                .then(one.created.cmp(&other.created))
        });
        let mut header = SecretText::plain("");
        for (at, kept) in sent.into_iter().enumerate() {
            kept.used = tick;
            let before = if at == 0 { "" } else { "; " };
            header = header
                .and(format!("{before}{}=", kept.name))
                .and_secret(kept.value.clone());
        }
        Some(header)
    }

    /// How many cookies it holds that have not expired.
    #[must_use]
    pub fn len(&self) -> usize {
        let mut held = self.held.lock();
        held.prune(self.clock.now());
        held.cookies.len()
    }

    /// Whether it holds no cookie that has not expired.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every cookie let go, as at the end of a session.
    pub fn clear(&self) {
        self.held.lock().cookies.clear();
    }

    /// The cookie of `cookie`'s name, domain and path that an answer to a
    /// request sent to `url` set, let go, where the jar holds it: a
    /// session's id, which a session signed in to again lets go of.
    ///
    /// None of the rules [`set`](Self::set) keeps a cookie by is asked, as
    /// a `Max-Age` of 0 would ask them: they guard what is kept, and one
    /// would keep a plain cookie set over `http` beside a `Secure` one of
    /// its name, which is a session's id all the same.
    pub(crate) fn let_go(&self, url: &str, cookie: &SetCookie) {
        let Some(place) = Place::of(url) else {
            return;
        };
        let Ok((key, domain, host_only)) = self.held_under(&place, cookie.domain_named()) else {
            return;
        };
        let path = path_of(&place, cookie);
        let name = cookie.name();
        self.held
            .lock()
            .cookies
            .retain(|old| !old.is(&key, name, &domain, host_only, &path));
    }

    /// What a cookie set from `place` with the domain `named`, where it
    /// names one, is held under: what its limit is counted by, its domain,
    /// and whether it goes to that domain alone.
    ///
    /// # Errors
    ///
    /// [`JarError`] of the kind `public_suffix` or `domain` where the
    /// domain is not one the host may set a cookie for.
    fn held_under(
        &self,
        place: &Place,
        named: Option<&str>,
    ) -> Result<(String, String, bool), JarError> {
        let (domain, host_only) = match named {
            Some(domain) if self.public(domain) && domain != place.host => {
                return Err(JarError(JarKind::PublicSuffix));
            }
            Some(domain) if self.public(domain) => (place.host.clone(), true),
            Some(domain) if domains_match(&place.host, domain) => (domain.to_owned(), false),
            Some(_) => return Err(JarError(JarKind::Domain)),
            None => (place.host.clone(), true),
        };
        // In origin scope a cookie is held to the origin that set it.
        Ok(match self.scope {
            Scope::Origin => (place.origin.clone(), place.host.clone(), true),
            Scope::Host => (domain.clone(), domain, host_only),
        })
    }

    /// Whether `domain` is a public suffix: one label, or one the rules
    /// it holds make one.
    fn public(&self, domain: &str) -> bool {
        self.suffixes.public(domain)
    }

    /// Whether `kept` goes with a request to `place`.
    fn goes(&self, kept: &Kept, place: &Place) -> bool {
        let reaches = match self.scope {
            Scope::Origin => kept.key == place.origin,
            Scope::Host if kept.host_only => kept.domain == place.host,
            Scope::Host => domains_match(&place.host, &kept.domain),
        };
        reaches && paths_match(&place.path, &kept.path) && (place.secure || !kept.secure)
    }
}

impl Kept {
    /// Whether it is the cookie of `name` held under `key`, `domain`,
    /// `host_only` and `path`: one a cookie set the same way takes the
    /// place of.
    fn is(&self, key: &str, name: &str, domain: &str, host_only: bool, path: &str) -> bool {
        self.key == key
            && self.name == name
            && self.domain == domain
            && self.host_only == host_only
            && self.path == path
    }
}

impl Held {
    /// Every cookie that has expired by `now` let go.
    fn prune(&mut self, now: Timestamp) {
        self.cookies
            .retain(|kept| kept.expires.is_none_or(|at| at > now));
    }

    /// The cookies past `per_key` of `key`, then past `total` in all, let
    /// go, the one used longest ago first, and of two used at once the one
    /// made first. Those expired are gone already.
    fn evict(&mut self, key: &str, per_key: usize, total: usize) {
        while self.cookies.iter().filter(|kept| kept.key == key).count() > per_key {
            self.drop_oldest(|kept| kept.key == key);
        }
        while self.cookies.len() > total {
            self.drop_oldest(|_| true);
        }
    }

    /// The cookie used longest ago of those `among` takes let go.
    fn drop_oldest(&mut self, among: impl Fn(&Kept) -> bool) {
        let oldest = self
            .cookies
            .iter()
            .enumerate()
            .filter(|(_, kept)| among(kept))
            .min_by_key(|(_, kept)| (kept.used, kept.created))
            .map(|(at, _)| at);
        if let Some(at) = oldest {
            self.cookies.remove(at);
        }
    }
}

/// When `cookie`, set at `now`, expires: its `Max-Age` from now, or else its
/// `Expires`, never past [`MOST_MAX_AGE`] from now, as a cookie a server
/// wrote with a longer `Max-Age` is held to it too; nothing where it says
/// neither, and lives as long as the jar.
fn expiry(cookie: &SetCookie, now: Timestamp) -> Option<Timestamp> {
    let after = |seconds: u32| {
        now.checked_add(SignedDuration::from_secs(i64::from(seconds)))
            .unwrap_or(Timestamp::MAX)
    };
    match cookie.max_age_seconds() {
        Some(seconds) => Some(after(seconds.min(MOST_MAX_AGE))),
        None => cookie.expires_at().map(|at| at.min(after(MOST_MAX_AGE))),
    }
}

/// The path `cookie`, set from `place`, goes below: its `Path`, or the
/// default path of where it was set.
fn path_of(place: &Place, cookie: &SetCookie) -> String {
    cookie
        .path_named()
        .map_or_else(|| default_path(&place.path).to_owned(), str::to_owned)
}

/// The path a cookie without a `Path` goes below (RFC 6265, section
/// 5.1.4): the request's path up to its last `/`, or `/` where that is
/// the first.
fn default_path(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) | None => "/",
        Some(at) => path.get(..at).unwrap_or("/"),
    }
}

/// Whether a request's `path` is below a cookie's `below` (RFC 6265,
/// section 5.1.4): the same, or `below` and then a `/`, whether `below`
/// ends in it or the rest begins with it.
fn paths_match(path: &str, below: &str) -> bool {
    path.strip_prefix(below)
        .is_some_and(|rest| rest.is_empty() || below.ends_with('/') || rest.starts_with('/'))
}

/// Whether `host` is `domain` or a host under it (RFC 6265, section
/// 5.1.3): an address is under nothing but itself.
fn domains_match(host: &str, domain: &str) -> bool {
    host == domain
        || (!is_address(host)
            && host
                .strip_suffix(domain)
                .is_some_and(|rest| rest.ends_with('.')))
}

/// Whether `host` is an address rather than a name: bracketed IPv6, or a
/// last label a URL parser reads as a number, as [`HostName`](crate::HostName)
/// refuses one.
fn is_address(host: &str) -> bool {
    let bare = host.strip_suffix('.').unwrap_or(host);
    host.starts_with('[') || bare.rsplit('.').next().is_some_and(is_number)
}

/// The Public Suffix List the `psl` feature carries, from
/// `data/public-suffix-list.txt`, which Mozilla publishes under the MPL 2.0:
/// its first line names the list and its day, and every other line is the
/// list's own.
#[cfg(feature = "psl")]
const PUBLIC_SUFFIX_LIST: &str = include_str!("../data/public-suffix-list.txt");

/// Every line of the Public Suffix List the `psl` feature carries, a rule or
/// a comment, written as the list writes it, Unicode and all, for
/// [`Jar::public_suffixes`] to read.
///
/// The crate carries the list of one day, which the first line of
/// `data/public-suffix-list.txt` names, and takes a newer one with a
/// release.
#[cfg(feature = "psl")]
pub fn public_suffix_list() -> impl Iterator<Item = &'static str> {
    PUBLIC_SUFFIX_LIST.lines().skip(1)
}

/// Why a jar did not keep a cookie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum JarKind {
    /// The URL is no `http` or `https` URL with a host.
    Url,
    /// The path it would go below, which the URL gives a cookie without
    /// a `Path`, holds a control character.
    Character,
    /// The name and the value are longer than 4096 bytes together.
    TooLong,
    /// The `Domain` is no domain the host is within.
    Domain,
    /// The `Domain` is a public suffix, and not the host itself.
    PublicSuffix,
    /// It is `Secure`, and was set over plain `http`.
    Secure,
    /// It would stand beside a `Secure` cookie of its name where that one
    /// goes, and was set over plain `http`.
    Overwrite,
    /// It is `SameSite=None` and not `Secure`.
    SameSite,
    /// Its name starts with `__Secure-` and it is not `Secure`, or with
    /// `__Host-` and it is not `Secure`, names a `Domain` or has no `Path`
    /// of `/`.
    Prefix,
}

impl JarKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Url => "url",
            Self::Character => "character",
            Self::TooLong => "too_long",
            Self::Domain => "domain",
            Self::PublicSuffix => "public_suffix",
            Self::Secure => "secure",
            Self::Overwrite => "overwrite",
            Self::SameSite => "same_site",
            Self::Prefix => "prefix",
        }
    }
}

/// Why a jar did not keep a cookie. It holds the kind alone: a cookie's
/// value is a session, and its name may say whose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct JarError(JarKind);

impl JarError {
    /// Why.
    #[must_use]
    pub const fn reason(&self) -> JarKind {
        self.0
    }

    /// The kind's name, as [`JarKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.0.name()
    }
}

impl fmt::Display for JarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            JarKind::Url => "a cookie is kept for an `http` or `https` URL with a host",
            JarKind::Character => "a cookie holds no control character",
            JarKind::TooLong => "a cookie's name and value are 4096 bytes at most together",
            JarKind::Domain => "a cookie's domain is one the host that set it is within",
            JarKind::PublicSuffix => "a cookie's domain is no public suffix",
            JarKind::Secure => "a secure cookie is set over `https`",
            JarKind::Overwrite => "plain `http` sets no cookie beside a secure one of its name",
            JarKind::SameSite => "a cookie sent from every site is secure",
            JarKind::Prefix => {
                "a `__Secure-` cookie is secure, and a `__Host-` one secure, with no domain and the path `/`"
            }
        })
    }
}

impl std::error::Error for JarError {}

mod suffixes;

#[cfg(test)]
mod tests;
