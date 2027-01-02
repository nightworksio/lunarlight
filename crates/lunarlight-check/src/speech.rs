//! The language the command speaks.
//!
//! It is asked for outright, by `--language` or by the variable the command
//! names for it, and is English where neither says another. It is never read
//! from the machine, such as from `LANG`: what a job prints would then be
//! another text on another runner.

use lunarlight_catalog::{Catalog, Catalogs, Limits};
use lunarlight_locale::Tag;
use lunarlight_said::{Said, Says};

use crate::options::LANGUAGE;
use crate::{MESSAGES, OptionsError};

/// The variable that names the language the command speaks where no
/// `--language` does.
pub const SPOKEN: &str = "LUNARLIGHT_CHECK_LANGUAGE";

/// What the command says things in: English, or another language its
/// catalogs hold.
#[derive(Debug, Clone, Default)]
pub(crate) struct Speech(Option<(Catalogs, Tag)>);

impl Speech {
    /// The language `asked` names, English where it names none: that
    /// language, or the nearest the command speaks, as `nl` is to `nl-BE`.
    ///
    /// # Errors
    ///
    /// [`OptionsError::NotALanguage`] where it is no language, or one the
    /// command does not speak.
    pub(crate) fn of(asked: Option<&str>) -> Result<Self, OptionsError> {
        let Some(asked) = asked else {
            return Ok(Self::default());
        };
        let catalogs = catalogs();
        let tag = asked.parse::<Tag>().map(|tag| tag.canonical()).ok();
        let spoken = tag.and_then(|tag| {
            let nearest = catalogs.nearest(&tag).into_iter().next().cloned();
            // The last a language falls back to is English, whatever it is.
            nearest.filter(|nearest| nearest.language() == tag.language())
        });
        match spoken {
            Some(language) => Ok(Self(Some((catalogs, language)))),
            None => Err(OptionsError::NotALanguage(asked.to_owned())),
        }
    }

    /// What `said` says in the language, or nothing where the catalogs do
    /// not hold it, whose English stands then.
    pub(crate) fn say(&self, said: &Said<'_>) -> Option<String> {
        let (catalogs, language) = self.0.as_ref()?;
        let rendered = catalogs.render(said, language)?;
        Some(rendered.into_text())
    }

    /// `message` in the language.
    pub(crate) fn told(&self, message: &dyn Says) -> String {
        self.say(&message.said())
            .unwrap_or_else(|| message.to_string())
    }
}

/// The messages of the command, and those a report says around its findings.
fn catalogs() -> Catalogs {
    [MESSAGES, lunarlight_doctor::MESSAGES]
        .into_iter()
        .fold(Catalogs::new(), |known, files| {
            let read = Catalog::read(files, Limits::new()).ok();
            let more = read.and_then(|catalog| known.clone().with(&catalog).ok());
            more.unwrap_or(known)
        })
}

/// The language `arguments` name, whatever is wrong with the rest of them,
/// so that why they cannot be read is said in it.
pub(crate) fn named<S: AsRef<str>>(arguments: &[S]) -> Option<&str> {
    let words = || {
        let words = arguments.iter().map(AsRef::as_ref);
        words.take_while(|word| *word != "--")
    };
    words()
        .zip(words().skip(1))
        .filter(|(option, _)| *option == LANGUAGE)
        .map(|(_, named)| named)
        .last()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{refusals, usage, words};

    fn spoken(asked: &str) -> Speech {
        Speech::of(Some(asked)).unwrap()
    }

    #[test]
    fn a_language_is_spoken_by_its_tag_and_the_nearest_to_it() {
        for asked in ["nl", "NL", "nl-BE"] {
            assert_eq!(
                spoken(asked).told(&words::typos_holds()),
                "typos vindt geen spelfout",
                "{asked}"
            );
        }
        for asked in ["en", "en-GB"] {
            assert_eq!(
                spoken(asked).told(&words::typos_holds()),
                "typos finds no misspelling",
                "{asked}"
            );
        }
        let english = Speech::of(None).unwrap();
        assert_eq!(english.say(&words::typos_holds().said()), None);
        assert_eq!(english.told(&usage()), usage().to_string());
    }

    #[test]
    fn a_language_the_command_does_not_speak_is_refused() {
        for asked in ["de", "english", "", "nl_BE", "x"] {
            let refused = Speech::of(Some(asked)).unwrap_err();
            assert_eq!(refused, OptionsError::NotALanguage(asked.to_owned()));
            assert_eq!(refused.kind(), "not_a_language");
            assert_eq!(
                refused.to_string(),
                format!("`{asked}` is no language this speaks: it speaks `en` and `nl`")
            );
        }
    }

    #[test]
    fn a_message_within_another_and_a_count_are_said_in_the_language() {
        let dutch = spoken("nl");
        let (title, reason) = (words::title_catalogs(), refusals::options_no_tier());
        for (message, told) in [
            (
                words::missing_means(&title),
                "De catalogi: dit kan niet worden gecontroleerd",
            ),
            (
                refusals::options_meant(&reason, "test"),
                "er is geen groep controles genoemd; bedoelde je `test`?",
            ),
            (
                words::catalog_left_what(1_u8),
                "1 plaats moet nog worden vertaald",
            ),
            (
                words::catalog_left_what(1_200_u16),
                "1200 plaatsen moeten nog worden vertaald",
            ),
        ] {
            assert_eq!(dutch.told(&message), told);
        }
        // What a report says around its findings is in the catalogs too.
        let what = Said::new("doctor.field.what");
        assert_eq!(dutch.say(&what).as_deref(), Some("wat"));
        assert_eq!(dutch.say(&Said::new("acme.unknown")), None);
    }

    #[test]
    fn the_language_of_arguments_that_cannot_be_read_is_the_last_they_name() {
        for (arguments, language) in [
            (&["lint", "--language", "nl"][..], Some("nl")),
            (
                &["lint", "--language", "en", "--language", "nl"],
                Some("nl"),
            ),
            (&["lint", "--", "--language", "nl"], None),
            (&["lint", "--language", "--"], None),
            (&["lint", "--language"], None),
            (&["lint", "nl"], None),
            (&[], None),
        ] {
            assert_eq!(named(arguments), language, "{arguments:?}");
        }
    }
}
