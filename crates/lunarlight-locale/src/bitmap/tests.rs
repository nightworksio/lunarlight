use super::*;

/// `aaa`, `aac`, `aaf`, `aah` and `aba`: `a` is 1010, `5` is 0101, and the
/// `2` is the seventh digit, whose third bit is the 27th word.
const BITMAP: &str = "a5000020";

#[test]
fn a_word_is_held_where_its_bit_is_set() {
    for word in ["aaa", "aac", "aaf", "aah", "aba"] {
        assert!(holds(BITMAP, word), "{word}");
    }
    for word in ["aab", "aad", "aae", "aag", "aai", "abb", "abc"] {
        assert!(!holds(BITMAP, word), "{word}");
    }
}

#[test]
fn a_word_beyond_the_bitmap_is_not_held() {
    assert!(!holds(BITMAP, "baa"));
    assert!(!holds(BITMAP, "zzz"));
    assert_eq!(rank(BITMAP, "zzz"), None);
}

#[test]
fn what_is_not_three_lower_case_letters_is_not_held() {
    let all = "f".repeat(26 * 26 * 26 / 4);
    assert!(holds(&all, "zzz"));
    for word in ["", "aa", "aaaa", "AAA", "a1a", "a{a", "a`a", "aé"] {
        assert!(!holds(&all, word), "{word}");
        assert_eq!(rank(&all, word), None, "{word}");
    }
}

#[test]
fn a_digit_that_is_not_hexadecimal_holds_nothing() {
    assert!(!holds("g0", "aaa"));
    assert_eq!(rank("g0", "aaa"), None);
}

#[test]
fn a_word_is_ranked_by_the_bits_set_before_its_own() {
    assert_eq!(rank(BITMAP, "aaa"), Some(0));
    assert_eq!(rank(BITMAP, "aac"), Some(1));
    assert_eq!(rank(BITMAP, "aaf"), Some(2));
    assert_eq!(rank(BITMAP, "aah"), Some(3));
    assert_eq!(rank(BITMAP, "aba"), Some(4));
    assert_eq!(rank(BITMAP, "aab"), None);
    assert_eq!(rank("ff", "aah"), Some(7));
}
