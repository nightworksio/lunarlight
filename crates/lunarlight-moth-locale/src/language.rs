//! The language a handler answers in.

use std::sync::Arc;

use lunarlight_locale::{Direction, Tag};
use lunarlight_moth::{Extract, Incoming, Need, Reader as _, Refusal, Told, Wiring};
use lunarlight_said::{Says as _, Sentence};

use crate::Languages;
use crate::languages::Asking;

/// The language of whoever sent the request, which a handler takes as an
/// argument: one of those the application has.
///
/// An application whose handler takes one, and which was handed no
/// [`Languages`], does not start.
///
/// Its answer is written by the language, so a handler that takes one has
/// the headers it was found by in the answer's `Vary`.
#[derive(Debug, Clone)]
pub struct Language(Arc<Asking>);

impl Language {
    /// Its tag: what a page's `lang` is.
    #[must_use]
    pub fn tag(&self) -> &Tag {
        self.0.language()
    }

    /// Which way it is written: what a page's `dir` is.
    #[must_use]
    pub fn direction(&self) -> Direction {
        self.tag().direction()
    }

    /// `sentence` in the language, with the language it is in: the nearest to
    /// it the application's catalogs have it whole in, or English.
    ///
    /// It is read by whoever sent the request, so it is a [`Sentence`], which
    /// has no private argument. What it is handed is shown as it is: the page
    /// is the application's own, and nothing is withheld from it. It is a
    /// text, which a page escapes as it does any other. The answer's
    /// `Content-Language` is [`Told::header`]'s.
    #[must_use]
    pub fn say(&self, sentence: &Sentence<'_>) -> Told {
        let Told { text, language } = self.together([sentence]);
        Told {
            text: text.concat(),
            language,
        }
    }

    /// Each of `sentences` in one language, for a page made of several, or a
    /// mail to whoever sent the request: the nearest to it that has all of them, or English.
    #[must_use]
    pub fn together<const N: usize>(&self, sentences: [&Sentence<'_>; N]) -> Told<Vec<String>> {
        let said = sentences.map(|sentence| sentence.said());
        let told = self.0.languages().into_iter().find_map(|language| {
            let texts = said.iter().map(|said| self.0.told(said, &language));
            Some(Told {
                text: texts.collect::<Option<Vec<String>>>()?,
                language,
            })
        });
        told.unwrap_or_else(|| Told {
            text: sentences
                .map(|sentence| sentence.english().to_owned())
                .into(),
            language: ENGLISH.to_owned(),
        })
    }

    /// `etag`, an entity tag as a header writes one, with the language in it:
    /// `"v7"` is `"v7-nl"`.
    ///
    /// A page told in several languages is another page in each, and a cache
    /// that holds two of them tells them apart by their tags alone when it
    /// asks which it may still use (RFC 9110, section 8.8.3). `Vary` does not
    /// do that. A tag made of the body is another in each language already.
    #[must_use]
    pub fn etag(&self, etag: &str) -> String {
        let tag = self.tag();
        match etag.strip_suffix('"') {
            Some(opaque) => format!("{opaque}-{tag}\""),
            None => format!("{etag}-{tag}"),
        }
    }
}

/// The language a sentence that no catalog has is in.
const ENGLISH: &str = "en";

/// What gives a handler its language.
fn need() -> Need {
    Need::reader::<Languages>("the reader's language", "`App::readers` with `Languages`")
}

impl<C> Extract<C> for Language {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(need())
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let asking = incoming.extensions().get::<Arc<Asking>>();
        let asking = asking.ok_or_else(|| Refusal::Unwired { need: need() })?;
        // Whoever takes it writes by it, whether or not they ask its tag.
        asking.language();
        Ok(Self(Arc::clone(asking)))
    }
}

#[cfg(test)]
mod tests;
