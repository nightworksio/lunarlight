use super::*;

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

#[test]
fn a_u_label_holds_only_what_rfc_5892_takes() {
    assert!(u_label(&chars("b\u{fc}cher")));
    assert!(!u_label(&chars("B\u{fc}cher")));
    assert!(!u_label(&chars("")));
    assert!(!u_label(&chars("ab--\u{e9}")));
    // A hyphen in the third place or the fourth alone is taken.
    assert!(u_label(&chars("ab-\u{e9}")) && u_label(&chars("abc-\u{e9}")));
    assert!(!u_label(&chars("-\u{e9}")) && !u_label(&chars("\u{e9}-")));
    assert!(!u_label(&chars("\u{301}a")));
    assert!(u_label(&chars("l\u{b7}l")) && !u_label(&chars("l\u{b7}")));
    assert!(!u_label(&chars("a\u{200c}")));
    assert!(!u_label(&chars("bu\u{308}cher")));
}

#[test]
fn each_character_taken_by_its_rule_is_taken_where_the_rule_holds() {
    // KERAIA before Greek, GERESH after Hebrew, KATAKANA MIDDLE DOT beside
    // kana, and Arabic-Indic digits of one kind.
    assert!(u_label(&chars("\u{375}\u{3b1}")) && !u_label(&chars("\u{375}a")));
    assert!(u_label(&chars("\u{5d0}\u{5f3}")) && !u_label(&chars("a\u{5f3}")));
    assert!(u_label(&chars("\u{30a1}\u{30fb}")) && !u_label(&chars("a\u{30fb}")));
    assert!(u_label(&chars("\u{628}\u{660}")) && !u_label(&chars("\u{660}\u{6f0}")));
    assert!(u_label(&chars("\u{628}\u{6f0}")));
    // A joiner after a virama, and a non-joiner between two that join.
    assert!(u_label(&chars("\u{915}\u{94d}\u{200d}")));
    assert!(u_label(&chars("\u{628}\u{200c}\u{628}")));
    assert!(!u_label(&chars("\u{628}\u{200d}\u{628}")));
    assert!(u_label(&chars("\u{628}\u{64b}\u{200c}\u{64b}\u{627}")));
    assert!(!u_label(&chars("\u{627}\u{200c}\u{628}")));
}

#[test]
fn every_joiner_of_a_label_is_held_to_its_rule() {
    assert!(joiners(&chars("abc")));
    assert!(joiners(&chars("\u{915}\u{94d}\u{200c}")));
    assert!(joiners(&chars("\u{628}\u{200c}\u{628}")));
    assert!(!joiners(&chars("a\u{200d}")));
    assert!(!joiners(&chars("\u{200c}")));
    assert!(!joiners(&chars("\u{628}\u{200c}\u{628}\u{200c}")));
}

#[test]
fn a_name_with_a_label_written_right_to_left_holds_every_label_to_the_bidi_rule() {
    let labels =
        |names: &[&str]| -> Vec<Vec<char>> { names.iter().map(|name| chars(name)).collect() };
    assert!(bidi_domain(&labels(&["1abc", "example"])));
    assert!(!bidi_domain(&labels(&["1abc", "\u{5d0}"])));
    assert!(bidi_domain(&labels(&["abc1", "\u{5d0}1"])));
    assert!(!bidi_domain(&labels(&["abc", "\u{5d0}a"])));
    assert!(!bidi_domain(&labels(&["\u{5d0}-"])));
    assert!(bidi_domain(&labels(&["\u{5d0}\u{5b0}"])));
    assert!(!bidi_domain(&labels(&["\u{660}"])));
    assert!(!bidi_domain(&labels(&["a\u{5d0}"])));
    assert!(!bidi_domain(&labels(&["\u{5d0}1\u{660}"])));
    // A space is of a class the rule takes in no label.
    assert!(!bidi_domain(&labels(&["\u{5d0} \u{5d0}"])));
    assert!(!bidi_domain(&labels(&["a b", "\u{5d0}"])));
}

#[test]
fn an_a_label_is_written_back_as_itself() {
    assert_eq!(a_label("xn--bcher-kva"), Some(chars("b\u{fc}cher")));
    assert_eq!(a_label("XN--BCHER-KVA"), Some(chars("b\u{fc}cher")));
    assert_eq!(a_label("xn--abc-"), None);
    assert_eq!(a_label("xn--"), None);
    assert_eq!(a_label("bcher-kva"), None);
    assert_eq!(a_label("xn--bcher-kva!"), None);
}
