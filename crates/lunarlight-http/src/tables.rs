//! The bounds, the names and the kinds the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read: each
//! bound a reader keeps to, each media type it names, and the name of
//! every kind of fault and every case, the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::{Value, json};

use crate::base::{self, AuthorityError, Fault as BaseFault};
use crate::cookie::{self, CookieKind, SameSite};
use crate::host::{self, Fault as HostFault};
use crate::jar::{self, JarKind, Scope};
use crate::link::{self, LinkError};
use crate::local::NotHereKind;
use crate::percent::PercentKind;
use crate::proxy::Forwarding;
use crate::range::{self, ByteRangeKind, PartKind};
use crate::structured::{self, StructuredError};
use crate::template::{self, FillError, TemplateError};
use crate::{
    CallKind, CredentialKind, FormKind, HeaderKind, IdempotencyKeyKind, Method, NextPageError,
    Request, SessionKind, TargetKind, UnansweredKind, Untaken, authorization, call, idempotency,
    media, session, target,
};

#[test]
fn the_tables_are_the_constants() {
    let credentials = [CredentialKind::Empty, CredentialKind::Character].map(CredentialKind::name);
    let forms = [FormKind::TooLong, FormKind::TooMany, FormKind::Repeated].map(FormKind::name);
    let headers = [HeaderKind::Name, HeaderKind::Value].map(HeaderKind::name);
    let not_here = [NotHereKind::Host, NotHereKind::Origin].map(NotHereKind::name);
    let percent = [PercentKind::Escape, PercentKind::Text].map(PercentKind::name);
    let forwarding = [Forwarding::Forwarded, Forwarding::XForwardedFor].map(Forwarding::name);
    let methods = [
        Method::Get,
        Method::Head,
        Method::Post,
        Method::Put,
        Method::Patch,
        Method::Delete,
    ]
    .map(Method::as_str);
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "AUTHORIZATION": {
                "MOST_BYTES": authorization::MOST_BYTES,
                "MOST_PARAMETERS": authorization::MOST_PARAMETERS,
            },
            "BASE": base(),
            "CALL": {
                "KINDS": ([CallKind::Status, CallKind::TooLong, CallKind::NotJson].map(CallKind::name)),
                "MOST_SAID": call::MOST_SAID,
            },
            "COOKIE": cookie(),
            "CREDENTIAL_KINDS": credentials,
            "FORM_KINDS": forms,
            "FORWARDING": forwarding,
            "HEADER_KINDS": headers,
            "HOST": host(),
            "IDEMPOTENCY": idempotency(),
            "JAR": jar(),
            "LINK": link(),
            "MEDIA": {
                "FORM": media::FORM,
                "HTML": media::HTML,
                "JSON": media::JSON,
                "MOST_BYTES": media::MOST_BYTES,
                "OCTET_STREAM": media::OCTET_STREAM,
                "PROBLEM": media::PROBLEM,
                "TEXT": media::TEXT,
                "XML": media::XML,
            },
            "METHODS": methods,
            "NEXT_PAGE": next_page(),
            "NOT_HERE_KINDS": not_here,
            "PERCENT_KINDS": percent,
            "RANGE": range(),
            "REQUEST": { "MOST": Request::MOST },
            "SESSION": {
                "HANDED": session::HANDED,
                "KINDS": ([SessionKind::Refused, SessionKind::Unopened].map(SessionKind::name)),
                "SIGNED_OUT": session::SIGNED_OUT,
            },
            "STRUCTURED": structured(),
            "TARGET": target(),
            "TEMPLATE": template(),
            "UNANSWERED_KINDS": UnansweredKind::ALL.map(UnansweredKind::name),
        }))
        .unwrap();
}

/// A base's kinds of fault, an authority's and the name of a URL a service
/// led to.
fn base() -> Value {
    let kinds = [
        BaseFault::Character,
        BaseFault::Scheme,
        BaseFault::Plain,
        BaseFault::Login,
        BaseFault::Host,
        BaseFault::Query,
        BaseFault::Fragment,
    ]
    .map(BaseFault::kind);
    let authority = [AuthorityError::Host, AuthorityError::Port].map(AuthorityError::kind);
    json!({ "AUTHORITY_KINDS": authority, "KINDS": kinds, "LED": base::LED })
}

/// A cookie's bounds, its kinds of fault and how `SameSite` is written.
fn cookie() -> Value {
    let kinds = [CookieKind::Name, CookieKind::Value, CookieKind::Attribute].map(CookieKind::name);
    let same_site = [SameSite::Strict, SameSite::Lax, SameSite::None].map(SameSite::written);
    json!({
        "KINDS": kinds,
        "MOST_BYTES": cookie::MOST_BYTES,
        "MOST_HEADER_BYTES": cookie::MOST_HEADER_BYTES,
        "MOST_MAX_AGE": cookie::MOST_MAX_AGE,
        "SAME_SITE": same_site,
    })
}

/// A host name's bounds and its kinds of fault.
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
        "MOST_BYTES": host::MOST_BYTES,
        "MOST_LABEL_BYTES": host::MOST_LABEL_BYTES,
    })
}

/// An idempotency key's header, its bound and its kinds of fault.
fn idempotency() -> Value {
    let kinds = [
        IdempotencyKeyKind::Empty,
        IdempotencyKeyKind::TooLong,
        IdempotencyKeyKind::Character,
    ]
    .map(IdempotencyKeyKind::name);
    json!({
        "HEADER": idempotency::HEADER,
        "KINDS": kinds,
        "MOST_BYTES": idempotency::MOST_BYTES,
    })
}

/// What a jar keeps by, how many, and why it keeps a cookie not.
fn jar() -> Value {
    let kinds = [
        JarKind::Url,
        JarKind::Character,
        JarKind::TooLong,
        JarKind::Domain,
        JarKind::PublicSuffix,
        JarKind::Secure,
        JarKind::Overwrite,
        JarKind::SameSite,
        JarKind::Prefix,
    ]
    .map(JarKind::name);
    let scopes = [Scope::Origin, Scope::Host].map(Scope::name);
    json!({
        "KINDS": kinds,
        "PER_KEY": jar::PER_KEY,
        "SCOPES": scopes,
        "TOTAL": jar::TOTAL,
    })
}

/// The bounds of links and their kinds of fault.
fn link() -> Value {
    let kinds = [LinkError::TooLong, LinkError::TooMany, LinkError::Malformed].map(LinkError::kind);
    json!({
        "KINDS": kinds,
        "MOST_BYTES": link::MOST_BYTES,
        "MOST_LINKS": link::MOST_LINKS,
        "MOST_PARAMETERS": link::MOST_PARAMETERS,
    })
}

/// Why the next page a response names is not followed, and why one read
/// as written is not taken.
fn next_page() -> Value {
    let links = [LinkError::TooLong, LinkError::TooMany, LinkError::Malformed];
    let kinds = links.map(|refused| NextPageError::Links(refused).kind());
    let elsewhere = NextPageError::Elsewhere(None).kind();
    let untaken = [Untaken::Unreadable, Untaken::Elsewhere(None)];
    json!({
        "KINDS": ([kinds.as_slice(), &[elsewhere]].concat()),
        "UNTAKEN": untaken.iter().map(Untaken::kind).collect::<Vec<_>>(),
    })
}

/// How many ranges a `Range` asks for, why one is not read, and why a
/// part that came back is not the one asked for.
fn range() -> Value {
    let kinds = [
        ByteRangeKind::Unit,
        ByteRangeKind::Malformed,
        ByteRangeKind::Number,
        ByteRangeKind::Backwards,
        ByteRangeKind::Beyond,
        ByteRangeKind::TooMany,
    ]
    .map(ByteRangeKind::name);
    let parts = [
        PartKind::Partial,
        PartKind::Whole,
        PartKind::Unsatisfiable,
        PartKind::Status,
        PartKind::ContentRange,
        PartKind::OtherPart,
    ]
    .map(PartKind::name);
    json!({ "KINDS": kinds, "MOST_RANGES": range::MOST_RANGES, "PART_KINDS": parts })
}

/// The largest integer a structured field holds, and why one is not read.
fn structured() -> Value {
    let kinds = [
        StructuredError::Malformed { at: 0 },
        StructuredError::Unwritable,
    ]
    .map(StructuredError::kind);
    json!({ "KINDS": kinds, "MOST_INTEGER": structured::MOST_INTEGER })
}

/// A target's bound and the rules of its normal form.
fn target() -> Value {
    let kinds = [
        TargetKind::TooLong,
        TargetKind::NotOrigin,
        TargetKind::Segment,
        TargetKind::Character,
        TargetKind::Escape,
        TargetKind::Control,
        TargetKind::NeedlessEscape,
        TargetKind::Text,
        TargetKind::Trimmed,
        TargetKind::EncodedName,
    ]
    .map(TargetKind::name);
    json!({ "KINDS": kinds, "MOST_BYTES": target::MOST_BYTES })
}

/// A template's bound, why one is refused, and why it is not filled.
fn template() -> Value {
    let kinds = [
        TemplateError::TooLong,
        TemplateError::Relative,
        TemplateError::Character,
        TemplateError::EmptySegment,
        TemplateError::DotSegment,
        TemplateError::Unclosed,
        TemplateError::Unopened,
        TemplateError::Nested,
        TemplateError::Name,
        TemplateError::Repeated,
        TemplateError::Adjacent,
    ]
    .map(TemplateError::kind);
    let name = || String::from("id");
    let fill = [
        FillError::Missing { name: name() },
        FillError::Unknown { name: name() },
        FillError::Repeated { name: name() },
        FillError::Empty { name: name() },
        FillError::Dot { name: name() },
        FillError::Base,
    ]
    .map(|error| error.kind());
    json!({ "FILL_KINDS": fill, "KINDS": kinds, "MOST_BYTES": template::MOST_BYTES })
}
