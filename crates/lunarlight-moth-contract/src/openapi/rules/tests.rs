use lunarlight_json::{Options, parse};

use super::*;

/// The kinds the problem of the members `members` says.
fn read(members: &str) -> Vec<String> {
    let document = parse(members, &Options::new()).unwrap();
    ruled_by(document.root())
        .iter()
        .map(|kind| kind.raw().to_owned())
        .collect()
}

/// The members of a problem whose places are each of the reason `reason`.
fn placed(reason: &str) -> String {
    format!(r#"{{"errors": {{"items": {{"properties": {{"reason": {reason}}}}}}}}}"#)
}

#[test]
fn a_reason_is_any_text_and_the_kinds_of_the_rules_are_named_beside_it() {
    assert_eq!(reason(&[]).compact(), r#"{"type":"string"}"#);
    let kinds = ["a".to_owned(), "b".to_owned()];
    let written = reason(&kinds).compact();
    assert_eq!(
        written,
        r#"{"anyOf":[{"enum":["a","b"]},{"type":"string"}]}"#
    );
    assert_eq!(read(&placed(&written)), [r#""a""#, r#""b""#]);
}

#[test]
fn a_reason_of_no_kinds_and_a_problem_of_no_place_name_none() {
    for members in [
        "{}".to_owned(),
        placed(r#"{"type": "string"}"#),
        placed(r#"{"anyOf": [{"type": "string"}]}"#),
    ] {
        assert_eq!(read(&members), Vec::<String>::new(), "{members}");
    }
}
