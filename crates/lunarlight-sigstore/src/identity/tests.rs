use super::*;
use crate::Bundle;
use crate::testing::BUNDLE;

fn takes(pattern: &str, text: &str) -> bool {
    Rule::like(pattern).unwrap().takes(text)
}

#[test]
fn each_claim_is_the_next_extension_after_the_issuers() {
    for (number, claim) in (9..).zip(Claim::ALL) {
        assert_eq!(claim.oid(), format!("1.3.6.1.4.1.57264.1.{number}"));
    }
}

#[test]
fn each_kind_of_subject_has_a_name_of_its_own() {
    let names = SubjectKind::ALL.map(SubjectKind::name);
    assert_eq!(names, ["address", "uri", "username"]);
}

#[test]
fn an_exact_rule_takes_its_text_alone() {
    let rule = Rule::exactly("https://a.example/*");
    assert!(rule.takes("https://a.example/*"));
    assert!(!rule.takes("https://a.example/b"));
    assert!(!rule.takes("https://A.example/*"));
}

#[test]
fn a_pattern_takes_a_part_of_a_uri_and_never_two() {
    let release = "https://code.example/acme/*/release.yml@refs/tags/*";
    assert!(takes(
        release,
        "https://code.example/acme/app/release.yml@refs/tags/v1"
    ));
    assert!(!takes(
        release,
        "https://code.example/acme/a/b/release.yml@refs/tags/v1"
    ));
    assert!(!takes(
        release,
        "https://code.example/acme/app/release.yml@refs/tags/v1/x"
    ));
    assert!(!takes(
        release,
        "https://code.example/other/app/release.yml@refs/tags/v1"
    ));
    assert!(!takes(
        release,
        "https://code_example/acme/app/release.yml@refs/tags/v1"
    ));
    assert!(!takes("https://a.example/**", "https://a.example/b/c"));
    assert!(takes("v?", "v1"));
    assert!(!takes("v?", "v12"));
}

#[test]
fn a_pattern_that_holds_nobody_to_anything_is_refused() {
    let refused = |pattern: &str| Rule::like(pattern).unwrap_err().reason();
    for pattern in ["", "*", "**", "*/*", "?*", "/"] {
        assert_eq!(refused(pattern), Kind::Rule, "{pattern}");
    }
    let long = "a".repeat(lunarlight_glob::MOST_BYTES + 1);
    assert_eq!(refused(&long), Kind::Rule);
    assert!(Rule::like(&long[1..]).is_ok());
}

#[test]
fn a_rule_shows_what_it_holds_to() {
    assert_eq!(format!("{:?}", Rule::exactly("a")), r#"Exactly("a")"#);
    assert_eq!(format!("{:?}", Rule::like("a*").unwrap()), r#"Like("a*")"#);
}

#[test]
fn an_identity_is_held_to_its_issuer_its_name_and_each_claim() {
    let identity = Identity {
        issuer: "issuer".to_owned(),
        subject: "subject".to_owned(),
        kind: SubjectKind::Uri,
        claims: vec![
            (Claim::BuildTrigger, "push".to_owned()),
            (Claim::RunnerEnvironment, "hosted".to_owned()),
        ],
    };
    assert_eq!(identity.issuer(), "issuer");
    assert_eq!(identity.subject(), "subject");
    assert_eq!(identity.subject_kind(), SubjectKind::Uri);
    assert_eq!(identity.claim(Claim::RunnerEnvironment), Some("hosted"));
    assert_eq!(identity.claim(Claim::TokenSubject), None);

    let expected =
        |issuer: &str, subject: &str| Expected::new(Rule::exactly(issuer), Rule::exactly(subject));
    let held = |expected: &Expected| expected.hold(&identity);
    let right = expected("issuer", "subject");
    assert_eq!(held(&right), Ok(()));
    assert_eq!(held(&expected("other", "subject")), Err(Kind::Issuer));
    assert_eq!(held(&expected("issuer", "other")), Err(Kind::Subject));

    let pushed = right.claiming(Claim::BuildTrigger, Rule::exactly("push"));
    assert_eq!(held(&pushed), Ok(()));
    let both = pushed
        .clone()
        .claiming(Claim::RunnerEnvironment, Rule::exactly("own"));
    assert_eq!(held(&both), Err(Kind::Claim));
    let unsaid = pushed.claiming(Claim::TokenSubject, Rule::exactly("push"));
    assert_eq!(held(&unsaid), Err(Kind::Claim));
}

#[test]
fn an_issuer_that_cannot_be_read_is_not_sought_in_the_older_extension() {
    let published = Bundle::from_json(BUNDLE.as_bytes()).unwrap().certificate;
    assert!(published.extension(ISSUER_AS_TEXT).is_some());
    assert!(Identity::of(&published).is_some());
    // The extension's own object identifier, its `OCTET STRING`, and in it a
    // `UTF8String`, made a `PrintableString`.
    let oid = [0x2b, 6, 1, 4, 1, 0x83, 0xbf, 0x30, 1, 8, 0x04];
    let mut der = published.der().to_vec();
    let at = der.windows(oid.len()).position(|window| window == oid);
    let tag = at.unwrap() + oid.len() + 1;
    assert_eq!(der[tag], 0x0c);
    der[tag] = 0x13;
    let changed = Certificate::read(&der).unwrap();
    assert_eq!(Identity::of(&changed), None);
}
