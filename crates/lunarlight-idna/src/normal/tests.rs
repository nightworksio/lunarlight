use super::*;

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

#[test]
fn a_label_in_nfc_is_one_nfc_writes_again() {
    assert!(is_nfc(&chars("b\u{fc}cher")));
    assert!(!is_nfc(&chars("bu\u{308}cher")));
    assert!(is_nfc(&chars("\u{9ac}\u{9be}")));
    assert!(!is_nfc(&chars("\u{9c7}\u{9be}")));
    // A dot below goes before the marks of a composite, and composes first.
    assert!(!is_nfc(&chars("\u{1d6}\u{323}")));
    assert!(is_nfc(&chars("\u{1ee5}\u{308}\u{304}")));
    // Marks out of canonical order are not NFC.
    assert!(!is_nfc(&chars("a\u{301}\u{323}")));
    assert!(is_nfc(&chars("\u{1ea1}\u{301}")));
    // A mark before any starter composes with nothing.
    assert!(is_nfc(&chars("\u{301}\u{301}a")));
    assert!(is_nfc(&[]));
}

#[test]
fn nfc_composes_what_it_took_apart() {
    assert_eq!(nfc(&chars("bu\u{308}cher")), chars("b\u{fc}cher"));
    assert_eq!(nfc(&chars("a\u{301}\u{323}")), chars("\u{1ea1}\u{301}"));
    assert_eq!(nfc(&chars("\u{9c7}\u{9be}")), chars("\u{9cb}"));
    // A mark blocked by another of its class stays apart.
    assert_eq!(nfc(&chars("a\u{301}\u{301}")), chars("\u{e1}\u{301}"));
    // A mark composes past one of a lower class that composes with
    // nothing, and not past one of its own class.
    assert_eq!(nfc(&chars("a\u{316}\u{301}")), chars("\u{e1}\u{316}"));
    assert_eq!(nfc(&chars("a\u{305}\u{301}")), chars("a\u{305}\u{301}"));
}

#[test]
fn a_hangul_syllable_is_composed_and_taken_apart_by_arithmetic() {
    // GA is KIYEOK and A; GAG is GA and a trailing KIYEOK.
    assert_eq!(
        syllable('\u{ac00}'),
        Some([Some('\u{1100}'), Some('\u{1161}'), None])
    );
    assert_eq!(
        syllable('\u{ac01}'),
        Some([Some('\u{1100}'), Some('\u{1161}'), Some('\u{11a8}')])
    );
    assert_eq!(syllable('\u{abff}'), None);
    assert_eq!(syllable('\u{d7a4}'), None);
    assert_eq!(nfc(&chars("\u{1100}\u{1161}")), chars("\u{ac00}"));
    assert_eq!(nfc(&chars("\u{1100}\u{1161}\u{11a8}")), chars("\u{ac01}"));
    assert_eq!(nfc(&chars("\u{ac00}\u{11a8}")), chars("\u{ac01}"));
    assert!(is_nfc(&chars("\u{d55c}\u{ae00}")));
    // A syllable that ends in a consonant takes no other, a trailing
    // filler is no consonant, and jamo apart compose with nothing.
    assert_eq!(hangul('\u{ac01}', '\u{11a8}'), None);
    assert_eq!(hangul('\u{ac00}', '\u{11a7}'), None);
    assert_eq!(hangul('\u{ac00}', '\u{11c3}'), None);
    assert_eq!(hangul('\u{1113}', '\u{1161}'), None);
    assert_eq!(hangul('\u{1100}', '\u{1176}'), None);
    assert_eq!(hangul('\u{d7a3}', '\u{11a8}'), None);
    // Past the last syllable, a count of trailing consonants on, is none.
    assert_eq!(hangul('\u{d7a4}', '\u{11a8}'), None);
    // The last leading consonant and the last vowel compose; those past
    // them do not.
    assert_eq!(hangul('\u{1112}', '\u{1175}'), Some('\u{d788}'));
    assert_eq!(hangul('\u{1100}', '\u{1175}'), Some('\u{ae30}'));
    assert_eq!(hangul('\u{1112}', '\u{1161}'), Some('\u{d558}'));
    assert_eq!(
        nfc(&chars("\u{1100}\u{301}\u{1161}")),
        chars("\u{1100}\u{301}\u{1161}")
    );
}

#[test]
fn a_long_run_of_marks_is_put_in_order_in_one_pass() {
    // Were each mark moved past the others one place at a time, this would
    // take time that grows with the square of the run, and not end.
    let marks = format!("a{}", "\u{323}\u{301}".repeat(50_000));
    let ordered = nfc(&chars(&marks));
    assert_eq!(ordered.first(), Some(&'\u{1ea1}'));
    assert_eq!(ordered.len(), 100_000);
}
