//! Whoever reads an answer, and the language they read it in.

use std::any::TypeId;
use std::sync::Arc;

use http::header::CONTENT_LANGUAGE;
use http::request::Parts;
use http::{HeaderName, HeaderValue};
use lunarlight_said::Said;

use crate::app::App;
use crate::held::Hold;

/// What finds who reads the answer to each request, so that a refusal and a
/// problem are told in a language of theirs: a feature crate's, which knows
/// the application's catalogs and where a request says its language.
///
/// The core says each of its refusals as a message, an id with its
/// arguments, and knows English alone. An application that has them read in
/// other languages hands this to [`App::readers`]. One that does not
/// answers in English.
pub trait Readers: Send + Sync {
    /// Who reads the answer to `request`: asked once, before the request is
    /// routed or held to any guard, so that whatever refuses it is told in
    /// their language.
    ///
    /// What it puts beside `request`, in its extensions, a handler reads
    /// through an extractor of the crate's.
    fn reader(&self, request: &mut Parts) -> Arc<dyn Reader>;
}

/// Whoever reads the answer to one request.
///
/// An answer is told whole in one language, so the core asks for each of its
/// sentences in the nearest of the reader's languages, and where one of them
/// is not in it for all of them in the next.
pub trait Reader: Send + Sync {
    /// The languages they are told an answer in, the nearest to what they
    /// asked for first, each as `Content-Language` names one. After the last
    /// the English the core says it in stands.
    fn languages(&self) -> Vec<String>;

    /// `said` in `language`, one of [`languages`](Self::languages), or
    /// nothing where it is not in it.
    fn told(&self, said: &Said<'_>, language: &str) -> Option<String>;

    /// The names of the request's headers the language was found by, as
    /// `Vary` lists them, or nothing where nothing of the answer was
    /// written by it: asked once the answer is written, so that a cache
    /// keeps an answer for those who read its language alone (RFC 9110,
    /// section 12.5.5).
    fn varies(&self) -> Option<&str>;
}

/// `said` in the nearest of `reader`'s languages it is in, for a page of an
/// application's own that says one thing.
#[must_use]
pub fn told(reader: &dyn Reader, said: &Said<'_>) -> Option<Told> {
    in_one(reader, |say| say(said))
}

/// What `tell` makes of what it is told by, in the first of `reader`'s
/// languages it is whole in.
pub(crate) fn in_one<T>(
    reader: &dyn Reader,
    tell: impl Fn(&dyn Fn(&Said<'_>) -> Option<String>) -> Option<T>,
) -> Option<Told<T>> {
    reader.languages().into_iter().find_map(|language| {
        let text = tell(&|said| reader.told(said, &language))?;
        Some(Told { text, language })
    })
}

/// A text in the language of its reader, or several in one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told<T = String> {
    /// The text.
    pub text: T,
    /// The language it is in, as `Content-Language` names one, which may be
    /// another than its reader asked for.
    pub language: String,
}

impl<T> Told<T> {
    /// The header that says which language an answer is in, for one that is
    /// this text: `Content-Language`, or none where the language is no
    /// header's value, as every tag is one.
    #[must_use]
    pub fn header(&self) -> Option<(HeaderName, HeaderValue)> {
        let language = HeaderValue::from_str(&self.language).ok()?;
        Some((CONTENT_LANGUAGE, language))
    }
}

/// The reader a request carries beside it.
#[derive(Clone)]
pub(crate) struct Reading(pub(crate) Arc<dyn Reader>);

impl Reading {
    /// The reader of the answer to `request`, where it was found.
    pub(crate) fn of(request: &Parts) -> Option<Self> {
        request.extensions.get().cloned()
    }
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, telling each reader of its refusals and its
    /// problems in the language `readers` finds, in place of any it was
    /// handed before.
    ///
    /// Each is told whole in one language: its sentences, its title and the
    /// problems that led to it. Where a part of it is in none of the reader's
    /// languages all of it stays in English. `Content-Language` names the
    /// language where every part is a message, and is left out where one is
    /// not, such as the title of a code that names no id for it. The place of
    /// a remedy is the same in every language. The log is in English,
    /// whoever asked.
    #[must_use]
    pub fn readers<R: Readers + 'static>(mut self, readers: R) -> Self {
        self.pipeline.readers = Some((TypeId::of::<R>(), Box::new(readers)));
        self
    }
}

#[cfg(test)]
mod tests;
