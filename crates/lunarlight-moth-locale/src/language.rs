//! The language a handler answers in.

use std::sync::Arc;

use http::header::CONTENT_LANGUAGE;
use http::{HeaderName, HeaderValue};
use lunarlight_locale::{Direction, Tag};
use lunarlight_moth::{Extract, Incoming, Need, Refusal, Wiring};
use lunarlight_said::Sentence;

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

    /// `sentence` in the language, or in English where the application's
    /// catalogs do not have it there whole.
    ///
    /// It is read by whoever sent the request, so it is a [`Sentence`], which
    /// has no private argument. It is a text: a page escapes it as it does
    /// any other.
    #[must_use]
    pub fn say(&self, sentence: &Sentence<'_>) -> String {
        self.0.say(sentence)
    }

    /// The header that says an answer is in the language, for a page or a
    /// file that is: `Content-Language`, and its tag.
    ///
    /// The pipeline writes it of the refusals and the problems it tells. What
    /// a handler answers with is the handler's to say it of, as its answer
    /// may hold no text at all.
    #[must_use]
    pub fn header(&self) -> Option<(HeaderName, HeaderValue)> {
        // A tag is ASCII letters, digits and hyphens, which a header holds.
        let value = HeaderValue::from_str(self.tag().as_str()).ok()?;
        Some((CONTENT_LANGUAGE, value))
    }
}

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
