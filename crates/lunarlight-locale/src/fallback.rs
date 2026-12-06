//! The less specific tags behind a tag.

use std::collections::BTreeSet;
use std::iter::once;

use crate::Tag;
use crate::tag::singleton;

/// The tags to look for, most specific first: each of `tags`, followed by
/// what is left of it as subtags are dropped from its end (RFC 4647, 3.4).
///
/// `nl-BE` falls back to `nl`. Put the language everything is written in
/// last: `nl-BE` and `en` give `nl-BE`, `nl`, `en`. No tag is there twice.
///
/// A shorter tag is not always one its reader can use: what is written in
/// `zh` is mostly in another script than `zh-Hant`.
#[must_use]
pub fn fallbacks(tags: &[Tag]) -> Vec<Tag> {
    let mut seen = BTreeSet::new();
    tags.iter()
        .flat_map(|tag| shortened(tag.as_str()))
        .filter_map(|text| text.parse().ok())
        .filter(|tag: &Tag| seen.insert(tag.clone()))
        .collect()
}

/// `text`, and what is left of it each time a subtag is dropped from its
/// end, longest first: the texts a lookup tries for one range (RFC 4647,
/// 3.4).
///
/// What ends in the letter or digit of an extension, or in an `x`, is passed
/// over, because that says nothing by itself: `nl-BE-x-a` is followed by
/// `nl-BE` and `nl`, and never by `nl-BE-x`.
///
/// The text is taken as it is given. It need not be a tag or a range, its
/// case is kept, and an empty subtag, where two hyphens meet, is dropped
/// like any other. What comes back is as the text was written, and no more
/// a tag than the text was: [`fallbacks`] gives tags.
///
/// ```
/// use lunarlight_locale::shortened;
///
/// let tried: Vec<&str> = shortened("zh-Hant-TW-x-ours").collect();
/// assert_eq!(tried, ["zh-Hant-TW-x-ours", "zh-Hant-TW", "zh-Hant", "zh"]);
/// ```
pub fn shortened(text: &str) -> impl Iterator<Item = &str> {
    let shorter = text
        .rmatch_indices('-')
        .filter_map(|(end, _)| text.get(..end))
        .filter(|rest| !rest.rsplit('-').next().is_some_and(singleton));
    once(text).chain(shorter)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tried(text: &str) -> Vec<&str> {
        shortened(text).collect()
    }

    #[test]
    fn a_text_is_followed_by_what_is_left_as_subtags_are_dropped() {
        assert_eq!(tried("nl"), ["nl"]);
        assert_eq!(tried("nl-BE"), ["nl-BE", "nl"]);
        assert_eq!(tried("EN-gb-oed"), ["EN-gb-oed", "EN-gb", "EN"]);
    }

    #[test]
    fn what_ends_in_one_letter_or_digit_is_passed_over() {
        assert_eq!(tried("nl-BE-x-a"), ["nl-BE-x-a", "nl-BE", "nl"]);
        assert_eq!(
            tried("en-a-bb-cc-b-dd"),
            ["en-a-bb-cc-b-dd", "en-a-bb-cc", "en-a-bb", "en"]
        );
        assert_eq!(tried("a-b-c"), ["a-b-c"]);
        assert_eq!(tried("x-ours-too"), ["x-ours-too", "x-ours"]);
        assert_eq!(tried("nl-BE-1"), ["nl-BE-1", "nl-BE", "nl"]);
    }

    #[test]
    fn a_text_that_is_no_tag_is_shortened_as_it_is_written() {
        assert_eq!(tried(""), [""]);
        assert_eq!(tried("-"), ["-", ""]);
        assert_eq!(tried("en--GB"), ["en--GB", "en-", "en"]);
        assert_eq!(tried("de-*-DE"), ["de-*-DE", "de-*", "de"]);
        assert_eq!(tried("é-b"), ["é-b", "é"]);
        assert_eq!(tried("sr_RS"), ["sr_RS"]);
    }

    #[test]
    fn fallbacks_are_the_tags_among_them_once_each() {
        let tags: Vec<Tag> = ["nl-BE", "nl-NL", "en-x-a"]
            .iter()
            .map(|tag| tag.parse().unwrap())
            .collect();
        let found: Vec<String> = fallbacks(&tags).iter().map(Tag::to_string).collect();
        assert_eq!(found, ["nl-BE", "nl", "nl-NL", "en-x-a", "en"]);
    }
}
