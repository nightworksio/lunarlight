//! Recording what is sent.

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_http::{Headers, Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_secret::{Secret, SecretText};

use crate::body::{Body, OmittedKind};
use crate::cassette::{Answered, Asked, Cassette, Exchange, address};
use crate::limits::Limits;
use crate::marker::marked;
use crate::scrub::{Scrub, ScrubError};
use crate::write::writes;

/// An [`Http`] that sends through another and records what was asked and
/// answered.
///
/// It remembers every secret it sends, and [`cassette`](Self::cassette) hands
/// over nothing that still holds one.
///
/// A request no client sends, as [`Request::unsendable`] names it, is refused
/// as every client refuses it, before anything is asked of the client it
/// sends through, and is not recorded: it is never sent, so it is no
/// exchange, as a replay refuses it before it asks the cassette. Nor is one
/// that client answers as [`Unsendable`](UnansweredKind::Unsendable).
pub struct Recorder<H, C> {
    inner: H,
    clock: C,
    scrub: Scrub,
    timing: bool,
    naming: bool,
    taken: Mutex<Taken>,
}

#[derive(Default)]
struct Taken {
    /// When the first request was made.
    began: Option<Timestamp>,
    /// Each exchange, in the order the requests were made. Nothing for one that
    /// has no answer yet.
    exchanges: Vec<Option<Exchange>>,
    secrets: Vec<Secret<String>>,
}

impl<H: Http, C: Clock> Recorder<H, C> {
    /// A recorder that sends through `inner` and reads the time from `clock`.
    #[must_use]
    pub fn new(inner: H, clock: C) -> Self {
        Self {
            inner,
            clock,
            scrub: Scrub::default(),
            timing: false,
            naming: false,
            taken: Mutex::default(),
        }
    }

    /// The recorder, keeping and replacing what `scrub` says.
    #[must_use]
    pub fn scrubbing(mut self, scrub: Scrub) -> Self {
        self.scrub = scrub;
        self
    }

    /// The recorder, also keeping how long each answer took. It is another time
    /// in every recording.
    #[must_use]
    pub const fn timing(mut self) -> Self {
        self.timing = true;
        self
    }

    /// The recorder, writing the name of each secret in a URL or a header:
    /// `[REDACTED:API_TOKEN]`. A replay can then tell one token from another,
    /// and so can whoever reads the file.
    #[must_use]
    pub const fn naming(mut self) -> Self {
        self.naming = true;
        self
    }

    /// What was recorded, scrubbed, and dated by when the first request was
    /// made.
    ///
    /// A time the format does not write, one before the year 0, leaves it
    /// undated: a clock that failed and tells the first instant there is
    /// does not take the recording with it.
    ///
    /// # Errors
    ///
    /// When it still holds a credential, or cannot be written.
    pub fn cassette(&self) -> Result<Cassette, ScrubError> {
        // What is scrubbed is taken out first, so that a request sent on
        // another thread meanwhile is not held up for as long as a large
        // recording takes to scrub.
        let (began, exchanges, secrets) = {
            let taken = self.taken();
            let exchanges: Vec<Exchange> = taken.exchanges.iter().flatten().cloned().collect();
            (taken.began, exchanges, taken.secrets.clone())
        };
        let recorded = Cassette {
            recorded_at: Some(began.unwrap_or_else(|| self.clock.now())).filter(|&at| writes(at)),
            exchanges,
        };
        let scrub = self.scrub.clone().knowing(secrets);
        let json = scrub
            .scrubbed(&recorded)?
            .to_json()
            .map_err(ScrubError::Format)?;
        // As its file holds it, so that the one read and this one are equal,
        // and within the default limits, so that every reader takes it.
        Cassette::from_json(&json, Limits::new()).map_err(ScrubError::Format)
    }

    fn taken(&self) -> MutexGuard<'_, Taken> {
        self.taken.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn asked(&self, request: &Request) -> Asked {
        let headers = request.headers.iter();
        Asked {
            method: request.method.to_string(),
            url: address(&marked(&request.url, self.naming)),
            headers: headers
                .filter_map(|(name, value)| recorded(name, &marked(value, self.naming)))
                .collect(),
            body: if request.sealed {
                Body::Omitted(OmittedKind::Secret)
            } else {
                Body::new(request.body.clone())
            },
        }
    }
}

/// What it wraps, and nothing of what it recorded, which is not scrubbed yet.
impl<H: fmt::Debug, C> fmt::Debug for Recorder<H, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recorder")
            .field("inner", &self.inner)
            .finish_non_exhaustive()
    }
}

impl<H: Http, C: Clock> Http for Recorder<H, C> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        if let Some(refused) = request.unsendable() {
            return Err(refused);
        }
        let asked = self.asked(&request);
        let began = self.clock.now();
        let index = {
            let mut taken = self.taken();
            taken.began.get_or_insert(began);
            for secret in secrets(&request) {
                // Each is kept once, however many requests carry it: every
                // one is spelled and searched for as the cassette is made.
                let known = taken
                    .secrets
                    .iter()
                    .any(|held| held.expose() == secret.expose());
                if !known {
                    taken.secrets.push(secret);
                }
            }
            taken.exchanges.push(None);
            taken.exchanges.len().saturating_sub(1)
        };
        let answer = self.inner.send(request).await;
        // One the client it sends through answers as unsendable was not sent
        // either, and its place is left empty.
        if answer
            .as_ref()
            .is_err_and(|error| error.unanswered() == UnansweredKind::Unsendable)
        {
            return answer;
        }
        let took = self.clock.now().duration_since(began).as_millis();
        let exchange = Exchange {
            request: asked,
            answer: answer.as_ref().map(answered).map_err(HttpError::unanswered),
            unconnected: answer.as_ref().err().and_then(HttpError::unconnected),
            // A clock that went back took no time, and one past what the
            // field holds took the longest it holds.
            latency_ms: self
                .timing
                .then(|| u32::try_from(took.max(0)).unwrap_or(u32::MAX)),
        };
        if let Some(place) = self.taken().exchanges.get_mut(index) {
            *place = Some(exchange);
        }
        answer
    }
}

fn secrets(request: &Request) -> Vec<Secret<String>> {
    let headers = request.headers.iter().map(|(_, value)| value);
    let segments = [&request.url].into_iter().chain(headers);
    segments.flat_map(SecretText::secrets).cloned().collect()
}

fn answered(response: &Response) -> Answered {
    Answered {
        status: response.status,
        headers: received(&response.headers),
        body: match &response.body {
            Some(bytes) => Body::new(bytes.clone()),
            None => Body::Omitted(OmittedKind::TooLong),
        },
    }
}

/// The values as they were received: nobody knows which are credentials, and
/// scrubbing is what finds out.
fn received(headers: &Headers) -> Vec<(String, String)> {
    let headers = headers.iter();
    headers
        .filter_map(|(name, value)| recorded(name, value.expose().as_str()))
        .collect()
}

/// The header `name: value` as a recording holds it: its value without the
/// spaces and tabs at its ends, which RFC 9110 says are no part of it and a
/// client trims as it reads it, or nothing where it is still no header of
/// RFC 9110, as one a host passed on with a control byte inside is not.
///
/// A header is held as it arrived, so the recorder takes what a client
/// that trims nothing hands it, and the reader of a recording refuses
/// such a header: written as it is, it would make the whole recording one
/// that cannot be read back, by the recorder itself among the rest.
fn recorded(name: &str, value: &str) -> Option<(String, String)> {
    let value = value.trim_matches([' ', '\t']);
    Headers::malformed(name, value)
        .is_none()
        .then(|| (name.to_owned(), value.to_owned()))
}

#[cfg(test)]
mod tests;
