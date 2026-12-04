use super::*;
use crate::testing::joined;

fn found(shape: &Shape, text: &str) -> Vec<String> {
    shape
        .found(text.as_bytes())
        .map(|range| text[range].to_owned())
        .collect()
}

fn standard(name: &str) -> Shape {
    Shape::standard()
        .unwrap()
        .into_iter()
        .find(|shape| shape.name() == name)
        .unwrap()
}

#[test]
fn the_first_group_is_what_is_removed() {
    let shape = Shape::new("pin", "pin=([0-9]+)").unwrap();
    assert_eq!(found(&shape, "pin=12 pin= pin=345"), ["12", "345"]);
}

#[test]
fn without_a_group_the_whole_match_is() {
    let shape = Shape::new("pin", "pin=[0-9]+").unwrap();
    assert_eq!(found(&shape, "a pin=12"), ["pin=12"]);
}

#[test]
fn a_group_that_took_no_part_leaves_the_whole_match() {
    let shape = Shape::new("pin", "pin=([0-9]+)|secret").unwrap();
    assert_eq!(found(&shape, "a secret pin=1"), ["secret", "1"]);
}

#[test]
fn nothing_is_not_something_to_remove() {
    let shape = Shape::new("none", "x*").unwrap();
    assert_eq!(found(&shape, "abxxc"), ["xx"]);
}

#[test]
fn a_proof_decides_by_what_would_be_removed() {
    let shape = Shape::new("id", "id [0-9a-z]+")
        .unwrap()
        .proven_by("[0-9]")
        .unwrap();
    assert_eq!(found(&shape, "id card id a1 id"), ["id a1"]);
}

#[test]
fn a_pattern_that_cannot_be_read_is_refused_by_name() {
    let refused = [
        Shape::new("ours", "(").unwrap_err(),
        Shape::new("ours", "a").unwrap().proven_by("[").unwrap_err(),
    ];
    for error in refused {
        assert!(
            matches!(&error, RuleError::Pattern { name, reason } if name == "ours" && reason.contains("unclosed")),
            "{error}"
        );
    }
}

#[test]
fn what_is_random_is_told_from_what_is_a_word() {
    let scheme = standard("scheme");
    for word in [
        "Basic subscription",
        "Basic JavaScript",
        "bearer certificates",
        "Basic 2026-2027",
        "Basic a1b2c3d",
    ] {
        assert!(found(&scheme, word).is_empty(), "{word}");
    }
    for value in ["a1b2c3d4", "dXNlcjpwYXNz", "abcdefg1", "1abcdefg"] {
        assert_eq!(found(&scheme, &format!("bearer {value}")), [value]);
    }
}

#[test]
fn a_login_goes_up_to_the_last_at_sign_of_the_authority() {
    let login = standard("login");
    let cases = [
        ("db://app:pa@ss@host/x@y", vec!["app:pa@ss"]),
        ("db://:pass@host", vec![":pass"]),
        ("http://host:8080/me@x", vec![]),
        ("http://host:8080?me@x", vec![]),
        ("http://host:8080#me@x", vec![]),
        ("ssh://git@host:22/x", vec![]),
        (r#"["http://host:80","me@x"]"#, vec![]),
    ];
    for (text, logins) in cases {
        assert_eq!(found(&login, text), logins, "{text}");
    }
}

#[test]
fn a_shape_stops_where_its_value_does() {
    let aws = standard("aws");
    let id = joined("AK<>IAABCDEFGHIJKLMNO2");
    assert_eq!(found(&aws, &format!("id={id};")), [id]);
    assert_eq!(
        found(&aws, "SLOVAKIAHANDELSMAATSCHAPPIJ 2"),
        Vec::<String>::new()
    );
}
