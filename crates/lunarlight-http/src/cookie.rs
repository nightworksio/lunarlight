//! Cookies, as RFC 6265 writes them: a `Set-Cookie` a service answered
//! with, read as a user agent reads one (section 5.2) and written as a
//! server writes one (section 4.1); the `Cookie` a request carries,
//! written and read.
//!
//! A cookie's value is a session more often than not, so it is held as a
//! secret wherever it is held, and no error repeats a name or a value.

use std::fmt;

use jiff::Timestamp;
use lunarlight_secret::{Secret, SecretText};

use crate::date::http_date;
use crate::field::is_token;

/// The most bytes of one `Set-Cookie` that are read: its name, its value
/// and its attributes together. RFC 6265 asks a user agent to hold 4096
/// (section 6.1); a longer one is no cookie it is bound to keep.
pub const MOST_BYTES: usize = 4096;

/// The most bytes of a `Cookie` header that are read. Fifty cookies of the
/// size RFC 6265 asks a user agent to hold for one host (section 6.1) would
/// be more; a request carries a few, and a server bounds its headers first.
pub const MOST_HEADER_BYTES: usize = 16 << 10;

/// The longest a cookie lives from when it is set, in seconds: 400 days,
/// at which RFC 6265bis has a user agent cap a `Max-Age` (section 5.6.2).
pub const MOST_MAX_AGE: u32 = 400 * 24 * 60 * 60;

/// Where a cookie may be sent from another site, as its `SameSite` says
/// (RFC 6265bis, section 4.1.2.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SameSite {
    /// Only with a request the site itself started.
    Strict,
    /// With a request the site started, and with a top-level navigation to
    /// it from elsewhere.
    Lax,
    /// With every request. A browser asks for `Secure` beside it.
    None,
}

impl SameSite {
    /// How a `Set-Cookie` writes it.
    #[must_use]
    pub const fn written(self) -> &'static str {
        match self {
            Self::Strict => "Strict",
            Self::Lax => "Lax",
            Self::None => "None",
        }
    }

    /// The value of a `SameSite` attribute, whatever its case; nothing for
    /// any other, which a user agent reads past.
    fn read(value: &str) -> Option<Self> {
        [Self::Strict, Self::Lax, Self::None]
            .into_iter()
            .find(|kind| kind.written().eq_ignore_ascii_case(value))
    }
}

/// One cookie a service sets, or a server is to set: a name, a value held
/// as a secret, and the attributes that say where it goes and how long it
/// lives.
///
/// Its `Debug` shows the value redacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetCookie {
    name: String,
    value: Secret<String>,
    expires: Option<Timestamp>,
    max_age: Option<u32>,
    domain: Option<String>,
    path: Option<String>,
    secure: bool,
    http_only: bool,
    same_site: Option<SameSite>,
}

impl SetCookie {
    /// The cookie `name` of `value`, with no attribute, for a server to set.
    ///
    /// # Errors
    ///
    /// [`CookieError`] of [`CookieKind::Name`] where the name is no token,
    /// and of [`CookieKind::Value`] where the value holds a byte RFC 6265
    /// leaves out of one (section 4.1.1): a control, a space, `"`, `,`,
    /// `;`, `\` or a byte past ASCII. Either would end the cookie early, or
    /// write another.
    pub fn new(name: &str, value: Secret<String>) -> Result<Self, CookieError> {
        if !is_name(name) {
            return Err(CookieError(CookieKind::Name));
        }
        if !value.expose().bytes().all(is_octet) {
            return Err(CookieError(CookieKind::Value));
        }
        Ok(Self {
            name: name.to_owned(),
            value,
            expires: None,
            max_age: None,
            domain: None,
            path: None,
            secure: false,
            http_only: false,
            same_site: None,
        })
    }

    /// One `Set-Cookie` field value read as a user agent reads it (RFC
    /// 6265, section 5.2), or nothing where it is no cookie: longer than
    /// [`MOST_BYTES`], holding a control character that is no tab, with
    /// no `=` or an empty name before the first `;`, or naming a domain no
    /// host is within.
    ///
    /// A control character anywhere in it, in an attribute as in the name
    /// or the value, makes it no cookie, as RFC 6265bis has it (section
    /// 5.6): a cookie read is often set again, and a line feed held in one
    /// would end the header it is written to and begin another. So
    /// [`header`](Self::header) writes one line, whatever was read.
    ///
    /// The name and the value are what stands before and after the first
    /// `=`, space and tabs around them read past, the value as written, its
    /// quotes among it. An attribute is matched whatever its case, and one
    /// that cannot be read is read past, as are those RFC 6265 does not
    /// name: an `Expires` that is no HTTP date (the form every server
    /// writes; the obsolete ones are not read), a `Max-Age` that is not
    /// digits with an optional `-` before them, and an empty `Domain`.
    /// Where an attribute is written twice, the last is the one that
    /// holds. A `Path` that does not start with `/` is the default path,
    /// read as no `Path` (section 5.2.4), and a `SameSite` that is none of
    /// the three is the default, read as no `SameSite` (RFC 6265bis,
    /// section 5.6.7), each in the place of one written before it. A
    /// `Domain` is kept without a `.` before it and in lower case. One
    /// that is a `.` alone names the empty domain, which is the host that
    /// set the cookie and no other (section 5.3), so it is read as no
    /// `Domain`, in the place of one written before it too: a cookie never
    /// names an empty domain. A domain that still starts with a `.`, or
    /// with a space or a tab, once the one `.` is off is within no host,
    /// so a user agent keeps no cookie that names it (RFC 6265bis, section
    /// 5.7); written again it would read as another domain, so where it is
    /// the `Domain` that holds, the last one, the text is no cookie.
    /// A `Max-Age` of none or less takes the cookie away, and is read as 0,
    /// and one past [`MOST_MAX_AGE`] is read as that, as a user agent caps
    /// it.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > MOST_BYTES || text.bytes().any(is_control) {
            return None;
        }
        let mut parts = text.split(';');
        let (name, value) = parts.next()?.split_once('=')?;
        let name = name.trim_matches(BLANK);
        if name.is_empty() {
            return None;
        }
        let mut cookie = Self {
            name: name.to_owned(),
            value: Secret::new(value.trim_matches(BLANK).to_owned()),
            expires: None,
            max_age: None,
            domain: None,
            path: None,
            secure: false,
            http_only: false,
            same_site: None,
        };
        for part in parts {
            let (attribute, value) = part.split_once('=').unwrap_or((part, ""));
            let value = value.trim_matches(BLANK);
            match attribute.trim_matches(BLANK).to_ascii_lowercase().as_str() {
                "expires" => cookie.expires = http_date(value).or(cookie.expires),
                "max-age" => cookie.max_age = seconds(value).or(cookie.max_age),
                "domain" if !value.is_empty() => cookie.domain = named(value),
                "path" => cookie.path = value.starts_with('/').then(|| value.to_owned()),
                "secure" => cookie.secure = true,
                "httponly" => cookie.http_only = true,
                "samesite" => cookie.same_site = SameSite::read(value),
                _ => {}
            }
        }
        // The last `Domain` is the one that holds, so it is judged here
        // and not as each is read.
        let within = cookie.domain.as_deref().is_none_or(reads_back);
        within.then_some(cookie)
    }

    /// The cookie, expiring at `at`.
    #[must_use]
    pub const fn expires(mut self, at: Timestamp) -> Self {
        self.expires = Some(at);
        self
    }

    /// The cookie, living `seconds` from when it is set: 0 takes it away. A
    /// user agent lives it no longer than [`MOST_MAX_AGE`].
    #[must_use]
    pub const fn max_age(mut self, seconds: u32) -> Self {
        self.max_age = Some(seconds);
        self
    }

    /// The cookie, sent to `domain` and the hosts under it, kept without a
    /// `.` before it, as [`parse`](Self::parse) keeps one.
    ///
    /// # Errors
    ///
    /// [`CookieKind::Attribute`] where the domain is empty or starts with
    /// another `.`, once a `.` before it is taken off, or holds anything
    /// but ASCII letters, digits, `-` and `.`.
    pub fn domain(mut self, domain: &str) -> Result<Self, CookieError> {
        let held = domain
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.'));
        let Some(domain) = named(domain).filter(|domain| held && reads_back(domain)) else {
            return Err(CookieError(CookieKind::Attribute));
        };
        self.domain = Some(domain);
        Ok(self)
    }

    /// The cookie, sent with a request for `path` and the paths below it.
    ///
    /// # Errors
    ///
    /// [`CookieKind::Attribute`] where the path does not start with `/`, or
    /// holds a `;` or a control, which would end it early.
    pub fn path(mut self, path: &str) -> Result<Self, CookieError> {
        let held = path.starts_with('/') && !path.chars().any(|c| c == ';' || c.is_control());
        if !held {
            return Err(CookieError(CookieKind::Attribute));
        }
        self.path = Some(path.to_owned());
        Ok(self)
    }

    /// The cookie, sent over a secure connection alone.
    #[must_use]
    pub const fn secure(mut self) -> Self {
        self.secure = true;
        self
    }

    /// The cookie, kept from a page's scripts.
    #[must_use]
    pub const fn http_only(mut self) -> Self {
        self.http_only = true;
        self
    }

    /// The cookie, sent from another site as `same_site` says.
    #[must_use]
    pub const fn same_site(mut self, same_site: SameSite) -> Self {
        self.same_site = Some(same_site);
        self
    }

    /// Its name, as written.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its value, as written.
    #[must_use]
    pub const fn value(&self) -> &Secret<String> {
        &self.value
    }

    /// When it expires, where its `Expires` says.
    #[must_use]
    pub const fn expires_at(&self) -> Option<Timestamp> {
        self.expires
    }

    /// How many seconds it lives from when it is set, where its `Max-Age`
    /// says; 0 takes it away.
    #[must_use]
    pub const fn max_age_seconds(&self) -> Option<u32> {
        self.max_age
    }

    /// The domain it is sent to, where its `Domain` names one: in lower
    /// case, without a `.` before it, and never empty.
    #[must_use]
    pub fn domain_named(&self) -> Option<&str> {
        self.domain.as_deref()
    }

    /// The path it is sent below, where its `Path` names one.
    #[must_use]
    pub fn path_named(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Whether it is sent over a secure connection alone.
    #[must_use]
    pub const fn is_secure(&self) -> bool {
        self.secure
    }

    /// Whether it is kept from a page's scripts.
    #[must_use]
    pub const fn is_http_only(&self) -> bool {
        self.http_only
    }

    /// Where it may be sent from another site, where its `SameSite` says.
    #[must_use]
    pub const fn same_site_named(&self) -> Option<SameSite> {
        self.same_site
    }

    /// The cookie as a `Set-Cookie` writes it, its value held as a secret:
    /// the name and value, then each attribute it has after `; `, in the
    /// order RFC 6265 lists them.
    ///
    /// It is one line and one cookie: neither [`parse`](Self::parse) nor a
    /// cookie made here holds a control character but a tab, which a field
    /// value may hold, or a `;` in its name, value, domain or path.
    #[must_use]
    pub fn header(&self) -> SecretText {
        let mut attributes = String::new();
        if let Some(at) = self.expires {
            attributes.push_str("; Expires=");
            attributes.push_str(&at.strftime("%a, %d %b %Y %H:%M:%S GMT").to_string());
        }
        if let Some(seconds) = self.max_age {
            attributes.push_str("; Max-Age=");
            attributes.push_str(&seconds.to_string());
        }
        if let Some(domain) = &self.domain {
            attributes.push_str("; Domain=");
            attributes.push_str(domain);
        }
        if let Some(path) = &self.path {
            attributes.push_str("; Path=");
            attributes.push_str(path);
        }
        if self.secure {
            attributes.push_str("; Secure");
        }
        if self.http_only {
            attributes.push_str("; HttpOnly");
        }
        if let Some(same_site) = self.same_site {
            attributes.push_str("; SameSite=");
            attributes.push_str(same_site.written());
        }
        SecretText::plain(format!("{}=", self.name))
            .and_secret(self.value.clone())
            .and(attributes)
    }
}

/// The cookies of a `Cookie` header, each a name and a value held as a
/// secret, in the order written; none where the header is longer than
/// [`MOST_HEADER_BYTES`].
///
/// Read as servers read one, whatever the client: pairs parted by `;`,
/// space and tabs around each read past, and a name parted from its value
/// by the first `=`. A pair without an `=` or with an empty name is read
/// past. A value is kept as written, its quotes among it, and a name
/// written twice is kept twice: which one is meant is the caller's to say.
#[must_use]
pub fn cookies(header: &str) -> Vec<(String, Secret<String>)> {
    if header.len() > MOST_HEADER_BYTES {
        return Vec::new();
    }
    header
        .split(';')
        .filter_map(|pair| {
            let (name, value) = pair.split_once('=')?;
            let name = name.trim_matches(BLANK);
            let value = value.trim_matches(BLANK);
            (!name.is_empty()).then(|| (name.to_owned(), Secret::new(value.to_owned())))
        })
        .collect()
}

/// A `Cookie` header carrying `pairs`, each a name and its value, as RFC
/// 6265 writes one (section 4.2.1): `a=1; b=2`, the values held as secrets.
///
/// # Errors
///
/// [`CookieError`] of [`CookieKind::Name`] or [`CookieKind::Value`] where
/// a name is no token or a value holds a byte a cookie does not, as
/// [`SetCookie::new`] says.
pub fn cookie_header<'p, I>(pairs: I) -> Result<SecretText, CookieError>
where
    I: IntoIterator<Item = (&'p str, &'p Secret<String>)>,
{
    let mut header = SecretText::plain("");
    for (at, (name, value)) in pairs.into_iter().enumerate() {
        if !is_name(name) {
            return Err(CookieError(CookieKind::Name));
        }
        if !value.expose().bytes().all(is_octet) {
            return Err(CookieError(CookieKind::Value));
        }
        let before = if at == 0 { "" } else { "; " };
        header = header
            .and(format!("{before}{name}="))
            .and_secret(value.clone());
    }
    Ok(header)
}

/// What RFC 6265 reads past around a name, a value and an attribute: space
/// and tabs.
const BLANK: [char; 2] = [' ', '\t'];

/// Whether `byte` is a control character no cookie is read or kept with
/// (RFC 6265bis, section 5.6): any but a tab, which a field value may hold.
pub(crate) const fn is_control(byte: u8) -> bool {
    byte.is_ascii_control() && byte != b'\t'
}

/// Whether `name` is a cookie's name: a token (RFC 6265, section 4.1.1).
fn is_name(name: &str) -> bool {
    is_token(name)
}

/// Whether `byte` may stand in a cookie's value as a server writes one
/// (RFC 6265, section 4.1.1): printable ASCII but a space, `"`, `,`, `;`
/// and `\`.
const fn is_octet(byte: u8) -> bool {
    byte.is_ascii_graphic() && !matches!(byte, b'"' | b',' | b';' | b'\\')
}

/// The domain a `Domain` of `value` names, as a cookie holds one (RFC 6265,
/// section 5.2.3): without the `.` before it and in lower case, or nothing
/// where that leaves it empty. The reader and the writer both hold a
/// domain through here, so neither holds an empty one.
fn named(value: &str) -> Option<String> {
    let domain = value.strip_prefix('.').unwrap_or(value);
    (!domain.is_empty()).then(|| domain.to_ascii_lowercase())
}

/// Whether `domain`, as [`named`] gives one, is written and read again as
/// itself: it starts with no `.`, which a reader takes off, and with no
/// space or tab, which a reader reads past. One that does is within no
/// host, and written again it would name another domain.
fn reads_back(domain: &str) -> bool {
    !domain.starts_with('.') && !domain.starts_with(BLANK)
}

/// A `Max-Age` as a user agent reads it (RFC 6265, section 5.2.2, and
/// RFC 6265bis, section 5.6.2): digits, with an optional `-` before them;
/// 0 for none or less, and at most [`MOST_MAX_AGE`].
fn seconds(value: &str) -> Option<u32> {
    let (negative, digits) = match value.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, value),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if negative {
        return Some(0);
    }
    Some(digits.bytes().fold(0_u32, |count, digit| {
        count
            .saturating_mul(10)
            .saturating_add(u32::from(digit.saturating_sub(b'0')))
            .min(MOST_MAX_AGE)
    }))
}

/// What a cookie or a `Cookie` header could not be written with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CookieKind {
    /// A name that is no token.
    Name,
    /// A value that holds a byte a cookie does not.
    Value,
    /// A domain or a path that would not read back as written.
    Attribute,
}

impl CookieKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Value => "value",
            Self::Attribute => "attribute",
        }
    }
}

/// Why a cookie could not be written. It holds the kind alone: a cookie's
/// value is a session, and its name may say whose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CookieError(CookieKind);

impl CookieError {
    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> CookieKind {
        self.0
    }

    /// The kind's name, as [`CookieKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.0.name()
    }
}

impl fmt::Display for CookieError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            CookieKind::Name => "a cookie's name is a token",
            CookieKind::Value => {
                "a cookie's value is printable ASCII without a space, `\"`, `,`, `;` or `\\`"
            }
            CookieKind::Attribute => {
                "a cookie's domain is letters, digits, `-` and `.`, and its path starts with `/` and holds no `;` or control"
            }
        })
    }
}

impl std::error::Error for CookieError {}

#[cfg(test)]
mod tests;
