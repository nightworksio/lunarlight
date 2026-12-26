use std::time::Duration;

use super::*;

const SINCE: &str = "2026-06-30T00:00:00Z";
const SUNSET: &str = "2027-06-30T00:00:00Z";

#[test]
fn a_retirement_says_only_what_is_decided() {
    let bare = Retirement::read(SINCE, None).unwrap();
    assert_eq!(bare.write(), [("deprecation", "@1782777600".to_owned())]);
    assert_eq!(bare.since().to_string(), SINCE);
    assert_eq!(bare.sunset(), None);
    assert_eq!((bare.successor(), bare.documentation()), (None, None));
    let whole = Retirement::read(SINCE, Some(SUNSET))
        .and_then(|bare| bare.followed_by("https://api.example/v2"))
        .and_then(|one| one.explained_at("/docs#v2"))
        .unwrap();
    let link =
        r#"<https://api.example/v2>; rel="successor-version", </docs#v2>; rel="deprecation""#;
    assert_eq!(
        whole.write(),
        [
            ("deprecation", "@1782777600".to_owned()),
            ("sunset", "Wed, 30 Jun 2027 00:00:00 GMT".to_owned()),
            ("link", link.to_owned()),
        ]
    );
    assert_eq!(whole.sunset().unwrap().to_string(), SUNSET);
    assert_eq!(whole.successor(), Some("https://api.example/v2"));
    assert_eq!(whole.documentation(), Some("/docs#v2"));
    let explained = bare.explained_at("/docs").unwrap();
    let expected = ("link", r#"</docs>; rel="deprecation""#.to_owned());
    assert_eq!(explained.write().last(), Some(&expected));
}

#[test]
fn a_moment_is_a_timestamp_from_1970_on_and_kept_to_its_second() {
    let read = |since| Retirement::read(since, None).map(|read| read.since().as_second());
    assert_eq!(read("1970-01-01T00:00:00Z"), Ok(0));
    assert_eq!(read("1970-01-01T00:00:01.999Z"), Ok(1));
    assert_eq!(
        read("1969-12-31T23:59:59.999Z"),
        Err(RetirementError::Moment)
    );
    assert_eq!(read("2026-06-30"), Err(RetirementError::Moment));
    let sunset = Retirement::read(SINCE, Some("soon"));
    assert_eq!(sunset, Err(RetirementError::Moment));
}

#[test]
fn a_route_goes_no_earlier_than_it_is_deprecated() {
    assert_eq!(
        Retirement::read(SUNSET, Some(SINCE)),
        Err(RetirementError::Order)
    );
    assert!(Retirement::read(SINCE, Some(SINCE)).is_ok());
}

#[test]
fn a_target_that_would_end_its_link_is_refused() {
    let route = Retirement::read(SINCE, None).unwrap();
    for target in [
        "",
        "/a b",
        "/a>; rel=x",
        "/a<",
        "/a\"",
        "/a\r\nx: y",
        "/\u{e9}",
    ] {
        let followed = route.clone().followed_by(target);
        assert_eq!(followed, Err(RetirementError::Target), "{target:?}");
        let explained = route.clone().explained_at(target);
        assert_eq!(explained, Err(RetirementError::Target), "{target:?}");
    }
}

#[test]
fn a_route_is_over_from_the_second_it_goes() {
    let route = Retirement::read(SINCE, Some(SUNSET)).unwrap();
    let at = |seconds| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
    assert!(!route.is_over(at(1_814_313_599)));
    assert!(route.is_over(at(1_814_313_600)));
    assert!(route.is_over(at(1_814_313_601)));
    assert!(
        !Retirement::read(SINCE, None)
            .unwrap()
            .is_over(at(1_814_313_600))
    );
}

#[test]
fn each_error_is_its_kind_and_a_sentence() {
    let every = [
        (RetirementError::Moment, "moment", "RFC 3339"),
        (RetirementError::Order, "order", "before it is deprecated"),
        (RetirementError::Target, "target", "a link's target"),
    ];
    for (error, kind, says) in every {
        assert_eq!(error.kind(), kind);
        assert!(error.to_string().contains(says), "{error}");
    }
}
