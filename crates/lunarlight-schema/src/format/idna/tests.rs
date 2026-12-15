use super::*;

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

#[test]
fn a_label_in_nfc_is_one_nfc_writes_again() {
    let tables = Tables::get();
    assert!(normalized(tables, &chars("b\u{fc}cher")));
    assert!(!normalized(tables, &chars("bu\u{308}cher")));
    assert!(normalized(tables, &chars("\u{9ac}\u{9be}")));
    assert!(!normalized(tables, &chars("\u{9c7}\u{9be}")));
    // A dot below goes before the marks of a composite, and composes first.
    assert!(!normalized(tables, &chars("\u{1d6}\u{323}")));
    assert!(normalized(tables, &chars("\u{1ee5}\u{308}\u{304}")));
    // Marks out of canonical order are not NFC.
    assert!(!normalized(tables, &chars("a\u{301}\u{323}")));
    assert!(normalized(tables, &chars("\u{1ea1}\u{301}")));
    // A mark before any starter composes with nothing.
    assert!(normalized(tables, &chars("\u{301}\u{301}a")));
    assert!(normalized(tables, &[]));
}

#[test]
fn a_u_label_holds_only_what_rfc_5892_takes() {
    assert!(u_label(&chars("b\u{fc}cher")));
    assert!(!u_label(&chars("B\u{fc}cher")));
    assert!(!u_label(&chars("")));
    assert!(!u_label(&chars("ab--\u{e9}")));
    assert!(!u_label(&chars("\u{301}a")));
    assert!(u_label(&chars("l\u{b7}l")) && !u_label(&chars("l\u{b7}")));
    assert!(!u_label(&chars("a\u{200c}")));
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
}

#[test]
fn an_a_label_is_written_back_as_itself() {
    assert_eq!(a_label("xn--bcher-kva"), Some(chars("b\u{fc}cher")));
    assert_eq!(a_label("XN--BCHER-KVA"), Some(chars("b\u{fc}cher")));
    assert_eq!(a_label("xn--abc-"), None);
    assert_eq!(a_label("xn--"), None);
    assert!(idn_domain("b\u{fc}cher.example") && !idn_domain("B\u{fc}cher.example"));
    assert!(!idn_domain(&"\u{e9}".repeat(60)));
}

#[test]
fn a_name_longer_than_dns_takes_is_refused_before_its_labels_are_read() {
    // Each would take time that grows with the square of its length were
    // it read, and this test would not end: Arabic-Indic digits, KATAKANA
    // MIDDLE DOTs, and runs of marks out of order.
    let digits = "\u{660}".repeat(200_000);
    let dots = format!("\u{30a1}{}", "\u{30fb}".repeat(200_000));
    let marks = format!("a{}", "\u{323}\u{301}".repeat(100_000));
    for text in [&digits, &dots, &marks] {
        assert!(!idn_hostname(text));
        assert!(!idn_domain(text));
        assert!(!idn_hostname(&format!("a.{text}")));
    }
    assert!(!idn_hostname(&"a.".repeat(200_000)));
    assert!(!idn_hostname(&"\u{e9}".repeat(64)));
    assert!(idn_hostname(&"\u{e9}".repeat(10)));
    assert!(!idn_domain(&"\u{e9}".repeat(64)));
}
