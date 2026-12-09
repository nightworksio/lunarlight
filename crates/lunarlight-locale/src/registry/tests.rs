use super::*;

#[test]
fn a_code_of_iso_639_1_is_one_of_its_183() {
    assert_eq!(words(CANONICAL, "iso-639-1").count(), 183);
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
        assert_eq!(replacement("language", old), Some(new), "{old}");
        assert!(is_iso_639_1(new), "{new}");
    }
}
