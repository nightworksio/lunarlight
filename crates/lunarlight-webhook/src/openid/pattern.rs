//! The patterns a caller states a claim of an ID token has to match.
//!
//! A CI's token says which repository, branch and workflow it was issued to,
//! and an endpoint that takes tokens from one organisation states that as a
//! pattern: `org/*`. The pattern and the claim are cut at each `/` into as
//! many parts as each other, and each part of the claim matches its part of
//! the pattern, where `*` stands for any run of characters and `?` for any
//! one, neither of which reaches past a `/`. So `org/*` never takes
//! `org/a/b`, and `org*/x` never takes another organisation's path that
//! happens to start the same. Case counts: an organisation of another case
//! is another organisation to the issuer.

use lunarlight_glob::{Glob, Options};

/// Whether the whole of `claim` matches `pattern`.
///
/// The pattern is a glob whose `**` crosses no `/`, so the two have as many
/// parts as each other wherever they match. The glob matches in time in
/// proportion to the two lengths multiplied, whatever the pattern holds: a
/// run of stars costs no more than one. A pattern longer than a glob may
/// be, [`lunarlight_glob::MOST_BYTES`], matches no claim, so a rule that
/// cannot be read lets nothing through.
pub(crate) fn matches(pattern: &str, claim: &str) -> bool {
    Glob::with(pattern, Options::new().deep(false)).is_ok_and(|glob| glob.matches(claim))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_stays_within_its_part_and_case_counts() {
        for (claim, matched) in [
            ("org/x", true),
            ("org/plugin-sonarr", true),
            ("org/", true),
            ("org/a/b", false),
            ("org-evil/x", false),
            ("Org/x", false),
            ("org", false),
            ("xorg/x", false),
            ("org/x/", false),
        ] {
            assert_eq!(matches("org/*", claim), matched, "{claim}");
        }
        assert!(matches("refs/heads/main", "refs/heads/main"));
        assert!(!matches("refs/heads/main", "refs/heads/main2"));
        assert!(!matches("refs/heads/main2", "refs/heads/main"));
        assert!(matches("refs/tags/v?.*", "refs/tags/v1.2"));
        assert!(!matches("refs/tags/v?.*", "refs/tags/v12.2"));
        assert!(matches("*", "1234"));
        assert!(!matches("*", "a/b"));
        assert!(matches("*/*", "a/b"));
    }

    #[test]
    fn a_star_stands_for_any_run_and_a_question_mark_for_one_character() {
        for (pattern, text, matched) in [
            ("*.*.*", "2.11.7", true),
            ("*.*.*", "v1.0.0-rc.1", true),
            ("*.*.*", "latest", false),
            ("*.*.*", "2.11", false),
            ("*.*.*", "..", true),
            ("v?.?", "v1.2", true),
            ("v?.?", "v10.2", false),
            ("v?.?", "v1.", false),
            ("", "", true),
            ("", "1", false),
            ("**", "", true),
            ("*a*", "aa", true),
            ("*a*", "bbb", false),
            ("*-alpine", "2.11.7-builder-alpine", true),
            ("*-alpine", "2.11.7-alpine3", false),
            ("?", "é", true),
            ("??", "é", false),
            ("a?c", "abc", true),
            ("a?c", "ac", false),
            ("abc", "abd", false),
        ] {
            assert_eq!(matches(pattern, text), matched, "{pattern} {text}");
        }
    }

    #[test]
    fn a_long_run_of_stars_is_answered_at_once() {
        let pattern = "*a".repeat(512);
        let text = "a".repeat(511);
        assert!(!matches(&pattern, &text));
        assert!(matches(&pattern, &"a".repeat(512)));
    }

    #[test]
    fn a_pattern_longer_than_is_read_matches_nothing() {
        let longest = "*".repeat(lunarlight_glob::MOST_BYTES);
        assert!(matches(&longest, "anything"));
        assert!(!matches(&format!("{longest}*"), "anything"));
    }
}
