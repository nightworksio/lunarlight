use super::*;

#[test]
fn a_rule_is_named_by_a_word_of_its_own() {
    for kind in ["taken", "a", "ends_before_start", "at_2", "z9_"] {
        assert!(is_rule_kind(kind), "{kind}");
        assert_eq!(rule_kinds([kind]), Ok(()), "{kind}");
    }
    for kind in [
        "",
        "Taken",
        "address-taken",
        "2_many",
        "_taken",
        "taken ",
        "t\u{e9}",
        "aB",
        "false",
        "type",
        "required",
        "minLength",
    ] {
        assert!(!is_rule_kind(kind), "{kind}");
        let error = rule_kinds(["fine", kind, "type"]).unwrap_err();
        assert_eq!((error.reason(), error.at()), (Kind::Rule, kind));
    }
    assert_eq!(rule_kinds([]), Ok(()));
}
