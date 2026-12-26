use std::time::Duration;

use lunarlight_testkit::exchange::response;

use super::*;

#[test]
fn a_success_is_read_whole() {
    let ok = response(200, &[], "{}");
    assert_eq!(checked(&ok).unwrap(), b"{}");
    let cut = response(200, &[], "{}").within(1);
    let refused = checked(&cut).unwrap_err();
    assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, Some(1)));
    assert_eq!(
        refused.to_string(),
        "the registry's answer is longer than is read, which is 1 byte"
    );
    // An answer read within no limit names none.
    let unbound = Response {
        body: None,
        ..response(200, &[], "{}")
    };
    let refused = checked(&unbound).unwrap_err();
    assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, None));
    assert_eq!(
        refused.to_string(),
        "the registry's answer is longer than is read"
    );
    assert_eq!(checked(&ok).map(|_| ()), Ok(()));
    let refusal = checked(&response(404, &[], "")).unwrap_err();
    assert_eq!(refusal.most(), None);
}

#[test]
fn a_struct_is_read_from_an_object_alone() {
    #[derive(Debug, Deserialize)]
    struct Named {
        name: String,
    }
    assert_eq!(json::<Named>(br#"{"name":"a"}"#).unwrap().name, "a");
    assert_eq!(
        json::<Named>(br#"["a"]"#).unwrap_err().reason(),
        Kind::Malformed
    );
    assert_eq!(json::<Named>(b"{").unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_refusal_keeps_what_each_registry_says_in_its_own_shape() {
    let said = |status, body: &str| {
        let error = refused(&response(status, &[], body));
        (
            error.reason(),
            error.status(),
            error.said().map(|said| said.as_str().to_owned()),
        )
    };
    assert_eq!(
        said(404, r#"{"error":"Not found"}"#),
        (Kind::Answered, Some(404), Some("Not found".to_owned()))
    );
    assert_eq!(
        said(403, r#"{"errors":[{"detail":"We require a User-Agent."}]}"#),
        (
            Kind::Forbidden,
            Some(403),
            Some("We require a User-Agent.".to_owned())
        )
    );
    assert_eq!(
        said(401, r#"{"message":"unauthorized","errinfo":{}}"#),
        (
            Kind::Unauthorized,
            Some(401),
            Some("unauthorized".to_owned())
        )
    );
    assert_eq!(
        said(401, r#"{"detail":"Incorrect authentication credentials"}"#).2,
        Some("Incorrect authentication credentials".to_owned())
    );
    for quiet in [
        "",
        "[]",
        r#"{"message":7}"#,
        r#"{"error":"  "}"#,
        r#"{"errors":[]}"#,
    ] {
        assert_eq!(
            said(500, quiet),
            (Kind::Answered, Some(500), None),
            "{quiet}"
        );
    }
    let long = format!(r#"{{"error":"{}"}}"#, "x".repeat(MOST_SAID * 2));
    let kept = said(400, &long).2.unwrap();
    assert!(
        kept.chars().count() <= MOST_SAID.saturating_add(1),
        "{kept}"
    );
}

#[test]
fn a_rate_limit_says_how_long_to_wait() {
    let limited = refused(&response(429, &[("Retry-After", "30")], ""));
    assert_eq!(limited.reason(), Kind::RateLimited);
    assert_eq!(limited.retry_after(), Some(Duration::from_secs(30)));
    let spent = refused(&response(403, &[("X-RateLimit-Remaining", "0")], ""));
    assert_eq!(spent.reason(), Kind::RateLimited);
    assert_eq!(spent.retry_after(), None);
}
