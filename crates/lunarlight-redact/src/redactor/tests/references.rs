//! What is left where a secret is named and not held: a name under a key of
//! the references, and a value handed.

use super::*;

fn referring() -> Redactor {
    Redactor::builder()
        .references(Keys::none().named(&["secret"]))
        .build()
        .unwrap()
}

#[test]
fn a_name_under_a_key_of_the_references_is_left() {
    let advice =
        "token = { secret = \"SERVER_TOKEN\" }\n<secret>S3_KEY</secret> --secret A_2 --verbose";
    assert_eq!(
        standard().text(advice),
        advice
            .replace("SERVER_TOKEN", "[REDACTED]")
            .replace("S3_KEY", "[REDACTED]")
            .replace("A_2", "[REDACTED]")
    );
    assert!(matches!(referring().text(advice), Cow::Borrowed(_)));
    let value = json!({ "secret": "SERVER_TOKEN", "password": "SERVER_TOKEN" });
    assert_eq!(
        cleaned(&referring(), value),
        json!({ "secret": "SERVER_TOKEN", "password": "[REDACTED]" })
    );
}

#[test]
fn a_value_dressed_as_a_name_goes() {
    let redactor = Redactor::builder()
        .references(Keys::none().named(&["secret"]))
        .known(known(&["SWORDFISH"]))
        .build()
        .unwrap();
    for value in [
        "kX9fQ2mZ<>7vB4nR8t",
        "QWERTYUIOPASDFGHJKLZ",
        "JBSWY3DP<>EHPK3PXP",
        "SWORDFISH",
    ] {
        let value = joined(value);
        let line = format!("secret = \"{value}\"");
        assert_eq!(redactor.text(&line), "secret = \"[REDACTED]\"", "{value}");
        let mut value = json!({ "secret": value });
        redactor.value(&mut value).unwrap();
        assert_eq!(value, json!({ "secret": "[REDACTED]" }));
    }
    assert_eq!(
        redactor.text("client_secret = \"SERVER_TOKEN\""),
        "client_secret = \"[REDACTED]\""
    );
}

#[test]
fn a_marker_that_names_a_secret_is_left_with_its_scheme() {
    let shown = "Authorization: Bearer [REDACTED:SERVER_TOKEN]\nX-Api-Key: [REDACTED:API_KEY]";
    assert_eq!(
        standard().text(shown),
        "Authorization: [REDACTED]\nX-Api-Key: [REDACTED]"
    );
    let names = Redactor::builder()
        .references(Keys::none())
        .build()
        .unwrap();
    assert!(matches!(names.text(shown), Cow::Borrowed(_)));
    let mut value = json!({ "authorization": "Bearer [REDACTED:SERVER_TOKEN]" });
    names.value(&mut value).unwrap();
    assert_eq!(
        value,
        json!({ "authorization": "Bearer [REDACTED:SERVER_TOKEN]" })
    );
    for glued in [
        "Authorization: Bearer [REDACTED:A]abc123def456",
        "token=\"abc123def456 [REDACTED:A]\"",
        "Authorization: Bearer [REDACTED:AKIA<>IOSFODNN7EXAMPLE]",
    ] {
        let glued = joined(glued);
        assert_ne!(names.text(&glued), glued);
    }
}

#[test]
fn a_value_handed_is_left_where_it_stands_alone() {
    let redactor = Redactor::builder()
        .known(known(&["t0ken5ecret5"]))
        .build()
        .unwrap();
    let handing = redactor.handing(&known(&["t0ken5ecret5"])).unwrap();
    assert!(!handing.shares(&redactor));
    let text = "token: t0ken5ecret5, xt0ken5ecret5, t0ken5ecret5=";
    assert_eq!(
        handing.text(text),
        "token: t0ken5ecret5, x[REDACTED], [REDACTED]="
    );
    assert_eq!(
        redactor.text(text),
        "token: [REDACTED], x[REDACTED], [REDACTED]="
    );
    let mut value = json!({ "token": "t0ken5ecret5", "api_key": "xt0ken5ecret5" });
    handing.value(&mut value).unwrap();
    assert_eq!(
        value,
        json!({ "token": "t0ken5ecret5", "api_key": "[REDACTED]" })
    );
    // Handing again hands these, and none of the others.
    let other = handing.handing(&known(&["other"])).unwrap();
    assert_eq!(other.text("t0ken5ecret5"), "[REDACTED]");
}

#[test]
fn a_take_that_reaches_past_a_value_handed_goes_whole() {
    let handing = standard().handing(&known(&["abc123def456"])).unwrap();
    assert_eq!(
        handing.text("token=\"abc123def456 and more\""),
        "token=\"[REDACTED]\""
    );
    assert_eq!(
        handing.text("Authorization: Bearer abc123def456"),
        "Authorization: Bearer abc123def456"
    );
}

#[test]
fn a_stream_with_a_value_handed_answers_as_the_text_does_wherever_it_is_cut() {
    let redactor = Redactor::builder()
        .keys(Keys::none())
        .shapes(Vec::new())
        .known(known(&["ab"]))
        .build()
        .unwrap()
        .handing(&known(&["ab"]))
        .unwrap();
    let text = "xab ab\nab yab";
    let whole = redactor.text(text);
    assert_eq!(whole, "x[REDACTED] ab\nab y[REDACTED]");
    for at in 0..=text.len() {
        let mut stream = redactor.stream();
        let (first, second) = text.as_bytes().split_at(at);
        let mut out = stream.push(first);
        out.extend(stream.push(second));
        out.extend(stream.finish());
        assert_eq!(String::from_utf8(out).unwrap(), whole, "cut at {at}");
    }
}

#[test]
fn a_known_value_within_a_marker_that_names_a_secret_goes() {
    let redactor = Redactor::builder()
        .references(Keys::none())
        .known(known(&["SWORDFISH"]))
        .build()
        .unwrap();
    assert!(
        !redactor
            .text("X-Api-Key: [REDACTED:SWORDFISH]")
            .contains("SWORDFISH")
    );
}

#[test]
fn a_private_key_goes_whole_whatever_is_handed() {
    let end = joined("-----END RSA PRIV<>ATE KEY-----");
    let key = joined(
        "read:\n-----BEGIN RSA PRIV<>ATE KEY-----\nbm90IGEgcmVh<>bCBrZXkgYnV0<>IG1hZGUgdXA=\nQUI=\n",
    ) + &end
        + "\nnext";
    let handing = standard().handing(&known(&[&end])).unwrap();
    assert_eq!(handing.text(&key), "read:\n[REDACTED]\nnext");
}
