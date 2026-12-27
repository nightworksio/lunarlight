//! The languages whose dates a build carries.
//!
//! What a language's dates are written with is most of what a locale's data
//! weighs, so a build may be made with the data of a few. The language that
//! is left out is written by the root of CLDR, as `2026 M01 2`, and nothing
//! at run time says so: so whoever needs a language asks for it here, and
//! the build fails where it is not there.

/// The languages whose dates this build carries, separated by spaces, as
/// the variable `LUNARLIGHT_DATE_LANGUAGES` named them when it was built, or
/// `None` where it carries those of every language.
pub const DATE_LANGUAGES: Option<&str> = option_env!("LUNARLIGHT_DATE_LANGUAGES");

/// Whether this build carries the dates of `language`, a tag such as `nl`
/// or `nl-BE`, which is written with the data of `nl`. An empty tag names no
/// language, so no build carries its dates.
/// [`dates_in!`](crate::dates_in) asks it where the program is built.
#[must_use]
pub const fn carries_dates_in(language: &str) -> bool {
    carried(DATE_LANGUAGES, language)
}

/// Whether a build that names `languages`, or every language where it names
/// none, carries the dates of `language`.
const fn carried(languages: Option<&str>, language: &str) -> bool {
    match languages {
        Some(named) => names(named, language),
        None => !language.is_empty(),
    }
}

/// Whether `language`, or one it is a variety of, is a word of `named`.
const fn names(named: &str, language: &str) -> bool {
    let mut rest = named.as_bytes();
    if language.is_empty() {
        return false;
    }
    loop {
        if begins(rest, language.as_bytes()) {
            return true;
        }
        // On to the word after the next space.
        loop {
            match rest.split_first() {
                Some((b' ', after)) => {
                    rest = after;
                    break;
                }
                Some((_, after)) => rest = after,
                None => return false,
            }
        }
    }
}

/// Whether the first word of `named` is `language`, or `language` goes on
/// after it with a `-`.
const fn begins(mut named: &[u8], mut language: &[u8]) -> bool {
    loop {
        match (named.split_first(), language.split_first()) {
            (None | Some((b' ', _)), None | Some((b'-', _))) => return true,
            // A space ends a word, so no language goes on past one.
            (Some((b' ', _)), _) => return false,
            (Some((one, named_after)), Some((other, language_after))) if *one == *other => {
                named = named_after;
                language = language_after;
            }
            _ => return false,
        }
    }
}

/// Fails the build where it does not carry the dates of a language the
/// program writes them in, and says which and what to do.
///
/// ```
/// lunarlight_messageformat::dates_in!("en", "nl-BE");
/// ```
///
/// A build carries every language unless `LUNARLIGHT_DATE_LANGUAGES` names
/// a few, beside the `ICU4X_DATA_DIR` that holds their data.
#[macro_export]
macro_rules! dates_in {
    ($($language:literal),+ $(,)?) => {
        $(
            const _: () = assert!(
                $crate::carries_dates_in($language),
                concat!(
                    "this build carries no dates in ",
                    $language,
                    ": name it in LUNARLIGHT_DATE_LANGUAGES, and make the data of ICU4X_DATA_DIR with it",
                ),
            );
        )+
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_named_by_itself_or_by_the_one_it_is_a_variety_of() {
        for (named, language) in [
            ("nl", "nl"),
            ("nl", "nl-BE"),
            ("en nl", "nl"),
            ("en nl de", "nl-BE"),
            ("en  nl", "nl"),
            ("zh-Hant", "zh-Hant-HK"),
        ] {
            assert!(names(named, language), "{named:?} {language:?}");
        }
        for (named, language) in [
            ("", "nl"),
            ("", ""),
            ("nl", ""),
            ("en", "nl"),
            ("nl", "nld"),
            ("nld", "nl"),
            ("nl-BE", "nl"),
            ("zh-Hant", "zh-Hans"),
            ("en nl", "n"),
            ("en nl", "en nl"),
        ] {
            assert!(!names(named, language), "{named:?} {language:?}");
        }
    }

    #[test]
    fn a_build_that_names_none_carries_every_language() {
        assert!(carried(Some("en nl"), "nl"));
        assert!(!carried(Some("en nl"), "de"));
        assert_eq!(DATE_LANGUAGES, None);
        assert!(carries_dates_in("nl"));
        assert!(!carries_dates_in(""));
        crate::dates_in!("nl", "ja-JP");
    }
}
