//! What CLDR says of each locale, from `data/locales.txt`. `data/README.md`
//! says what its lines hold and how to take a newer release.

use lunarlight_locale::Tag;

const LOCALES: &str = include_str!("../data/locales.txt");

/// What the first line of this `kind` that is about the locale says of it. One
/// about its region goes before one about its language.
pub(crate) fn find(kind: &str, locale: &Tag) -> Option<&'static str> {
    candidates(&locale.canonical())
        .iter()
        .find_map(|tag| lines(kind).find_map(|(tags, rest)| has(tags, tag).then_some(rest)))
}

/// What the line of this `kind` about `und` says: what a locale on no line
/// of it has.
pub(crate) fn undetermined(kind: &str) -> Option<&'static str> {
    lines(kind).find_map(|(tags, rest)| has(tags, "und").then_some(rest))
}

/// The tags of each line of this `kind`, and the rest of the line.
#[cfg(test)]
pub(crate) fn every(kind: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    lines(kind)
}

/// The first field after `kind` on each of its lines, and the rest of the line.
fn lines(kind: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    LOCALES
        .lines()
        .filter_map(move |line| line.strip_prefix(kind)?.strip_prefix(';'))
        .map(|line| line.split_once(';').unwrap_or((line, "")))
}

fn has(words: &str, word: &str) -> bool {
    words.split(' ').any(|known| known == word)
}

/// What to look for a locale as: with its region, and without.
fn candidates(locale: &Tag) -> [String; 2] {
    let language = locale.language().unwrap_or_default();
    let region = locale.region().unwrap_or_default();
    [
        format!("{language}-{region}").to_ascii_lowercase(),
        language.to_owned(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locale_on_no_line_has_what_und_has() {
        assert!(find("cardinal", &"xx".parse().unwrap()).is_none());
        assert_eq!(
            undetermined("cardinal").map(|rules| &rules[..6]),
            Some("other ")
        );
        assert_eq!(undetermined("percent"), None);
    }

    #[test]
    fn a_region_goes_before_its_language() {
        let percent = |locale: &str| find("percent", &locale.parse().unwrap());
        assert_eq!(percent("de-Latn-CH"), Some("0%"));
        assert_eq!(percent("de-DE"), Some("0\u{A0}%"));
        assert_eq!(percent("en"), None);
    }
}
