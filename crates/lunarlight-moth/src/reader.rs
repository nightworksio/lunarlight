//! Whoever reads an answer, and the language they read it in.

use std::any::TypeId;
use std::sync::Arc;

use http::request::Parts;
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
pub trait Reader: Send + Sync {
    /// `said` in a language of theirs, or nothing where it is in none.
    fn told(&self, said: &Said<'_>) -> Option<Told>;

    /// The names of the request's headers the language was found by, as
    /// `Vary` lists them, or nothing where nothing of the answer was
    /// written by it: asked once the answer is written, so that a cache
    /// keeps an answer for those who read its language alone (RFC 9110,
    /// section 12.5.5).
    fn varies(&self) -> Option<&str>;
}

/// A text in the language of its reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// The text.
    pub text: String,
    /// The language it is in, as `Content-Language` names one.
    pub language: String,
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
    /// Each is told whole in one language, which the answer's
    /// `Content-Language` names, and stays in English where a part of it is
    /// not in the reader's. The log is in English, whoever asked.
    #[must_use]
    pub fn readers<R: Readers + 'static>(mut self, readers: R) -> Self {
        self.pipeline.readers = Some((TypeId::of::<R>(), Box::new(readers)));
        self
    }
}

#[cfg(test)]
mod tests;
