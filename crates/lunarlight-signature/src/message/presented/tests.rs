use super::*;
use crate::message::MOST_FIELD_BYTES;

fn with(fields: &[(&str, &str)]) -> Headers {
    Headers::received(fields.iter().copied())
}

const COMPLETE: &str = r#"("@method");created=1;expires=2;keyid="k";tag="app""#;

fn found(fields: &[(&str, &str)], pick: Pick<'_>) -> Result<Presented, CheckError> {
    Presented::find(&with(fields), pick, 1024)
}

#[test]
fn a_signature_is_found_by_its_label_or_its_tag_among_others() {
    let fields = [
        (
            "Signature-Input",
            r#"other=("@method");created=1;tag="else", mine=("@path");created=2;tag="app""#,
        ),
        ("Signature", "other=:AAAA:, mine=:c2ln:"),
    ];
    let by_tag = found(&fields, Pick::Tag("app")).unwrap();
    assert_eq!(by_tag.label(), "mine");
    assert_eq!(by_tag.signature(), b"sig");
    assert_eq!(by_tag.input().components(), &[Component::Path]);
    let by_label = found(&fields, Pick::Label("other")).unwrap();
    assert_eq!(by_label.signature(), [0, 0, 0]);
    assert_eq!(by_label.input().tag(), Some("else"));
    assert_eq!(
        found(&fields, Pick::Label("none")),
        Err(CheckError::Unsigned)
    );
    assert_eq!(found(&fields, Pick::Tag("none")), Err(CheckError::Unsigned));
}

#[test]
fn the_lines_of_each_field_are_read_together() {
    let second = COMPLETE.replace('(', "b=(");
    let fields = [
        ("Signature-Input", r#"a=("@method");tag="x""#),
        ("Signature", "a=:AAAA:"),
        ("Signature-Input", second.as_str()),
        ("Signature", "b=:c2ln:"),
    ];
    let shown = found(&fields, Pick::Label("b")).unwrap();
    assert_eq!(shown.signature(), b"sig");
}

#[test]
fn a_signature_that_cannot_be_read_is_refused_with_why() {
    let input = format!("app={COMPLETE}");
    for (input, signature, refused) in [
        (
            "app=(\"@method\");tag=\"else\"",
            "app=:AAAA:",
            CheckError::Unsigned,
        ),
        ("app=:AAAA:", "app=:AAAA:", CheckError::Unsigned),
        (
            "app=\"@method\";tag=\"app\"",
            "app=:AAAA:",
            CheckError::Unsigned,
        ),
        (
            "App=()",
            "app=:AAAA:",
            CheckError::Malformed {
                field: SIGNATURE_INPUT,
            },
        ),
        (
            r#"app=("@request-target");tag="app""#,
            "app=:AAAA:",
            CheckError::Component,
        ),
        (
            r#"app=("Upper");tag="app""#,
            "app=:AAAA:",
            CheckError::Component,
        ),
        (r#"app=(1);tag="app""#, "app=:AAAA:", CheckError::Component),
        (
            r#"app=();created="1";tag="app""#,
            "app=:AAAA:",
            CheckError::Parameter,
        ),
        (
            &input,
            "app=:AAAA",
            CheckError::Malformed { field: SIGNATURE },
        ),
        (&input, "other=:AAAA:", CheckError::NoSignature),
        (&input, "app=\"text\"", CheckError::NoSignature),
        (&input, "app=(:AAAA:)", CheckError::NoSignature),
    ] {
        let fields = [("signature-input", input), ("signature", signature)];
        assert_eq!(
            found(&fields, Pick::Tag("app")).map(|_| ()),
            Err(refused),
            "{input} / {signature}"
        );
    }
    assert_eq!(
        found(&[("signature", "app=:AAAA:")], Pick::Tag("app")),
        Err(CheckError::Unsigned)
    );
    assert_eq!(
        found(&[("signature-input", &input)], Pick::Tag("app")),
        Err(CheckError::Unsigned)
    );
    assert_eq!(
        found(
            &[("signature-input", ""), ("signature", "app=:AAAA:")],
            Pick::Tag("app")
        ),
        Err(CheckError::Unsigned)
    );
}

#[test]
fn a_signature_field_longer_than_its_bound_is_refused_before_it_is_read() {
    let input = format!("app={COMPLETE}");
    let headers = with(&[("signature-input", &input), ("signature", "app=:c2ln:")]);
    assert!(Presented::find(&headers, Pick::Label("app"), input.len()).is_ok());
    assert_eq!(
        Presented::find(&headers, Pick::Label("app"), input.len() - 1),
        Err(CheckError::TooLong {
            field: SIGNATURE_INPUT,
            most: input.len() - 1
        })
    );
    let split = with(&[
        ("signature-input", "a=()"),
        ("signature-input", "b=()"),
        ("signature", "a=:c2ln:"),
    ]);
    assert!(Presented::find(&split, Pick::Label("a"), 10).is_ok());
    assert_eq!(
        Presented::find(&split, Pick::Label("a"), 9),
        Err(CheckError::TooLong {
            field: SIGNATURE_INPUT,
            most: 9
        })
    );
    let flood = format!("app=:{}:", "A".repeat(MOST_FIELD_BYTES));
    let headers = with(&[("signature-input", &input), ("signature", &flood)]);
    assert_eq!(
        Presented::find(&headers, Pick::Label("app"), MOST_FIELD_BYTES),
        Err(CheckError::TooLong {
            field: SIGNATURE,
            most: MOST_FIELD_BYTES
        })
    );
}

fn shown(created: Option<i64>, expires: Option<i64>, nonce: bool, alg: Option<&str>) -> Presented {
    let mut input = Input::new([Component::Method, Component::TargetUri]);
    if let Some(seconds) = created {
        input = input.with_created(Timestamp::from_second(seconds).unwrap());
    }
    if let Some(seconds) = expires {
        input = input.with_expires(Timestamp::from_second(seconds).unwrap());
    }
    if nonce {
        input = input.with_nonce("n");
    }
    if let Some(alg) = alg {
        input = input.with_alg(alg);
    }
    Presented {
        label: "sig".to_owned(),
        input,
        signature: Vec::new(),
    }
}

const DEMANDED: [Component; 2] = [Component::Method, Component::TargetUri];

fn demands() -> Demands<'static> {
    Demands {
        longest: Some(SignedDuration::from_secs(300)),
        ..Demands::new(&DEMANDED)
    }
}

fn now() -> Timestamp {
    Timestamp::from_second(1000).unwrap()
}

#[test]
fn a_live_signature_covering_what_is_demanded_meets_the_demands() {
    for presented in [
        shown(Some(1000), Some(1300), false, None),
        shown(Some(1060), Some(1360), false, None),
        shown(Some(640), Some(940), false, None),
        shown(Some(640), None, false, None),
        shown(Some(1000), None, false, Some("ed25519")),
    ] {
        let alg = Demands {
            alg: Some("ed25519"),
            ..demands()
        };
        assert_eq!(
            presented
                .meets(&alg, now())
                .map(|met| met.presented() == &presented),
            Ok(true),
            "{presented:?}"
        );
    }
    let everything = Demands {
        nonce: true,
        expires: true,
        ..demands()
    };
    assert_eq!(
        shown(Some(1000), Some(1300), true, None)
            .meets(&everything, now())
            .map(drop),
        Ok(())
    );
    let nothing = Demands {
        created: false,
        longest: None,
        ..Demands::new(&[])
    };
    assert_eq!(
        shown(None, None, false, None)
            .meets(&nothing, now())
            .map(drop),
        Ok(())
    );
    assert_eq!(
        shown(Some(0), Some(999_999), false, None)
            .meets(&nothing, now())
            .map(drop),
        Ok(())
    );
}

#[test]
fn each_failed_demand_is_named() {
    let partial = Presented {
        label: "sig".to_owned(),
        input: Input::new([Component::Method]).with_created(now()),
        signature: Vec::new(),
    };
    let strict = |change: fn(&mut Demands<'static>)| {
        let mut demands = demands();
        change(&mut demands);
        demands
    };
    for (presented, demands, refused) in [
        (
            partial,
            demands(),
            CheckError::Uncovered {
                component: "@target-uri".to_owned(),
            },
        ),
        (
            shown(Some(1000), None, false, Some("rsa-pss-sha512")),
            strict(|demands| demands.alg = Some("ed25519")),
            CheckError::Algorithm,
        ),
        (
            shown(Some(1000), Some(1300), false, None),
            strict(|demands| demands.nonce = true),
            CheckError::Unnonced,
        ),
        (
            shown(None, Some(1300), false, None),
            demands(),
            CheckError::Undated,
        ),
        (
            shown(Some(1000), None, false, None),
            strict(|demands| demands.expires = true),
            CheckError::Unexpiring,
        ),
        (
            shown(Some(1061), Some(1300), false, None),
            demands(),
            CheckError::Early,
        ),
        (
            shown(Some(600), Some(939), false, None),
            demands(),
            CheckError::Expired,
        ),
        (
            shown(Some(1000), Some(1301), false, None),
            demands(),
            CheckError::Lasting,
        ),
        (
            shown(Some(639), None, false, None),
            demands(),
            CheckError::Lasting,
        ),
    ] {
        assert_eq!(presented.meets(&demands, now()).map(drop), Err(refused));
    }
}

#[test]
fn the_default_demands_are_a_creation_time_within_a_minute_and_five_minutes_of_life() {
    let demands = Demands::new(&DEMANDED);
    assert_eq!(demands.components, &DEMANDED);
    assert_eq!(demands.alg, None);
    assert!(!demands.nonce);
    assert!(demands.created);
    assert!(!demands.expires);
    assert_eq!(demands.skew, SignedDuration::from_mins(1));
    assert_eq!(demands.longest, Some(SignedDuration::from_mins(5)));
}

#[test]
fn a_signature_with_no_expiry_is_too_old_for_the_default_demands_after_five_minutes() {
    let demands = Demands::new(&DEMANDED);
    let made = shown(Some(1000), None, false, None);
    let at = |second| Timestamp::from_second(second).unwrap();
    assert_eq!(made.meets(&demands, at(1360)).map(drop), Ok(()));
    assert_eq!(made.meets(&demands, at(1361)), Err(CheckError::Lasting));
}

#[test]
fn every_refusal_has_a_name_and_a_sentence() {
    for (refused, name, sentence) in [
        (
            CheckError::Unsigned,
            "unsigned",
            "the message carries no such signature",
        ),
        (
            CheckError::TooLong {
                field: SIGNATURE,
                most: 10,
            },
            "too_long",
            "the signature field holds more than the 10 bytes read",
        ),
        (
            CheckError::TooLong {
                field: SIGNATURE,
                most: 1,
            },
            "too_long",
            "the signature field holds more than the 1 byte read",
        ),
        (
            CheckError::Malformed {
                field: SIGNATURE_INPUT,
            },
            "malformed",
            "the signature-input field is not a dictionary",
        ),
        (
            CheckError::Component,
            "component",
            "the signature covers a component that is not derived",
        ),
        (
            CheckError::Parameter,
            "parameter",
            "a parameter of the signature is not of its type",
        ),
        (
            CheckError::NoSignature,
            "no_signature",
            "no signature travels under its label",
        ),
        (
            CheckError::Algorithm,
            "algorithm",
            "the signature names another algorithm than its key's",
        ),
        (
            CheckError::Uncovered {
                component: "@method".to_owned(),
            },
            "uncovered",
            "the signature does not cover @method",
        ),
        (
            CheckError::Unnonced,
            "unnonced",
            "the signature carries no nonce",
        ),
        (
            CheckError::Undated,
            "undated",
            "the signature does not say when it was made",
        ),
        (
            CheckError::Unexpiring,
            "unexpiring",
            "the signature does not say when it expires",
        ),
        (
            CheckError::Early,
            "early",
            "the signature was made later than now",
        ),
        (CheckError::Expired, "expired", "the signature has expired"),
        (
            CheckError::Lasting,
            "lasting",
            "the signature lasts longer than allowed",
        ),
    ] {
        assert_eq!(refused.kind(), name);
        assert_eq!(refused.to_string(), sentence);
    }
}
