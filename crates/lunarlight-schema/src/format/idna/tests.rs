use super::*;

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

#[test]
fn an_a_label_is_written_back_as_itself() {
    assert_eq!(a_label("xn--bcher-kva"), Some(chars("b\u{fc}cher")));
    assert!(hostname("xn--bcher-kva.example") && hostname("XN--BCHER-KVA.example"));
    assert!(!hostname("xn--abc-.example") && !hostname("xn--.example"));
    assert!(idn_domain("b\u{fc}cher.example") && !idn_domain("B\u{fc}cher.example"));
    assert!(!idn_domain(&"\u{e9}".repeat(60)));
    // Their A-labels are `xn--`, the `a`s, a `-` and three letters: 63
    // bytes, the most a label holds, and 64.
    assert!(idn_domain(&format!("{}\u{fc}.example", "a".repeat(55))));
    assert!(!idn_domain(&format!("{}\u{fc}.example", "a".repeat(56))));
}

#[test]
fn a_name_with_a_label_written_right_to_left_holds_every_label_to_the_bidi_rule() {
    assert!(idn_hostname("abc1.\u{5d0}1"));
    assert!(!idn_hostname("1abc.\u{5d0}"));
    assert!(!idn_domain("abc.\u{5d0}a"));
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
