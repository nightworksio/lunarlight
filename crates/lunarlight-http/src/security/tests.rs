use super::*;
use crate::csp::{Directive, Source};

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
    assert!(!policy.contains(ANCESTORS), "{policy}");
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
