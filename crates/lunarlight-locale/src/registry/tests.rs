use super::*;
use crate::cldr::find;

#[test]
fn a_code_of_iso_639_1_is_one_of_its_183() {
    assert_eq!(ISO_639_1.split(' ').count(), 183);
    for code in [
        "nl", "NL", "Nl", "he", "id", "yi", "jv", "ro", "tl", "tw", "zu",
    ] {
        assert!(is_iso_639_1(code), "{code}");
    }
}

#[test]
fn a_deprecated_or_withdrawn_code_is_not_one() {
    for code in [
        "iw", "in", "ji", "jw", "mo", "bh", "sh", "nld", "nl-BE", "Dutch", "", "n",
    ] {
        assert!(!is_iso_639_1(code), "{code}");
    }
    // Each deprecated code is read as its successor.
    for (old, new) in [
        ("iw", "he"),
        ("in", "id"),
        ("ji", "yi"),
        ("jw", "jv"),
        ("mo", "ro"),
    ] {
        assert_eq!(find(LANGUAGES, old), Some(new), "{old}");
        assert!(is_iso_639_1(new), "{new}");
    }
}

/// What halving relies on, held over each line whole, and every word of it
/// found.
#[test]
fn each_line_of_replacements_is_sorted_and_every_one_is_found() {
    for among in [LANGUAGES, REGIONS, VARIANTS, TAGS] {
        let words: Vec<(&str, &str)> = among
            .split(' ')
            .map(|word| word.split_once('=').unwrap())
            .collect();
        assert!(words.windows(2).all(|two| two[0].0 < two[1].0), "{among}");
        for (old, new) in words {
            assert_eq!(find(among, old), Some(new), "{old}");
            assert_eq!(find(among, &format!("{old}0")), None, "{old}");
        }
    }
}
