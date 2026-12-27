//! The languages an application has, and where a request says which.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use http::header::{ACCEPT_LANGUAGE, COOKIE};
use http::request::Parts;
use http::{HeaderMap, HeaderValue};
use lunarlight_catalog::Catalogs;
use lunarlight_http::cookies;
use lunarlight_locale::{AcceptLanguage, Tag};
use lunarlight_moth::{Reader, Readers, Told};
use lunarlight_said::{Said, Sentence};

/// Where a request says its reader's language.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// The first part of its path, `/nl/notes`, where that is the tag of one
    /// of the application's languages. The routes are the application's to
    /// write, a `Group` for each language.
    Path,
    /// The cookie of this name, where it holds the tag of one of the
    /// application's languages: what a person chose there. It is the
    /// application's to set.
    Choice(String),
    /// `Accept-Language`, by RFC 4647's lookup: what the browser says of its
    /// user.
    Header,
}

/// The languages an application has, with the messages it is told in, and
/// where a request says which of them its reader reads.
///
/// It is handed to `App::readers`, as the crate's own documentation shows.
#[derive(Debug, Clone)]
pub struct Languages {
    /// The one for whoever asks for none.
    first: Tag,
    /// Each of them, the first among them.
    offered: Vec<Tag>,
    sources: Vec<Source>,
    catalogs: Arc<Catalogs>,
}

impl Languages {
    /// The language `first`, which stands where a request names none the
    /// application has, and the messages of `catalogs`.
    #[must_use]
    pub fn new(first: Tag, catalogs: Catalogs) -> Self {
        Self {
            offered: vec![first.clone()],
            first,
            sources: Vec::new(),
            catalogs: Arc::new(catalogs),
        }
    }

    /// The same, with `language` offered too.
    #[must_use]
    pub fn and(mut self, language: Tag) -> Self {
        self.offered.push(language);
        self
    }

    /// The same, asking `source` where those named before it found nothing.
    #[must_use]
    pub fn by(mut self, source: Source) -> Self {
        self.sources.push(source);
        self
    }

    /// Whoever reads the answer to `request`.
    fn asking(&self, request: &Parts) -> Asking {
        let mut varies: Vec<&str> = Vec::new();
        let found = self.sources.iter().find_map(|source| match source {
            Source::Path => {
                let first = request.uri.path().split('/').nth(1)?;
                self.named(first)
            }
            Source::Choice(name) => {
                varies.push("Cookie");
                self.named(&cookie(&request.headers, name)?)
            }
            Source::Header => {
                varies.push("Accept-Language");
                let sent = request.headers.get_all(ACCEPT_LANGUAGE).iter();
                let sent: Vec<&[u8]> = sent.map(HeaderValue::as_bytes).collect();
                // Two of a field are one list (RFC 9110, section 5.3).
                AcceptLanguage::read_bytes(&sent.join(&b", "[..])).lookup(&self.offered)
            }
        });
        Asking {
            language: found.unwrap_or(&self.first).clone(),
            catalogs: Arc::clone(&self.catalogs),
            varies: varies.join(", "),
            used: AtomicBool::new(false),
        }
    }

    /// The language offered whose tag `text` is, however it is written.
    fn named(&self, text: &str) -> Option<&Tag> {
        let asked = text.parse::<Tag>().ok()?.canonical();
        self.offered.iter().find(|tag| tag.canonical() == asked)
    }
}

/// The value of the first cookie `name` in `headers`.
fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let mut sent = headers.get_all(COOKIE).iter();
    sent.find_map(|header| {
        let mut held = cookies(header.to_str().ok()?).into_iter();
        let (_, value) = held.find(|(held, _)| held == name)?;
        Some(value.expose().clone())
    })
}

impl Readers for Languages {
    fn reader(&self, request: &mut Parts) -> Arc<dyn Reader> {
        let asking = Arc::new(self.asking(request));
        request.extensions.insert(Arc::clone(&asking));
        asking
    }
}

/// Whoever reads the answer to one request.
#[derive(Debug)]
pub(crate) struct Asking {
    language: Tag,
    catalogs: Arc<Catalogs>,
    /// The headers that were asked, as `Vary` lists them.
    varies: String,
    /// Whether anything of the answer was written by the language.
    used: AtomicBool,
}

impl Asking {
    /// The language, by which the answer is then written.
    pub(crate) fn language(&self) -> &Tag {
        self.used.store(true, Ordering::Relaxed);
        &self.language
    }

    /// `sentence` in the language, or in English where it is not in it.
    pub(crate) fn say(&self, sentence: &Sentence<'_>) -> String {
        let said = Said::from(sentence.clone());
        let rendered = self.catalogs.render(&said, self.language());
        rendered.map_or_else(|| sentence.english().to_owned(), |told| told.into_text())
    }
}

impl Reader for Asking {
    fn told(&self, said: &Said<'_>) -> Option<Told> {
        let rendered = self.catalogs.render(said, self.language())?;
        Some(Told {
            language: rendered.language().as_str().to_owned(),
            text: rendered.into_text(),
        })
    }

    fn varies(&self) -> Option<&str> {
        let used = self.used.load(Ordering::Relaxed) && !self.varies.is_empty();
        used.then_some(self.varies.as_str())
    }
}

#[cfg(test)]
mod tests;
