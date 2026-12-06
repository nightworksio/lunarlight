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

/// What stands for any run of characters.
const ANY: char = '*';
/// What stands for any one character.
const ONE: char = '?';

/// Whether the whole of `claim` matches `pattern`.
pub(crate) fn matches(pattern: &str, claim: &str) -> bool {
    pattern.split('/').count() == claim.split('/').count()
        && pattern
            .split('/')
            .zip(claim.split('/'))
            .all(|(wanted, part)| wildcards(wanted, part))
}

/// Whether the whole of `text` matches `pattern`, one character at a time.
///
/// It walks the pattern once, keeping for every place in the text whether
/// the pattern so far can end there, so it takes time in proportion to the
/// two lengths multiplied, whatever the pattern holds: a run of stars costs
/// no more than one.
fn wildcards(pattern: &str, text: &str) -> bool {
    let text: Vec<char> = text.chars().collect();
    let mut matched = vec![true];
    matched.resize(text.len().saturating_add(1), false);
    for wanted in pattern.chars() {
        matched =
            if wanted == ANY {
                let mut reached = false;
                matched
                    .iter()
                    .map(|&before| {
                        reached |= before;
                        reached
                    })
                    .collect()
            } else {
                std::iter::once(false)
                    .chain(matched.iter().zip(&text).map(|(&before, &character)| {
                        before && (wanted == ONE || wanted == character)
                    }))
                    .collect()
            };
    }
    matched.last().copied().unwrap_or_default()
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
            assert_eq!(wildcards(pattern, text), matched, "{pattern} {text}");
        }
    }

    #[test]
    fn a_long_run_of_stars_is_answered_at_once() {
        let pattern = "*a".repeat(512);
        let text = "a".repeat(511);
        assert!(!wildcards(&pattern, &text));
        assert!(wildcards(&pattern, &"a".repeat(512)));
    }
}
