//! The headers that hold a browser to what an application means it to do
//! with an answer: what a page may load, that it is asked for over TLS
//! alone, that its media type is believed, what of its address it tells
//! others, and who may frame it.
//!
//! ```
//! use core::time::Duration;
//!
//! use lunarlight_http::{Referrer, SecurityHeaders, SecurityPart};
//!
//! let headers = SecurityHeaders::strict()
//!     .hsts(Duration::from_secs(63_072_000))
//!     .referrer(Referrer::StrictOrigin)
//!     .without(SecurityPart::Csp);
//! assert_eq!(
//!     headers.write(None, true),
//!     [
//!         ("content-security-policy", "frame-ancestors 'none'".to_owned()),
//!         ("strict-transport-security", "max-age=63072000".to_owned()),
//!         ("x-content-type-options", "nosniff".to_owned()),
//!         ("referrer-policy", "strict-origin".to_owned()),
//!         ("x-frame-options", "DENY".to_owned()),
//!     ]
//! );
//! ```

use core::time::Duration;

use crate::csp::{BETWEEN, Csp, Nonce, listed};
use crate::host::HostName;

/// How long a browser asks for a site over TLS alone unless the caller
/// says another: a year, in seconds.
pub const HSTS_SECONDS: u64 = 31_536_000;

/// The directive that says who may frame a page.
const ANCESTORS: &str = "frame-ancestors";

/// A part of [`SecurityHeaders`], by which it is left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SecurityPart {
    /// `Content-Security-Policy`, but for who may frame a page.
    Csp,
    /// `Strict-Transport-Security` (RFC 6797).
    Hsts,
    /// `X-Content-Type-Options: nosniff`.
    Nosniff,
    /// `Referrer-Policy`.
    Referrer,
    /// Who may frame a page: `frame-ancestors` of the policy, and
    /// `X-Frame-Options`.
    Framing,
}

impl SecurityPart {
    /// Its name, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Csp => "csp",
            Self::Hsts => "hsts",
            Self::Nosniff => "nosniff",
            Self::Referrer => "referrer",
            Self::Framing => "framing",
        }
    }
}

/// What a page tells the site a link or a request of it goes to of its own
/// address. The policies that tell another site a path, which may hold a
/// token, are not among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Referrer {
    /// Nothing, not to its own origin either.
    ///
    /// A form of such a page that posts, to its own origin too, is sent
    /// with `Origin: null`, as Fetch ("append a request `Origin` header",
    /// <https://fetch.spec.whatwg.org/#append-a-request-origin-header>) has
    /// each request that is neither a `GET`, a `HEAD` nor one of CORS. A
    /// service that holds an `Origin` to its own refuses it, as
    /// [`Listening`](crate::Listening) does. [`SameOrigin`](Self::SameOrigin)
    /// tells another site as little and leaves the `Origin` whole.
    NoReferrer,
    /// The whole address to its own origin, and nothing to another.
    SameOrigin,
    /// The origin alone, and nothing from a page over TLS to one that is
    /// not.
    StrictOrigin,
    /// The whole address to its own origin and the origin alone to another,
    /// and nothing from a page over TLS to one that is not.
    StrictOriginWhenCrossOrigin,
}

impl Referrer {
    /// The policy as its header writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NoReferrer => "no-referrer",
            Self::SameOrigin => "same-origin",
            Self::StrictOrigin => "strict-origin",
            Self::StrictOriginWhenCrossOrigin => "strict-origin-when-cross-origin",
        }
    }
}

/// How long a site is asked for over TLS alone, and whether every host
/// under it is too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hsts {
    max_age: Duration,
    subdomains: bool,
}

/// Who may frame a page.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Framing {
    Nobody,
    OwnPages,
    Hosts(Vec<HostName>),
}

/// The security headers of an answer, each part of them on until it is left
/// out by its name.
///
/// The headers of an answer over plain HTTP are written without
/// `Strict-Transport-Security`, as RFC 6797, section 7.2, asks, so
/// [`write`](Self::write) is told whether the client's connection is over
/// TLS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityHeaders {
    csp: Option<Csp>,
    hsts: Option<Hsts>,
    nosniff: bool,
    referrer: Option<Referrer>,
    framing: Option<Framing>,
}

impl SecurityHeaders {
    /// Every part, as strict as a page that is all its own can be held:
    /// [`Csp::strict`], a year of TLS alone for this host, `nosniff`,
    /// [`Referrer::SameOrigin`], which tells another site nothing and leaves
    /// a page's own forms their `Origin`, and no framing.
    #[must_use]
    pub fn strict() -> Self {
        Self {
            csp: Some(Csp::strict()),
            hsts: Some(Hsts {
                max_age: Duration::from_secs(HSTS_SECONDS),
                subdomains: false,
            }),
            nosniff: true,
            referrer: Some(Referrer::SameOrigin),
            framing: Some(Framing::Nobody),
        }
    }

    /// The same, a page held to `policy`.
    #[must_use]
    pub fn csp(mut self, policy: Csp) -> Self {
        self.csp = Some(policy);
        self
    }

    /// The same, a browser asking for this host over TLS alone for
    /// `max_age`, in whole seconds, from each answer. A `max_age` of none
    /// takes back what a browser was told before.
    #[must_use]
    pub const fn hsts(mut self, max_age: Duration) -> Self {
        self.hsts = Some(Hsts {
            max_age,
            subdomains: false,
        });
        self
    }

    /// As [`hsts`](Self::hsts), for this host and every host under it: one
    /// of them that is not served over TLS cannot be reached by a browser
    /// that read this.
    #[must_use]
    pub const fn hsts_with_subdomains(mut self, max_age: Duration) -> Self {
        self.hsts = Some(Hsts {
            max_age,
            subdomains: true,
        });
        self
    }

    /// The same, a page telling others of its address what `policy` says.
    #[must_use]
    pub const fn referrer(mut self, policy: Referrer) -> Self {
        self.referrer = Some(policy);
        self
    }

    /// The same, a page framed by no page.
    #[must_use]
    pub fn framed_by_nobody(self) -> Self {
        self.framed(Framing::Nobody)
    }

    /// The same, a page framed by pages of its own origin alone.
    #[must_use]
    pub fn framed_by_own_pages(self) -> Self {
        self.framed(Framing::OwnPages)
    }

    /// The same, a page framed by pages of `hosts` alone.
    ///
    /// `X-Frame-Options` cannot name a host, so it is left out, and a
    /// browser that reads no `frame-ancestors` lets any page frame this
    /// one.
    #[must_use]
    pub fn framed_by(self, hosts: impl IntoIterator<Item = HostName>) -> Self {
        self.framed(Framing::Hosts(hosts.into_iter().collect()))
    }

    /// The same, framed as `framing` says.
    fn framed(mut self, framing: Framing) -> Self {
        self.framing = Some(framing);
        self
    }

    /// The same, without `part`.
    #[must_use]
    pub fn without(mut self, part: SecurityPart) -> Self {
        match part {
            SecurityPart::Csp => self.csp = None,
            SecurityPart::Hsts => self.hsts = None,
            SecurityPart::Nosniff => self.nosniff = false,
            SecurityPart::Referrer => self.referrer = None,
            SecurityPart::Framing => self.framing = None,
        }
        self
    }

    /// Each header's name in lower case and its value, in one order,
    /// `nonce` in the policy where the answer has one, and
    /// `Strict-Transport-Security` where the client's connection is
    /// `encrypted`.
    ///
    /// The policy says who may frame a page whether or not it says
    /// anything else.
    #[must_use]
    pub fn write(&self, nonce: Option<&Nonce>, encrypted: bool) -> Vec<(&'static str, String)> {
        let mut headers = Vec::new();
        let held = self.csp.iter().map(|policy| policy.write(nonce));
        let policy: Vec<String> = held
            .filter(|written| !written.is_empty())
            .chain(self.framing.iter().map(ancestors))
            .collect();
        if !policy.is_empty() {
            headers.push(("content-security-policy", policy.join(BETWEEN)));
        }
        if let Some(hsts) = self.hsts.filter(|_| encrypted) {
            let under = if hsts.subdomains {
                "; includeSubDomains"
            } else {
                ""
            };
            let seconds = hsts.max_age.as_secs();
            headers.push((
                "strict-transport-security",
                format!("max-age={seconds}{under}"),
            ));
        }
        if self.nosniff {
            headers.push(("x-content-type-options", "nosniff".to_owned()));
        }
        if let Some(referrer) = self.referrer {
            headers.push(("referrer-policy", referrer.name().to_owned()));
        }
        let options = match self.framing {
            Some(Framing::Nobody) => Some("DENY"),
            Some(Framing::OwnPages) => Some("SAMEORIGIN"),
            Some(Framing::Hosts(_)) | None => None,
        };
        if let Some(options) = options {
            headers.push(("x-frame-options", options.to_owned()));
        }
        headers
    }
}

/// The strict set: a header a caller leaves out it leaves out by name.
impl Default for SecurityHeaders {
    fn default() -> Self {
        Self::strict()
    }
}

/// `framing` as the policy's directive writes it.
fn ancestors(framing: &Framing) -> String {
    let sources: Vec<String> = match framing {
        Framing::Nobody => Vec::new(),
        Framing::OwnPages => vec!["'self'".to_owned()],
        Framing::Hosts(hosts) => hosts.iter().map(HostName::folded).collect(),
    };
    listed(ANCESTORS, sources)
}

#[cfg(test)]
mod tests;
