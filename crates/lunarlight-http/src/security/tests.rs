use super::*;
use crate::base::Plain;
use crate::csp::{Directive, ReportGroup, Source};

/// The value of the header `name` that `headers` write over TLS, where they
/// write one.
fn value(headers: &SecurityHeaders, name: &str) -> Option<String> {
    let mut written = headers.write(None, true).into_iter();
    written
        .find(|(held, _)| *held == name)
        .map(|(_, value)| value)
}

#[test]
fn the_strict_set_is_the_default_and_says_hsts_over_tls_alone() {
    let strict = SecurityHeaders::strict();
    assert_eq!(strict, SecurityHeaders::default());
    let policy = "default-src 'self'; script-src 'self' 'nonce-AAAAAAAAAAAAAAAAAAAAAA=='; \
                  style-src 'self' 'nonce-AAAAAAAAAAAAAAAAAAAAAA=='; object-src 'none'; \
                  base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
    let nonce = Nonce::of([0; 16]);
    let expected = [
        ("content-security-policy", policy.to_owned()),
        ("strict-transport-security", "max-age=31536000".to_owned()),
        ("x-content-type-options", "nosniff".to_owned()),
        ("referrer-policy", "same-origin".to_owned()),
        ("x-frame-options", "DENY".to_owned()),
    ];
    assert_eq!(strict.write(Some(&nonce), true), expected);
    let plain = strict.write(Some(&nonce), false);
    let names: Vec<&str> = plain.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "content-security-policy",
            "x-content-type-options",
            "referrer-policy",
            "x-frame-options"
        ]
    );
}

#[test]
fn each_part_left_out_takes_its_header_alone() {
    let strict = SecurityHeaders::strict();
    let left = |part| {
        let written = strict.clone().without(part).write(None, true);
        written
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>()
    };
    let every: Vec<&str> = strict
        .write(None, true)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let but = |name: &str| -> Vec<&str> {
        let kept = every.iter().copied();
        kept.filter(|held| *held != name).collect()
    };
    assert_eq!(left(SecurityPart::Hsts), but("strict-transport-security"));
    assert_eq!(left(SecurityPart::Nosniff), but("x-content-type-options"));
    assert_eq!(left(SecurityPart::Referrer), but("referrer-policy"));
    assert_eq!(left(SecurityPart::Framing), but("x-frame-options"));
    let unframed = strict.clone().without(SecurityPart::Framing);
    let policy = value(&unframed, "content-security-policy").unwrap();
    assert!(!policy.contains("frame-ancestors"), "{policy}");
    // Who may frame a page is said without the rest of the policy.
    let unheld = strict.clone().without(SecurityPart::Csp);
    assert_eq!(
        value(&unheld, "content-security-policy").as_deref(),
        Some("frame-ancestors 'none'")
    );
    let neither = unheld.without(SecurityPart::Framing);
    assert_eq!(value(&neither, "content-security-policy"), None);
    let empty = unframed.csp(Csp::new());
    assert_eq!(value(&empty, "content-security-policy"), None);
}

#[test]
fn a_policy_and_who_may_frame_a_page_are_one_header() {
    let csp = Csp::new().set(Directive::DefaultSrc, [Source::Https]);
    let headers = SecurityHeaders::strict().csp(csp);
    let host = |name| HostName::new(name).unwrap();
    let policy = |headers: &SecurityHeaders| value(headers, "content-security-policy").unwrap();
    let options = |headers: &SecurityHeaders| value(headers, "x-frame-options");

    let own = headers.clone().framed_by_own_pages();
    assert_eq!(policy(&own), "default-src https:; frame-ancestors 'self'");
    assert_eq!(options(&own).as_deref(), Some("SAMEORIGIN"));
    let nobody = own.framed_by_nobody();
    assert_eq!(
        policy(&nobody),
        "default-src https:; frame-ancestors 'none'"
    );
    assert_eq!(options(&nobody).as_deref(), Some("DENY"));
    let hosts = headers.framed_by([host("A.example"), host("b.example.")]);
    assert_eq!(
        policy(&hosts),
        "default-src https:; frame-ancestors a.example b.example"
    );
    assert_eq!(options(&hosts), None);
}

#[test]
fn hsts_and_the_referrer_are_written_as_they_are_set() {
    let hsts = |headers: SecurityHeaders| value(&headers, "strict-transport-security").unwrap();
    let strict = SecurityHeaders::strict;
    let age = Duration::from_millis(60_999);
    assert_eq!(hsts(strict().hsts(age)), "max-age=60");
    assert_eq!(
        hsts(strict().hsts_with_subdomains(age)),
        "max-age=60; includeSubDomains"
    );
    let whole = strict().hsts_with_subdomains(age).hsts(Duration::ZERO);
    assert_eq!(hsts(whole), "max-age=0");
    for (policy, name) in [
        (Referrer::NoReferrer, "no-referrer"),
        (Referrer::SameOrigin, "same-origin"),
        (Referrer::StrictOrigin, "strict-origin"),
        (
            Referrer::StrictOriginWhenCrossOrigin,
            "strict-origin-when-cross-origin",
        ),
    ] {
        let headers = strict().referrer(policy);
        assert_eq!(value(&headers, "referrer-policy").as_deref(), Some(name));
    }
}

/// The feature `name`.
fn feature(name: &str) -> Feature {
    Feature::new(name).unwrap()
}

/// The report group `name`.
fn group(name: &str) -> ReportGroup {
    ReportGroup::new(name).unwrap()
}

/// The endpoint `url`.
fn endpoint(url: &str) -> Base {
    Base::endpoint(url, Plain::Refused).unwrap()
}

/// The set with a part of each kind the strict set leaves to the caller.
fn full() -> SecurityHeaders {
    SecurityHeaders::strict()
        .opener(OpenerPolicy::SameOriginAllowPopups)
        .resource(ResourcePolicy::SameSite)
        .allowing_nobody(feature("camera"))
        .allowing_own_origin(
            feature("geolocation"),
            [HostName::new("Maps.Example").unwrap()],
        )
        .allowing_anyone(feature("fullscreen"))
        .allowing_own_origin(feature("payment"), [])
        .reporting_to(group("csp"), endpoint("https://r.example/csp?a=b"))
        .reporting_to(group("default"), endpoint("https://r.example/all"))
}

#[test]
fn the_parts_the_strict_set_leaves_to_the_caller_follow_its_own() {
    let written = full().write(None, true);
    let names: Vec<&str> = written.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "content-security-policy",
            "strict-transport-security",
            "x-content-type-options",
            "referrer-policy",
            "x-frame-options",
            "cross-origin-opener-policy",
            "cross-origin-resource-policy",
            "permissions-policy",
            "reporting-endpoints",
        ]
    );
    let value = |name| value(&full(), name).unwrap();
    assert_eq!(
        value("cross-origin-opener-policy"),
        "same-origin-allow-popups"
    );
    assert_eq!(value("cross-origin-resource-policy"), "same-site");
    assert_eq!(
        value("permissions-policy"),
        "camera=(), geolocation=(self \"https://maps.example\"), fullscreen=*, payment=(self)"
    );
    assert_eq!(
        value("reporting-endpoints"),
        "csp=\"https://r.example/csp?a=b\", default=\"https://r.example/all\""
    );
    assert_eq!(quoted(r#"a"b\c"#), r#""a\"b\\c""#);
    for part in [
        SecurityPart::Opener,
        SecurityPart::Resource,
        SecurityPart::Permissions,
        SecurityPart::Reporting,
    ] {
        let every = full().write(None, true);
        let left = full().without(part).write(None, true);
        assert_eq!(left.len(), every.len() - 1, "{part:?}");
    }
    assert_eq!(
        full()
            .without(SecurityPart::Opener)
            .without(SecurityPart::Resource)
            .without(SecurityPart::Permissions)
            .without(SecurityPart::Reporting),
        SecurityHeaders::strict()
    );
}

#[test]
fn a_feature_or_a_group_said_again_keeps_its_place_and_takes_the_last() {
    let headers = SecurityHeaders::strict()
        .allowing_anyone(feature("camera"))
        .allowing_nobody(feature("usb"))
        .allowing_own_origin(feature("camera"), [])
        .reporting_to(group("a"), endpoint("https://a.example/"))
        .reporting_to(group("b"), endpoint("https://b.example/"))
        .reporting_to(group("a"), endpoint("https://c.example/"));
    assert_eq!(
        value(&headers, "permissions-policy").as_deref(),
        Some("camera=(self), usb=()")
    );
    assert_eq!(
        value(&headers, "reporting-endpoints").as_deref(),
        Some("a=\"https://c.example/\", b=\"https://b.example/\"")
    );
}

#[test]
fn each_opener_and_resource_policy_is_written_by_its_name() {
    for (policy, name) in [
        (OpenerPolicy::SameOrigin, "same-origin"),
        (
            OpenerPolicy::SameOriginAllowPopups,
            "same-origin-allow-popups",
        ),
        (OpenerPolicy::NoopenerAllowPopups, "noopener-allow-popups"),
        (OpenerPolicy::UnsafeNone, "unsafe-none"),
    ] {
        let headers = SecurityHeaders::strict().opener(policy);
        assert_eq!(policy.name(), name);
        assert_eq!(
            value(&headers, "cross-origin-opener-policy").as_deref(),
            Some(name)
        );
    }
    for (policy, name) in [
        (ResourcePolicy::SameOrigin, "same-origin"),
        (ResourcePolicy::SameSite, "same-site"),
        (ResourcePolicy::CrossOrigin, "cross-origin"),
    ] {
        let headers = SecurityHeaders::strict().resource(policy);
        assert_eq!(policy.name(), name);
        assert_eq!(
            value(&headers, "cross-origin-resource-policy").as_deref(),
            Some(name)
        );
    }
}

#[test]
fn a_feature_is_held_to_the_grammar_of_a_key() {
    for kept in ["camera", "*", "a.b_c-d*0"] {
        assert_eq!(Feature::new(kept).unwrap().as_str(), kept);
    }
    for refused in ["", "Camera", "0a", "-a", "a b", "a=b", "a,b"] {
        assert_eq!(Feature::new(refused), Err(NameError), "{refused:?}");
    }
}

#[test]
fn who_may_frame_a_page_stands_in_for_the_policy_s_own_where_it_is_said() {
    let csp = Csp::new()
        .set(Directive::FrameAncestors, [Source::SelfOnly])
        .set(Directive::DefaultSrc, [Source::SelfOnly]);
    let headers = SecurityHeaders::strict().csp(csp);
    assert_eq!(
        value(&headers, "content-security-policy").as_deref(),
        Some("default-src 'self'; frame-ancestors 'none'")
    );
    let own = headers.without(SecurityPart::Framing);
    assert_eq!(
        value(&own, "content-security-policy").as_deref(),
        Some("frame-ancestors 'self'; default-src 'self'")
    );
    assert_eq!(value(&own, "x-frame-options"), None);
}
