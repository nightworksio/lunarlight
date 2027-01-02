//! The `Signature` header read within its bounds, and written.

use lunarlight_http::Headers;

use super::*;
use crate::cavage::tests::{SIGNED, sent};

fn read(value: &str) -> Result<Presented, CheckError> {
    super::read(value, Bounds::new())
}

const MALFORMED: CheckError = CheckError::Malformed { field: SIGNATURE };

#[test]
fn a_header_not_in_its_form_is_malformed() {
    for signature in [
        "",
        " ",
        "keyId",
        "keyId=",
        r#"keyId="ana"#,
        r#"keyId="ana""#,
        r#"signature="AAE=""#,
        r#"keyId="a",keyId="b",headers="date",signature="AAE=""#,
        r#"keyId="",headers="date",signature="AAE=""#,
        r#"keyId="a",headers="date",signature="!!""#,
        r#"keyId="a",headers="date",signature="AAE""#,
        r#"keyId="a",headers="date",signature="""#,
        r#"keyId="a" headers="date",signature="AAE=""#,
        r#"keyId="a"headers="date",signature="AAE=""#,
        r#"keyId="a",signature="AAE=" x"#,
        r#"="a",signature="AAE=""#,
        r#"key-id="a",keyId="a",signature="AAE=""#,
        r#"keyId="a",,signature="AAE=""#,
        r#"keyId="a",signature="AAE=",created="#,
        r#"keyId="a",signature="AAE=",created=1 2"#,
        r#"keyId="a",signature="AAE=",created=1=2"#,
        r#"keyId="a",signature="AAE=",created=1"2""#,
        r#"keyId="a",signature="AAE=",created=soon"#,
        r#"keyId="a",signature="AAE=",created=-1"#,
        r#"keyId="a",signature="AAE=",created=1."#,
        r#"keyId="a",signature="AAE=",created=.5"#,
        r#"keyId="a",signature="AAE=",created=1.x"#,
        r#"keyId="a",signature="AAE=",created=1.2.3"#,
        r#"keyId="a",signature="AAE=",created=99999999999999999999"#,
        r#"keyId="a",signature="AAE=",created=9223372036854775807"#,
        r#"keyId="a",signature="AAE=",expires=soon"#,
        r#"keyId="a",signature="AAE=",headers="da:te""#,
        r#"keyId="a",signature="AAE=",headers="date h\u{e9}""#,
    ] {
        assert_eq!(read(signature), Err(MALFORMED), "{signature}");
    }
}

#[test]
fn parameters_are_apart_by_commas_with_space_around_them() {
    assert_eq!(
        parameters(r#" keyId = "a" ,	algorithm="b",created=12 , expires = "13",x=y,"#),
        Some(vec![
            ("keyId", "a"),
            ("algorithm", "b"),
            ("created", "12"),
            ("expires", "13"),
            ("x", "y"),
        ])
    );
    // A quoted value ends at the next quote, and a backslash is itself.
    assert_eq!(
        parameters(r#"keyId="a\",b="c""#),
        Some(vec![("keyId", r"a\"), ("b", "c")])
    );
    assert_eq!(
        parameters(r#"keyId="a, b=c""#),
        Some(vec![("keyId", "a, b=c")])
    );
    assert_eq!(parameters("a=1"), Some(vec![("a", "1")]));
    // A bare value is not empty and holds no quote, `=` or space.
    for refused in ["a=", "a= ,b=1", "a=b c", "a=b\tc", "a=b\"c", "a=b=c"] {
        assert_eq!(parameters(refused), None, "{refused:?}");
    }
    assert_eq!(parameters(""), None);
    assert_eq!(parameters(" \t"), None);
}

#[test]
fn every_parameter_the_draft_names_is_read_and_any_other_passed_over() {
    let presented = read(
        r#"keyId="k 1",algorithm="hs2019",created=1800000000,expires="1800000300.5",headers="(request-target) (created)  (expires) Host",opaque="x",signature="AAEC""#,
    )
    .unwrap();
    let input = presented.input();
    assert_eq!(input.key_id(), "k 1");
    assert_eq!(input.algorithm(), Some(AlgorithmName::Hs2019));
    assert_eq!(
        input.covered(),
        ["(request-target)", "(created)", "(expires)", "host"]
    );
    assert_eq!(
        input.created().map(jiff::Timestamp::as_second),
        Some(1_800_000_000)
    );
    assert_eq!(
        input.expires().map(jiff::Timestamp::as_second),
        Some(1_800_000_300)
    );
    assert_eq!(presented.signature(), [0, 1, 2]);
    let unnamed = read(r#"keyId="k",signature="AAE=""#).unwrap();
    assert_eq!(unnamed.input().algorithm(), None);
    assert_eq!(unnamed.input().covered(), ["date"]);
    let made = read(r#"keyId="k",created=1,signature="AAE=""#).unwrap();
    assert_eq!(made.input().covered(), ["(created)"]);
}

#[test]
fn an_algorithm_or_a_name_the_draft_does_not_know_is_refused() {
    for algorithm in ["rsa-sha1", "ed25519", "", "HS2019"] {
        let signature = SIGNED.replace("rsa-sha256", algorithm);
        assert_eq!(read(&signature), Err(CheckError::Algorithm), "{algorithm}");
    }
    for named in AlgorithmName::ALL {
        let signature = SIGNED.replace("rsa-sha256", named.name());
        assert_eq!(
            read(&signature).map(|presented| presented.input().algorithm()),
            Ok(Some(named))
        );
    }
    let signature = SIGNED.replace("host", "(algorithm)");
    assert_eq!(read(&signature), Err(CheckError::Component));
    assert_eq!(
        read(r#"keyId="k",headers="",signature="AAE=""#),
        Err(CheckError::Nothing)
    );
    assert_eq!(
        read(r#"keyId="k",headers="  ",signature="AAE=""#),
        Err(CheckError::Nothing)
    );
}

#[test]
fn a_header_is_read_within_its_bounds() {
    let exact = Bounds {
        most: SIGNED.len(),
        covered: 4,
    };
    assert!(super::read(SIGNED, exact).is_ok());
    assert_eq!(
        super::read(
            SIGNED,
            Bounds {
                most: SIGNED.len() - 1,
                ..exact
            }
        ),
        Err(CheckError::TooLong {
            most: SIGNED.len() - 1
        })
    );
    assert_eq!(
        super::read(
            SIGNED,
            Bounds {
                covered: 3,
                ..exact
            }
        ),
        Err(CheckError::TooMany { most: 3 })
    );
    // Blank names do not count toward the most a signature may cover.
    let padded = SIGNED.replace("date digest", &format!("date{}digest", " ".repeat(20)));
    assert!(read(&padded).is_ok());
    let extra = ["x-extra"; 12].join(" ");
    let most = SIGNED.replace("date digest", &format!("date digest {extra}"));
    assert_eq!(
        read(&most).map(|presented| presented.input().covered().len()),
        Ok(16)
    );
    let over = SIGNED.replace("date digest", &format!("date digest {extra} x-extra"));
    assert_eq!(read(&over), Err(CheckError::TooMany { most: 16 }));
}

#[test]
fn the_signature_is_found_in_the_one_header_of_its_name() {
    let headers = sent(SIGNED);
    assert_eq!(Presented::find(&headers, Bounds::new()), read(SIGNED));
    assert_eq!(Presented::read(SIGNED, Bounds::new()), read(SIGNED));
    assert_eq!(
        Presented::find(&Headers::new(), Bounds::new()),
        Err(CheckError::Unsigned)
    );
    let mut twice = sent(SIGNED);
    twice.add("signature", SIGNED.into());
    assert_eq!(Presented::find(&twice, Bounds::new()), Err(MALFORMED));
    let tight = Bounds {
        most: 8,
        covered: 16,
    };
    assert_eq!(
        Presented::find(&headers, tight),
        Err(CheckError::TooLong { most: 8 })
    );
}

#[test]
fn a_header_is_written_as_it_is_read() {
    let made = "2027-01-15T08:00:00Z".parse().unwrap();
    let plain = Input::new("https://a.example/key#1", ["(request-target)", "Host"]);
    assert_eq!(
        plain.header(&[0, 1]).as_deref(),
        Ok(r#"keyId="https://a.example/key#1",headers="(request-target) host",signature="AAE=""#)
    );
    let full = Input::new("k", [CREATED, "(expires)", "date"])
        .with_algorithm(AlgorithmName::Hs2019)
        .with_created(made)
        .with_expires(made + jiff::SignedDuration::from_mins(5));
    let header = full.header(&[0, 1, 2]).unwrap();
    assert_eq!(
        header,
        r#"keyId="k",algorithm="hs2019",created=1800000000,expires=1800000300,headers="(created) (expires) date",signature="AAEC""#
    );
    let again = read(&header).unwrap();
    assert_eq!(again.input(), &full);
    assert_eq!(again.signature(), [0, 1, 2]);
    assert_eq!(read(&plain.header(&[9]).unwrap()).unwrap().input(), &plain);
}

#[test]
fn a_header_that_cannot_be_read_back_is_not_written() {
    for key_id in ["", "a\"b", "a\nb", "h\u{e9}", "a\u{7f}"] {
        assert_eq!(
            Input::new(key_id, ["date"]).header(&[1]),
            Err(CheckError::KeyId),
            "{key_id:?}"
        );
    }
    assert!(Input::new(" ~", ["date"]).header(&[1]).is_ok());
    assert_eq!(
        Input::new("k", [""; 0]).header(&[1]),
        Err(CheckError::Nothing)
    );
    assert_eq!(
        Input::new("k", ["(nonce)"]).header(&[1]),
        Err(CheckError::Component)
    );
    assert_eq!(Input::new("k", ["a b"]).header(&[1]), Err(MALFORMED));
}
