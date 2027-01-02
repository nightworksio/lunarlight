//! The bounds, the names and the kinds the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read: each
//! bound a reader keeps to, each media type it names, and the name of
//! every kind of fault and every case, the same in every language.

use core::ops::Range;
use core::time::Duration;

use jiff::Timestamp;
use lunarlight_idna::host::Fault as HostFault;
use lunarlight_testkit::every;
use lunarlight_testkit::tables::Tables;
use serde_json::{Value, json};

use crate::base::{self, AuthorityError, Fault as BaseFault};
use crate::caching::{self, CacheControlError, CacheDirective};
use crate::conditional::{self, Weighed};
use crate::cookie::{self, CookieKind, SameSite};
use crate::csp::Directive;
use crate::jar::{self, JarKind, Scope};
use crate::link::{self, LinkError};
use crate::local::NotHereKind;
use crate::multipart::{self, MultipartKind};
use crate::percent::PercentKind;
use crate::proxy::{self, Forwarding};
use crate::quota;
use crate::range::{self, ByteRangeKind, PartKind};
use crate::security::{self, OpenerPolicy, Referrer, ResourcePolicy, SecurityPart};
use crate::structured::{self, StructuredError};
use crate::template::{self, FillError, TemplateError};
use crate::{
    CallKind, CredentialKind, FormKind, HeaderKind, IdempotencyKeyKind, Method, NextPageError,
    QueryReading, Refusal, Request, RetirementError, SessionKind, ShownHeaders, ShownHeadersError,
    TargetKind, UnansweredKind, UnconnectedKind, Untaken, authorization, call, coding, form,
    idempotency, media, session, target,
};

#[test]
fn the_tables_are_the_constants() {
    let credentials = every!(CredentialKind: Empty, Character).map(CredentialKind::name);
    let forms = every!(FormKind: TooLong, TooMany, Repeated).map(FormKind::name);
    let headers = every!(HeaderKind: Name, Value).map(HeaderKind::name);
    let not_here = every!(NotHereKind: Host, Origin).map(NotHereKind::name);
    let percent = every!(PercentKind: Escape, Text).map(PercentKind::name);
    let forwarding = every!(Forwarding: Forwarded, XForwardedFor).map(Forwarding::name);
    // `ALL` is public, so it is held to the list that names every kind.
    let unanswered = every!(UnansweredKind: Unsendable, Refused, Unconnected, Broken, TimedOut);
    assert_eq!(UnansweredKind::ALL, unanswered);
    let unconnected = every!(UnconnectedKind: TimedOut, Untrusted, Other);
    assert_eq!(UnconnectedKind::ALL, unconnected);
    let retirement = every!(RetirementError: Moment, Order, Target).map(RetirementError::kind);
    let methods = every!(Method: Get, Head, Post, Put, Patch, Delete).map(Method::as_str);
    let refusals = every!(
        Refusal: Unauthorized,
        Quota,
        RateLimited,
        Overloaded,
        TooLarge,
        Gone,
        ServerError,
        Rejected
    )
    .map(Refusal::name);
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "AUTHORIZATION": {
                "MOST_BYTES": authorization::MOST_BYTES,
                "MOST_PARAMETERS": authorization::MOST_PARAMETERS,
            },
            "BASE": base(),
            "CACHING": caching(),
            "CALL": {
                "KINDS": (every!(CallKind: Status, TooLong, NotJson).map(CallKind::name)),
                "MOST_SAID": call::MOST_SAID,
            },
            "CODING": {
                "ACCEPT_ENCODING": coding::ACCEPT_ENCODING,
                "GZIP": coding::GZIP,
                "IDENTITY": coding::IDENTITY,
                "MOST_CODINGS": coding::MOST_CODINGS,
            },
            "CONDITIONAL": conditional(),
            "COOKIE": cookie(),
            "CREDENTIAL_KINDS": credentials,
            "DATE": date(),
            "WITHHELD": {
                "ADDRESSES": crate::withheld::ADDRESSES,
                "ADDRESS_LAST_WORDS": crate::withheld::ADDRESS_LAST_WORDS,
                "HEADERS": crate::withheld::HEADERS,
                "NAMED": crate::withheld::NAMED,
                "OPEN_ENDS": crate::withheld::OPEN_ENDS,
                "OPEN_KEYS": crate::withheld::OPEN_KEYS,
                "OPEN_WORDS": crate::withheld::OPEN_WORDS,
                "PROTOCOL_NAMES": crate::withheld::PROTOCOL_NAMES,
                "SCHEMES": crate::withheld::SCHEMES,
                "WORDS": crate::withheld::WORDS,
            },
            "FORM": form_limits(),
            "FORM_KINDS": forms,
            "FORWARDING": forwarding,
            "HEADER_KINDS": headers,
            "HOST": host(),
            "IDEMPOTENCY": idempotency(),
            "JAR": jar(),
            "LINK": link(),
            "MEDIA": media(),
            "METHODS": methods,
            "MULTIPART": multipart(),
            "NEXT_PAGE": next_page(),
            "NOT_HERE_KINDS": not_here,
            "PERCENT_KINDS": percent,
            "PROXY": {
                "END_TO_END": proxy::END_TO_END,
                "HOP_BY_HOP": proxy::HOP_BY_HOP,
            },
            "QUOTA": quota(),
            "RANGE": range(),
            "REFUSALS": refusals,
            "REQUEST": { "MOST": Request::MOST },
            "RETIREMENT_KINDS": retirement,
            "SECURITY": security(),
            "SESSION": {
                "HANDED": session::HANDED,
                "KINDS": (every!(SessionKind: Refused, Unopened).map(SessionKind::name)),
                "SIGNED_OUT": session::SIGNED_OUT,
            },
            "SHOWN": {
                "KINDS": (every!(ShownHeadersError: Name, Credential).map(ShownHeadersError::kind)),
                "STANDARD": ShownHeaders::STANDARD.names().collect::<Vec<_>>(),
            },
            "STRUCTURED": structured(),
            "TARGET": target(),
            "TEMPLATE": template(),
            "UNANSWERED_KINDS": unanswered.map(UnansweredKind::name),
            "UNCONNECTED_KINDS": unconnected.map(UnconnectedKind::name),
        }))
        .unwrap();
}

/// The media types the crate names, and the bounds one is read within.
fn media() -> Value {
    json!({
        "FORM": media::FORM,
        "HTML": media::HTML,
        "JSON": media::JSON,
        "MOST_BYTES": media::MOST_BYTES,
        "MOST_NAME_BYTES": media::MOST_NAME_BYTES,
        "MOST_PARAMETERS": media::MOST_PARAMETERS,
        "OCTET_STREAM": media::OCTET_STREAM,
        "PROBLEM": media::PROBLEM,
        "TEXT": media::TEXT,
        "XML": media::XML,
    })
}

/// A base's kinds of fault, an authority's and the name of a URL a service
/// led to.
fn base() -> Value {
    let kinds = every!(
        BaseFault: Character,
        HostNotAscii,
        Scheme,
        Plain,
        Login,
        Host,
        Query,
        Fragment
    )
    .map(BaseFault::kind);
    let authority = every!(AuthorityError: Host, Port).map(AuthorityError::kind);
    json!({ "AUTHORITY_KINDS": authority, "KINDS": kinds, "LED": base::LED })
}

/// The names of the days of the week, from Monday, and of the months an
/// HTTP date is written with, read from what the crate writes, so that a twin
/// writes a date from them alone. The 1st of January 2001 was a Monday, and
/// the days 31 apart from the 1st of January 2000 fall one in each month.
fn date() -> Value {
    let named = |second: i64, at: Range<usize>| -> String {
        let date = crate::write_http_date(Timestamp::from_second(second).unwrap()).unwrap();
        date.get(at).unwrap().to_owned()
    };
    let weekdays: Vec<String> = (978_307_200..)
        .step_by(86_400)
        .take(7)
        .map(|day| named(day, 0..3))
        .collect();
    let months: Vec<String> = (946_684_800..)
        .step_by(31 * 86_400)
        .take(12)
        .map(|month| named(month, 8..11))
        .collect();
    json!({ "MONTHS": months, "WEEKDAYS": weekdays })
}

/// A cookie's bounds, its kinds of fault and how `SameSite` is written.
fn cookie() -> Value {
    let kinds = every!(CookieKind: Name, Value, Attribute).map(CookieKind::name);
    let same_site = every!(SameSite: Strict, Lax, None).map(SameSite::written);
    json!({
        "KINDS": kinds,
        "MOST_BYTES": cookie::MOST_BYTES,
        "MOST_HEADER_BYTES": cookie::MOST_HEADER_BYTES,
        "MOST_MAX_AGE": cookie::MOST_MAX_AGE,
        "SAME_SITE": same_site,
    })
}

/// What a form is read within, where a caller asks for no other limits.
fn form_limits() -> Value {
    let limits = form::Limits::new();
    json!({ "LIMITS": { "bytes": limits.most_bytes(), "fields": limits.most_fields() } })
}

/// A host name's bounds and its kinds of fault.
///
/// The faults are idna's, which may gain one, so they are listed here as
/// http reads names and not matched on: a fault of a rule http does not
/// ask for is no kind of http's.
fn host() -> Value {
    let kinds = [
        HostFault::Empty,
        HostFault::TooLong,
        HostFault::EmptyLabel,
        HostFault::LabelTooLong,
        HostFault::Character,
        HostFault::Hyphen,
        HostFault::Numeric,
    ]
    .map(HostFault::kind);
    json!({
        "KINDS": kinds,
        "MOST_BYTES": lunarlight_idna::host::MOST_BYTES,
        "MOST_LABEL_BYTES": lunarlight_idna::host::MOST_LABEL_BYTES,
    })
}

/// An idempotency key's header, its bound and its kinds of fault.
fn idempotency() -> Value {
    let kinds = every!(IdempotencyKeyKind: Empty, TooLong, Character).map(IdempotencyKeyKind::name);
    json!({
        "HEADER": idempotency::HEADER,
        "KINDS": kinds,
        "MOST_BYTES": idempotency::MOST_BYTES,
    })
}

/// What a jar keeps by, how many, and why it keeps a cookie not.
fn jar() -> Value {
    let kinds = every!(JarKind:
        Url,
        Character,
        TooLong,
        Domain,
        PublicSuffix,
        Secure,
        Overwrite,
        SameSite,
        Prefix,
    )
    .map(JarKind::name);
    let scopes = every!(Scope: Origin, Host).map(Scope::name);
    json!({
        "KINDS": kinds,
        "PER_KEY": jar::PER_KEY,
        "SCOPES": scopes,
        "TOTAL": jar::TOTAL,
    })
}

/// The bounds of links and their kinds of fault.
fn link() -> Value {
    let kinds = every!(LinkError: TooLong, TooMany, Malformed).map(LinkError::kind);
    json!({
        "KINDS": kinds,
        "MOST_BYTES": link::MOST_BYTES,
        "MOST_LINKS": link::MOST_LINKS,
        "MOST_PARAMETERS": link::MOST_PARAMETERS,
    })
}

/// A form in parts: its media type, its bounds and why one is not read.
fn multipart() -> Value {
    let kinds = every!(MultipartKind:
        TooLong,
        Unopened,
        Delimiter,
        AfterClose,
        TooMany,
        HeaderTooLong,
        Header,
        Disposition,
        NameTooLong,
        PartTooLong,
        Unclosed,
        Repeated,
    )
    .map(MultipartKind::name);
    json!({
        "KINDS": kinds,
        "MEDIA": multipart::MEDIA,
        "MOST_BOUNDARY_BYTES": multipart::MOST_BOUNDARY_BYTES,
        "LIMITS": {
            "bytes": multipart::BYTES,
            "header_bytes": multipart::HEADER_BYTES,
            "name_bytes": multipart::NAME_BYTES,
            "parts": multipart::PARTS,
            "part_bytes": multipart::PART_BYTES,
        },
    })
}

/// Why the next page a response names is not followed, and why one read
/// as written is not taken.
fn next_page() -> Value {
    // A reason is one for each fault of the links, and one more for a page
    // elsewhere; the match names each of its own with no wildcard, as
    // `every!` does.
    let kinds: Vec<_> = every!(LinkError: TooLong, TooMany, Malformed)
        .map(NextPageError::Links)
        .into_iter()
        .chain([NextPageError::Elsewhere(None)])
        .map(|reason| match reason {
            NextPageError::Links(_) | NextPageError::Elsewhere(_) => reason.kind(),
        })
        .collect();
    let untaken = every!(Untaken: Unreadable, Elsewhere(None));
    json!({
        "KINDS": kinds,
        "UNTAKEN": untaken.iter().map(Untaken::kind).collect::<Vec<_>>(),
    })
}

/// The version of the draft a limit's fields are written by, and their
/// names.
fn quota() -> Value {
    json!({ "DRAFT": quota::DRAFT, "LIMIT": quota::LIMIT, "POLICY": quota::POLICY })
}

/// How many ranges a `Range` asks for, why one is not read, and why a
/// part that came back is not the one asked for.
fn range() -> Value {
    let kinds = every!(ByteRangeKind: Unit, Malformed, Number, Backwards, Beyond, TooMany)
        .map(ByteRangeKind::name);
    let parts = every!(PartKind: Partial, Whole, Unsatisfiable, Status, ContentRange, OtherPart)
        .map(PartKind::name);
    json!({ "KINDS": kinds, "MOST_RANGES": range::MOST_RANGES, "PART_KINDS": parts })
}

/// The most seconds a directive names, the names of every directive and of
/// each two that contradict, and why a `Cache-Control` is not made.
fn caching() -> Value {
    let directives = every!(
        CacheDirective: Public,
        Private,
        NoStore,
        NoCache,
        NoTransform,
        MustRevalidate,
        ProxyRevalidate,
        MustUnderstand,
        Immutable,
        MaxAge(Duration::ZERO),
        SharedMaxAge(Duration::ZERO),
        StaleWhileRevalidate(Duration::ZERO),
        StaleIfError(Duration::ZERO),
    )
    .map(CacheDirective::name);
    let kinds = every!(
        CacheControlError: Empty,
        Repeated { name: "public" },
        Contradiction { one: "public", other: "private" },
    )
    .map(CacheControlError::kind);
    json!({
        "CONTRADICTIONS": caching::CONTRADICTIONS,
        "DIRECTIVES": directives,
        "KINDS": kinds,
        "MOST_SECONDS": caching::MOST_SECONDS,
    })
}

/// The headers a condition is written in, those a `304` leaves out, and
/// what a request's conditions come to.
fn conditional() -> Value {
    let weighed = every!(Weighed: Holds, NotModified, Failed).map(Weighed::name);
    json!({
        "FIELDS": conditional::FIELDS,
        "OF_A_BODY": conditional::OF_A_BODY,
        "WEIGHED": weighed,
    })
}

/// How long a browser asks for a site over TLS alone unless told another,
/// and the names of a policy's directives, of the parts of the security
/// headers, of the referrer policies, of the opener policies and of the
/// resource policies.
fn security() -> Value {
    let directives = every!(
        Directive: DefaultSrc,
        ScriptSrc,
        StyleSrc,
        ImgSrc,
        FontSrc,
        ConnectSrc,
        MediaSrc,
        ObjectSrc,
        FrameSrc,
        WorkerSrc,
        ManifestSrc,
        BaseUri,
        FormAction,
        FrameAncestors,
    )
    .map(Directive::name);
    let parts = every!(
        SecurityPart: Csp,
        Hsts,
        Nosniff,
        Referrer,
        Framing,
        Opener,
        Resource,
        Permissions,
        Reporting,
    )
    .map(SecurityPart::name);
    let openers = every!(
        OpenerPolicy: SameOrigin,
        SameOriginAllowPopups,
        NoopenerAllowPopups,
        UnsafeNone,
    )
    .map(OpenerPolicy::name);
    let resources =
        every!(ResourcePolicy: SameOrigin, SameSite, CrossOrigin).map(ResourcePolicy::name);
    let referrers = every!(
        Referrer: NoReferrer,
        SameOrigin,
        StrictOrigin,
        StrictOriginWhenCrossOrigin,
    )
    .map(Referrer::name);
    json!({
        "DIRECTIVES": directives,
        "HSTS_SECONDS": security::HSTS_SECONDS,
        "OPENERS": openers,
        "PARTS": parts,
        "REFERRERS": referrers,
        "RESOURCES": resources,
    })
}

/// The largest integer a structured field holds, and why one is not read.
fn structured() -> Value {
    let kinds = every!(StructuredError: Malformed { at: 0 }, Unwritable).map(StructuredError::kind);
    json!({ "KINDS": kinds, "MOST_INTEGER": structured::MOST_INTEGER })
}

/// A target's bound and the rules of its normal form.
fn target() -> Value {
    let kinds = every!(TargetKind:
        TooLong,
        NotOrigin,
        Segment,
        Character,
        Escape,
        Control,
        NeedlessEscape,
        Text,
        Trimmed,
        EncodedName,
    )
    .map(TargetKind::name);
    let readings = every!(QueryReading: Strict, AsWritten).map(QueryReading::name);
    json!({
        "KINDS": kinds,
        "MOST_BYTES": target::MOST_BYTES,
        "QUERY_READINGS": readings,
    })
}

/// A template's bound, why one is refused, and why it is not filled.
fn template() -> Value {
    let kinds = every!(TemplateError:
        TooLong,
        Relative,
        Character,
        EmptySegment,
        DotSegment,
        Unclosed,
        Unopened,
        Nested,
        Name,
        Repeated,
        Adjacent,
        Rest,
    )
    .map(TemplateError::kind);
    let name = || String::from("id");
    let fill = every!(FillError:
        Missing { name: name() },
        Unknown { name: name() },
        Repeated { name: name() },
        Empty { name: name() },
        Dot { name: name() },
        Base,
    )
    .map(|error| error.kind());
    json!({ "FILL_KINDS": fill, "KINDS": kinds, "MOST_BYTES": template::MOST_BYTES })
}
