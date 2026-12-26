//! What an answer carries that its handler did not write: the security
//! headers of its application or its group, held for each request beside
//! it until its answer is written.
//!
//! What is written depends on what answered: a group may have headers of
//! its own, and a page's nonce is drawn only where its handler asked for
//! one. So each request carries one slot in its extensions, which whatever
//! it passes on its way to its handler adds to, and the pipeline writes it
//! into the answer at the end.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use http::header::CACHE_CONTROL;
use http::request::Parts;
use http::{HeaderMap, HeaderName, HeaderValue};
use lunarlight_http::{Nonce, SecurityHeaders};
use lunarlight_rand::Random;

use crate::nonce::{self, NonceUndrawn};
use crate::refusal::Refusal;

/// The fields by which a cache of a server's own is told to keep an answer
/// whatever its `Cache-Control` says: RFC 9213's, one platform's own form
/// of it, and the older one.
const KEPT_ANYWAY: [&str; 3] = [
    "cdn-cache-control",
    "cloudflare-cdn-cache-control",
    "surrogate-control",
];

/// The slot of one request, which each clone shares.
#[derive(Clone)]
pub(crate) struct Carried(Arc<Shared>);

/// What a [`Carried`] shares.
struct Shared {
    /// Where its nonce is drawn from, where its host gave a source.
    random: Option<Arc<dyn Random + Send>>,
    /// Whether the client's connection is over TLS, as the application or
    /// a proxy it trusts says.
    encrypted: bool,
    held: Mutex<Held>,
}

/// What is added to a [`Carried`] on the way to the handler.
struct Held {
    /// The security headers of the innermost group the request entered
    /// that has its own, or the application's: none where the stage that
    /// writes them is out.
    security: Option<Arc<SecurityHeaders>>,
    /// The answer's nonce, where its handler took one.
    nonce: Option<Nonce>,
}

impl Carried {
    /// The slot of a request whose connection is `encrypted` or is not,
    /// answered with `security` unless a group has its own, its nonce drawn
    /// from `random`.
    pub(crate) fn new(
        security: Option<Arc<SecurityHeaders>>,
        random: Option<Arc<dyn Random + Send>>,
        encrypted: bool,
    ) -> Self {
        Self(Arc::new(Shared {
            random,
            encrypted,
            held: Mutex::new(Held {
                security,
                nonce: None,
            }),
        }))
    }

    /// The slot of `request`, where the pipeline put one beside it.
    pub(crate) fn of(request: &Parts) -> Option<&Self> {
        request.extensions.get()
    }

    /// What it holds. What is held is whole after each change, so a panic
    /// of whoever held it leaves nothing half done.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers with `security` in place of the headers held before, unless
    /// the application writes none.
    pub(crate) fn secured(&self, security: &Arc<SecurityHeaders>) {
        if let Some(held) = &mut self.held().security {
            *held = Arc::clone(security);
        }
    }

    /// The nonce of the answer, drawn once however often it is asked for.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unwired`] where the application has no source, and
    /// [`NonceUndrawn`]'s where its source failed.
    pub(crate) fn nonce(&self) -> Result<Nonce, Refusal> {
        let mut held = self.held();
        if let Some(nonce) = &held.nonce {
            return Ok(nonce.clone());
        }
        let Some(random) = &self.0.random else {
            return Err(Refusal::Unwired {
                need: nonce::need(),
            });
        };
        let mut drawn = [0; 16];
        random.fill(&mut drawn).map_err(|_| NonceUndrawn)?;
        let nonce = Nonce::of(drawn);
        held.nonce = Some(nonce.clone());
        Ok(nonce)
    }

    /// Writes what it holds into the headers of the answer.
    ///
    /// A header the answer has already is its handler's to say, and is left
    /// as it is. An answer whose nonce was taken is kept by no cache,
    /// whatever its handler says: a nonce read from a kept page marks the
    /// script of whoever reads it.
    pub(crate) fn write(&self, answer: &mut HeaderMap) {
        let held = self.held();
        if held.nonce.is_some() {
            answer.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
            for name in KEPT_ANYWAY {
                answer.remove(name);
            }
        }
        let written = held
            .security
            .iter()
            .flat_map(|security| security.write(held.nonce.as_ref(), self.0.encrypted));
        for (name, value) in written {
            if !answer.contains_key(name)
                && let Ok(value) = HeaderValue::from_str(&value)
            {
                answer.insert(HeaderName::from_static(name), value);
            }
        }
    }
}

#[cfg(test)]
mod tests;
