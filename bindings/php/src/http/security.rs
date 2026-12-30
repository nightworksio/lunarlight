//! `Lunarlight\Http\SecurityHeaders`: the headers that hold a browser to
//! what an application means it to do with an answer, and `Quota`, what a
//! server says of the limits it holds a client to.

use std::time::Duration;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::{quota, security};

use super::csp::named;
use super::refusal::kinds;
use super::{Base, Csp, HostName, Nonce, changed, held, held_by, listed};
use crate::number;
use crate::thrown::made_by_factories;

kinds!(
    /// A part of the security headers, by which it is left out.
    SecurityPart = "Lunarlight\\Http\\SecurityPart", default Csp, into security::SecurityPart, [
        /// `Content-Security-Policy`, but for who may frame a page.
        Csp = "Csp": "csp",
        /// `Strict-Transport-Security`.
        Hsts = "Hsts": "hsts",
        /// `X-Content-Type-Options: nosniff`.
        Nosniff = "Nosniff": "nosniff",
        /// `Referrer-Policy`.
        Referrer = "Referrer": "referrer",
        /// Who may frame a page.
        Framing = "Framing": "framing",
        /// `Cross-Origin-Opener-Policy`.
        Opener = "Opener": "opener",
        /// `Cross-Origin-Resource-Policy`.
        Resource = "Resource": "resource",
        /// `Permissions-Policy`.
        Permissions = "Permissions": "permissions",
        /// `Reporting-Endpoints`.
        Reporting = "Reporting": "reporting",
    ]
);

kinds!(
    /// Whether a page keeps a hold on a page of another origin it opens,
    /// or that opens it, as `Cross-Origin-Opener-Policy` says.
    OpenerPolicy = "Lunarlight\\Http\\OpenerPolicy", default SameOrigin, into security::OpenerPolicy, [
        /// No hold either way on a page of another origin.
        SameOrigin = "SameOrigin": "same-origin",
        /// None but on the pages it opens itself, which keep theirs: a
        /// sign-in of another site in a window it opens.
        SameOriginAllowPopups = "SameOriginAllowPopups": "same-origin-allow-popups",
        /// None on what opens it, even of its own origin, while the pages
        /// it opens keep theirs.
        NoopenerAllowPopups = "NoopenerAllowPopups": "noopener-allow-popups",
        /// Any hold, as a browser keeps where nothing is said.
        UnsafeNone = "UnsafeNone": "unsafe-none",
    ]
);

kinds!(
    /// Which pages may load an answer where they did not ask with CORS, as
    /// `Cross-Origin-Resource-Policy` says.
    ResourcePolicy = "Lunarlight\\Http\\ResourcePolicy", default SameOrigin, into security::ResourcePolicy, [
        /// Pages of its own origin alone.
        SameOrigin = "SameOrigin": "same-origin",
        /// Pages of its own site.
        SameSite = "SameSite": "same-site",
        /// Any page.
        CrossOrigin = "CrossOrigin": "cross-origin",
    ]
);

kinds!(
    /// What a page tells the site a link or a request of it goes to of its
    /// own address.
    ReferrerPolicy = "Lunarlight\\Http\\Referrer", default NoReferrer, into security::Referrer, [
        /// Nothing, not to its own origin either. A form of such a page
        /// that posts, to its own origin too, is sent with `Origin: null`
        /// (Fetch, "append a request `Origin` header",
        /// <https://fetch.spec.whatwg.org/#append-a-request-origin-header>),
        /// which a service that holds an `Origin` to its own refuses.
        /// `SameOrigin` tells another site as little and leaves the
        /// `Origin` whole.
        NoReferrer = "NoReferrer": "no-referrer",
        /// The whole address to its own origin, and nothing to another.
        SameOrigin = "SameOrigin": "same-origin",
        /// The origin alone, and nothing from a page over TLS to one that
        /// is not.
        StrictOrigin = "StrictOrigin": "strict-origin",
        /// The whole address to its own origin and the origin alone to
        /// another, and nothing from a page over TLS to one that is not.
        StrictOriginWhenCrossOrigin = "StrictOriginWhenCrossOrigin": "strict-origin-when-cross-origin",
    ]
);

/// The security headers of an answer, each part of them on until it is
/// left out by its name. Each change answers a new set. Only the extension
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\SecurityHeaders")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct SecurityHeaders(Option<security::SecurityHeaders>);

impl SecurityHeaders {
    /// A copy that `change` made.
    ///
    /// # Errors
    ///
    /// As `held()`.
    fn with(
        &self,
        change: impl FnOnce(security::SecurityHeaders) -> security::SecurityHeaders,
    ) -> Result<Self, PhpException> {
        changed(self.0.as_ref(), change).map(Self)
    }
}

#[php_impl]
impl SecurityHeaders {
    /// How long a browser asks for a site over TLS alone unless told
    /// another: a year, in seconds.
    const HSTS_SECONDS: i64 = 31_536_000;

    /// Every part, as strict as a page that is all its own can be held:
    /// `Csp::strict()`, a year of TLS alone for this host, `nosniff`,
    /// `Referrer::SameOrigin`, which tells another site nothing and leaves
    /// a page's own forms their `Origin`, and no framing. The opener and
    /// resource policies, the features a page uses and where it reports
    /// are the caller's to say.
    pub fn strict() -> Self {
        Self(Some(security::SecurityHeaders::strict()))
    }

    /// The same, a page held to `policy`. Its `frame-ancestors`, where it
    /// has one, is written where who may frame a page is left out, and
    /// stands aside for that choice where it is made.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made either with no constructor, which it
    /// never does.
    pub fn csp(&self, policy: &Csp) -> Result<Self, PhpException> {
        let policy = held(policy.0.as_ref())?.clone();
        self.with(|headers| headers.csp(policy))
    }

    /// The same, a browser asking for this host over TLS alone for
    /// `seconds` from each answer: 0 takes back what it was told before.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `seconds` is below zero.
    pub fn hsts(&self, seconds: i64) -> Result<Self, PhpException> {
        let max_age = Duration::from_secs(number::count(seconds, "a max-age")?);
        self.with(|headers| headers.hsts(max_age))
    }

    /// As `hsts()`, for this host and every host under it.
    ///
    /// # Errors
    ///
    /// As `hsts()`.
    pub fn hsts_with_subdomains(&self, seconds: i64) -> Result<Self, PhpException> {
        let max_age = Duration::from_secs(number::count(seconds, "a max-age")?);
        self.with(|headers| headers.hsts_with_subdomains(max_age))
    }

    /// The same, a page telling others of its address what `policy` says.
    ///
    /// # Errors
    ///
    /// As `csp()`.
    pub fn referrer(&self, policy: ReferrerPolicy) -> Result<Self, PhpException> {
        self.with(|headers| headers.referrer(policy.read()))
    }

    /// The same, a page framed by no page.
    ///
    /// # Errors
    ///
    /// As `csp()`.
    pub fn framed_by_nobody(&self) -> Result<Self, PhpException> {
        self.with(security::SecurityHeaders::framed_by_nobody)
    }

    /// The same, a page framed by pages of its own origin alone.
    ///
    /// # Errors
    ///
    /// As `csp()`.
    pub fn framed_by_own_pages(&self) -> Result<Self, PhpException> {
        self.with(security::SecurityHeaders::framed_by_own_pages)
    }

    /// The same, a page framed by pages of `hosts`, a list of `HostName`s,
    /// alone.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member of `hosts` is no `HostName`.
    pub fn framed_by(&self, hosts: &ZendHashTable) -> Result<Self, PhpException> {
        let hosts = hosts
            .values()
            .map(|host| {
                held_by(
                    host,
                    "each host is a Lunarlight\\Http\\HostName",
                    |host: &HostName| host.0.as_ref(),
                )
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        self.with(|headers| headers.framed_by(hosts))
    }

    /// The same, a page keeping a hold on pages of other origins as
    /// `policy` says.
    ///
    /// # Errors
    ///
    /// As `csp()`.
    pub fn opener(&self, policy: OpenerPolicy) -> Result<Self, PhpException> {
        self.with(|headers| headers.opener(policy.read()))
    }

    /// The same, the answer loaded by the pages `policy` says.
    ///
    /// # Errors
    ///
    /// As `csp()`.
    pub fn resource(&self, policy: ResourcePolicy) -> Result<Self, PhpException> {
        self.with(|headers| headers.resource(policy.read()))
    }

    /// The same, `feature`, such as `camera`, used by no page, this one or
    /// one it frames.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `feature` is no key of a structured field: a
    /// lower-case letter or `*`, then lower-case letters, digits, `_`,
    /// `-`, `.` and `*`.
    pub fn allowing_nobody(&self, feature: &str) -> Result<Self, PhpException> {
        let feature = security::Feature::new(feature).map_err(|refused| named(&refused))?;
        self.with(|headers| headers.allowing_nobody(feature))
    }

    /// The same, `feature` used by this page and the pages of its own
    /// origin it frames, and by the pages of `hosts`, a list of
    /// `HostName`s, over TLS, it frames that are let use it too.
    ///
    /// # Errors
    ///
    /// As `allowingNobody()`, and a `TypeError` where a member of `hosts`
    /// is no `HostName`.
    pub fn allowing_own_origin(
        &self,
        feature: &str,
        hosts: Option<&ZendHashTable>,
    ) -> Result<Self, PhpException> {
        let feature = security::Feature::new(feature).map_err(|refused| named(&refused))?;
        let hosts = hosts
            .into_iter()
            .flat_map(|hosts| hosts.values())
            .map(|host| {
                held_by(
                    host,
                    "each host is a Lunarlight\\Http\\HostName",
                    |host: &HostName| host.0.as_ref(),
                )
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        self.with(|headers| headers.allowing_own_origin(feature, hosts))
    }

    /// The same, `feature` used by this page and any page it frames that
    /// is let use it too.
    ///
    /// # Errors
    ///
    /// As `allowingNobody()`.
    pub fn allowing_anyone(&self, feature: &str) -> Result<Self, PhpException> {
        let feature = security::Feature::new(feature).map_err(|refused| named(&refused))?;
        self.with(|headers| headers.allowing_anyone(feature))
    }

    /// The same, a browser reporting to `endpoint` what is sent to the
    /// group `group`, such as what a policy that says `reportTo()` of it
    /// refused, in place of the endpoint it had. A browser sends no report
    /// to an endpoint over plain HTTP but to this machine.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `group` is no key of a structured field, as
    /// `allowingNobody()` says of a feature.
    pub fn reporting_to(&self, group: &str, endpoint: &Base) -> Result<Self, PhpException> {
        let group =
            lunarlight_http::csp::ReportGroup::new(group).map_err(|refused| named(&refused))?;
        let endpoint = held(endpoint.0.as_ref())?.clone();
        self.with(|headers| headers.reporting_to(group, endpoint))
    }

    /// The same, without `part`.
    ///
    /// # Errors
    ///
    /// As `csp()`.
    pub fn without(&self, part: SecurityPart) -> Result<Self, PhpException> {
        self.with(|headers| headers.without(part.read()))
    }

    /// Each header, its name in lower case and its value, in one order:
    /// `nonce` in the policy where the answer has one, and
    /// `Strict-Transport-Security` where the client's connection is
    /// `encrypted`.
    ///
    /// # Errors
    ///
    /// As `csp()`, and memory for the list.
    pub fn write(
        &self,
        encrypted: bool,
        nonce: Option<&Nonce>,
    ) -> Result<ZBox<ZendHashTable>, PhpException> {
        let nonce = nonce.and_then(|nonce| nonce.0.as_ref());
        pairs(held(self.0.as_ref())?.write(nonce, encrypted))
    }
}

/// Each header the crate wrote, as a list of pairs.
///
/// # Errors
///
/// Memory for the list.
pub(super) fn pairs(
    headers: Vec<(&'static str, String)>,
) -> Result<ZBox<ZendHashTable>, PhpException> {
    listed(
        headers
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value)),
    )
}

/// A limit, by its name: what it allows or what is left of it, and its
/// window where it has one; and the fields of the IETF draft that
/// `Quota::DRAFT` names, which say them.
#[php_class]
#[php(name = "Lunarlight\\Http\\Quota")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Quota(Option<Limit>);

/// What a `Quota` holds.
#[derive(Clone)]
struct Limit {
    name: String,
    count: u64,
    window: Option<Duration>,
}

#[php_impl]
impl Quota {
    /// The version of the draft the fields are written by.
    const DRAFT: &str = quota::DRAFT;

    /// The field that says what is left of a limit.
    const LIMIT: &str = quota::LIMIT;

    /// The field that says what each limit allows.
    const POLICY: &str = quota::POLICY;

    /// The limit `name`, of `count` requests, in a window of
    /// `milliseconds` where it has one.
    ///
    /// # Errors
    ///
    /// A `ValueError` where either number is below zero.
    pub fn __construct(
        name: String,
        count: i64,
        milliseconds: Option<i64>,
    ) -> Result<Self, PhpException> {
        let window = milliseconds
            .map(|milliseconds| number::count(milliseconds, "a window"))
            .transpose()?;
        Ok(Self(Some(Limit {
            name,
            count: number::count(count, "a quota")?,
            window: window.map(Duration::from_millis),
        })))
    }

    /// The value of `RateLimit-Policy` that says what each of `quotas`, a
    /// list of `Quota`s, allows, or `null` where there is none or one
    /// cannot be written: a name that is not printable ASCII, or a number
    /// past 15 digits. Of two of one name, whatever its case, the first is
    /// written.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member of `quotas` is no `Quota`.
    pub fn policies(quotas: &ZendHashTable) -> Result<Option<String>, PhpException> {
        let policies: Vec<quota::Policy> = limits(quotas)?
            .into_iter()
            .map(|limit| {
                let policy = quota::Policy::new(limit.name, limit.count);
                match limit.window {
                    Some(window) => policy.window(window),
                    None => policy,
                }
            })
            .collect();
        Ok(quota::policies(&policies))
    }

    /// The value of `RateLimit` that says what is left of each of
    /// `quotas`, as `policies()` writes its own.
    ///
    /// # Errors
    ///
    /// As `policies()`.
    pub fn standings(quotas: &ZendHashTable) -> Result<Option<String>, PhpException> {
        let standings: Vec<quota::Standing> = limits(quotas)?
            .into_iter()
            .map(|limit| {
                let standing = quota::Standing::new(limit.name, limit.count);
                match limit.window {
                    Some(window) => standing.window(window),
                    None => standing,
                }
            })
            .collect();
        Ok(quota::standings(&standings))
    }
}

/// What each member of `quotas` holds.
///
/// # Errors
///
/// A `TypeError` where one is no `Quota`.
fn limits(quotas: &ZendHashTable) -> Result<Vec<Limit>, PhpException> {
    quotas
        .values()
        .map(|given| {
            held_by(
                given,
                "each quota is a Lunarlight\\Http\\Quota",
                |given: &Quota| given.0.as_ref(),
            )
        })
        .collect()
}
