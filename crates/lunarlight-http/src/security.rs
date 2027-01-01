//! The headers that hold a browser to what an application means it to do
//! with an answer: what a page may load, that it is asked for over TLS
//! alone, that its media type is believed, what of its address it tells
//! others, who may frame it, whether a page of another origin it opens or
//! is opened by keeps a hold on it, which origins may load it, which of a
//! browser's features it and the pages it frames may use, and where a
//! browser reports what it refused.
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

use crate::base::Base;
use crate::csp::{BETWEEN, Csp, Directive, NameError, Nonce, ReportGroup, listed};
use crate::host::HostName;
use crate::structured::is_key;

/// How long a browser asks for a site over TLS alone unless the caller
/// says another: a year, in seconds.
pub const HSTS_SECONDS: u64 = 31_536_000;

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
    /// `Cross-Origin-Opener-Policy`.
    Opener,
    /// `Cross-Origin-Resource-Policy`.
    Resource,
    /// `Permissions-Policy`.
    Permissions,
    /// `Reporting-Endpoints`.
    Reporting,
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
            Self::Opener => "opener",
            Self::Resource => "resource",
            Self::Permissions => "permissions",
            Self::Reporting => "reporting",
        }
    }
}

/// Whether a page keeps a hold on a page of another origin it opens, or
/// that opens it, as `Cross-Origin-Opener-Policy` says: one that keeps
/// none can be read of nothing through `window.opener`, and runs apart
/// from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OpenerPolicy {
    /// No hold either way on a page of another origin, nor of its own that
    /// says otherwise.
    SameOrigin,
    /// As [`SameOrigin`](Self::SameOrigin), but for the pages it opens
    /// itself, which keep their hold on it: a sign-in of another site in a
    /// window it opens.
    SameOriginAllowPopups,
    /// No hold on what opens it, even of its own origin, while the pages it
    /// opens keep theirs.
    NoopenerAllowPopups,
    /// Any hold, as a browser keeps where nothing is said.
    UnsafeNone,
}

impl OpenerPolicy {
    /// The policy as its header writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SameOrigin => "same-origin",
            Self::SameOriginAllowPopups => "same-origin-allow-popups",
            Self::NoopenerAllowPopups => "noopener-allow-popups",
            Self::UnsafeNone => "unsafe-none",
        }
    }
}

/// Which pages may load an answer where they did not ask with CORS, as
/// `Cross-Origin-Resource-Policy` says: an image, a script or a frame of
/// another site, which reads what a page loads by its side effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ResourcePolicy {
    /// Pages of its own origin alone.
    SameOrigin,
    /// Pages of its own site: its registrable domain, over the same scheme.
    SameSite,
    /// Any page.
    CrossOrigin,
}

impl ResourcePolicy {
    /// The policy as its header writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SameOrigin => "same-origin",
            Self::SameSite => "same-site",
            Self::CrossOrigin => "cross-origin",
        }
    }
}

/// A feature of a browser a page may be let use, by the name
/// `Permissions-Policy` gives it, such as `camera` or `geolocation`: a key
/// of a structured field, a lower-case letter or `*`, then lower-case
/// letters, digits, `_`, `-`, `.` and `*`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Feature(String);

impl Feature {
    /// `name` as a feature's name.
    ///
    /// # Errors
    ///
    /// [`NameError`] where it is no key.
    pub fn new(name: &str) -> Result<Self, NameError> {
        if is_key(name) {
            Ok(Self(name.to_owned()))
        } else {
            Err(NameError)
        }
    }

    /// The name, as it was given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Who may use a feature: the page and the pages it frames.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Allowed {
    Nobody,
    OwnOrigin(Vec<HostName>),
    Anyone,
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
/// out by its name, from [`strict`](Self::strict)'s parts and those the
/// caller adds.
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
    opener: Option<OpenerPolicy>,
    resource: Option<ResourcePolicy>,
    permissions: Vec<(Feature, Allowed)>,
    reporting: Vec<(ReportGroup, Base)>,
}

impl SecurityHeaders {
    /// Every part, as strict as a page that is all its own can be held:
    /// [`Csp::strict`], a year of TLS alone for this host, `nosniff`,
    /// [`Referrer::SameOrigin`], which tells another site nothing and leaves
    /// a page's own forms their `Origin`, and no framing.
    ///
    /// The rest is the caller's to say, as no one choice of it suits every
    /// page that is all its own: [`OpenerPolicy::SameOrigin`] cuts off the
    /// window of a sign-in it opened at another site, and
    /// [`ResourcePolicy::SameOrigin`] an image or a script it serves to
    /// pages of its own at another origin; which features a page uses, and
    /// where it reports, are its own.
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
            opener: None,
            resource: None,
            permissions: Vec::new(),
            reporting: Vec::new(),
        }
    }

    /// The same, a page held to `policy`. Its `frame-ancestors`, where it
    /// has one, is written where who may frame a page is left out, and
    /// stands aside for that choice where it is made.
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

    /// The same, a page keeping a hold on pages of other origins as
    /// `policy` says.
    #[must_use]
    pub const fn opener(mut self, policy: OpenerPolicy) -> Self {
        self.opener = Some(policy);
        self
    }

    /// The same, the answer loaded by the pages `policy` says.
    #[must_use]
    pub const fn resource(mut self, policy: ResourcePolicy) -> Self {
        self.resource = Some(policy);
        self
    }

    /// The same, `feature` used by no page, this one or one it frames.
    #[must_use]
    pub fn allowing_nobody(self, feature: Feature) -> Self {
        self.allowing(feature, Allowed::Nobody)
    }

    /// The same, `feature` used by this page and the pages of its own
    /// origin it frames, and by the pages of `hosts`, over TLS, it frames
    /// that are let use it too.
    #[must_use]
    pub fn allowing_own_origin(
        self,
        feature: Feature,
        hosts: impl IntoIterator<Item = HostName>,
    ) -> Self {
        self.allowing(feature, Allowed::OwnOrigin(hosts.into_iter().collect()))
    }

    /// The same, `feature` used by this page and any page it frames that is
    /// let use it too.
    #[must_use]
    pub fn allowing_anyone(self, feature: Feature) -> Self {
        self.allowing(feature, Allowed::Anyone)
    }

    /// The same, `feature` used as `allowed` says, in place of what was
    /// said of it before, where that stood.
    fn allowing(mut self, feature: Feature, allowed: Allowed) -> Self {
        match self
            .permissions
            .iter_mut()
            .find(|(held, _)| *held == feature)
        {
            Some((_, held)) => *held = allowed,
            None => self.permissions.push((feature, allowed)),
        }
        self
    }

    /// The same, a browser reporting to `endpoint` what is sent to the
    /// group `group`, such as what a policy that says
    /// [`report_to`](Csp::report_to) of it refused, in place of the
    /// endpoint it had, where that stood. A browser sends no report to an
    /// endpoint over plain HTTP but to this machine.
    #[must_use]
    pub fn reporting_to(mut self, group: ReportGroup, endpoint: Base) -> Self {
        match self.reporting.iter_mut().find(|(held, _)| *held == group) {
            Some((_, held)) => *held = endpoint,
            None => self.reporting.push((group, endpoint)),
        }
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
            SecurityPart::Opener => self.opener = None,
            SecurityPart::Resource => self.resource = None,
            SecurityPart::Permissions => self.permissions.clear(),
            SecurityPart::Reporting => self.reporting.clear(),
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
        let framed = self.framing.as_ref().map(|_| Directive::FrameAncestors);
        let held = self.csp.iter().map(|policy| policy.written(nonce, framed));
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
        if let Some(opener) = self.opener {
            headers.push(("cross-origin-opener-policy", opener.name().to_owned()));
        }
        if let Some(resource) = self.resource {
            headers.push(("cross-origin-resource-policy", resource.name().to_owned()));
        }
        if !self.permissions.is_empty() {
            let features: Vec<String> = self
                .permissions
                .iter()
                .map(|(feature, allowed)| format!("{}={}", feature.as_str(), allowlist(allowed)))
                .collect();
            headers.push(("permissions-policy", features.join(", ")));
        }
        if !self.reporting.is_empty() {
            let endpoints: Vec<String> = self
                .reporting
                .iter()
                .map(|(group, endpoint)| {
                    format!("{}={}", group.as_str(), quoted(endpoint.as_str()))
                })
                .collect();
            headers.push(("reporting-endpoints", endpoints.join(", ")));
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
    listed(Directive::FrameAncestors.name(), sources)
}

/// Who may use a feature, as `Permissions-Policy` writes it: an inner list
/// of `self` and the origins of hosts over TLS, or `*`.
fn allowlist(allowed: &Allowed) -> String {
    match allowed {
        Allowed::Nobody => "()".to_owned(),
        Allowed::OwnOrigin(hosts) => {
            let origins = hosts
                .iter()
                .map(|host| quoted(&format!("https://{}", host.folded())));
            let members: Vec<String> = core::iter::once("self".to_owned()).chain(origins).collect();
            format!("({})", members.join(" "))
        }
        Allowed::Anyone => "*".to_owned(),
    }
}

/// `text`, printable ASCII, as a string of a structured field writes it: in
/// quotes, a `"` and a `\` each after a `\`.
fn quoted(text: &str) -> String {
    let mut written = String::with_capacity(text.len().saturating_add(2));
    written.push('"');
    for character in text.chars() {
        if matches!(character, '"' | '\\') {
            written.push('\\');
        }
        written.push(character);
    }
    written.push('"');
    written
}

#[cfg(test)]
mod tests;
