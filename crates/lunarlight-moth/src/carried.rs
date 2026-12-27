//! What an answer carries that its handler did not write: the security
//! headers of its application or its group, what is left of the limits
//! that counted its request, and that its route is going, held for each
//! request beside it until its answer is written.
//!
//! What is written depends on what answered: a group may have headers of
//! its own, and a page's nonce is drawn only where its handler asked for
//! one. So each request carries one slot in its extensions, which whatever
//! it passes on its way to its handler adds to, and the pipeline writes it
//! into the answer at the end.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use http::header::{CACHE_CONTROL, LINK, SET_COOKIE};
use http::request::Parts;
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
#[cfg(feature = "limit")]
use lunarlight_http::quota::{self, Policy, Standing};
use lunarlight_http::{CacheControl, Nonce, Retirement, SecurityHeaders};
use lunarlight_rand::Random;

#[cfg(feature = "compression")]
use crate::answer::Response;
#[cfg(feature = "limit")]
use crate::limit::Counting;
use crate::nonce::{self, NonceUndrawn};
#[cfg(feature = "compression")]
use crate::packed::{Asked, Compression};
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
    /// Whether an admission found who sent the request.
    admitted: bool,
    /// What of the request decides whether its answer is packed, and how it
    /// is: none where no request is at hand, or the application packs none.
    #[cfg(feature = "compression")]
    asked: Option<(Asked, Compression)>,
    /// That the route is going, as the innermost group that says so has it.
    retirement: Option<Arc<Retirement>>,
    /// What each limit that counted the request allows.
    #[cfg(feature = "limit")]
    policies: Vec<Policy>,
    /// What is left of the limit nearest its end of each set that counted
    /// the request, the application's and each group's.
    #[cfg(feature = "limit")]
    standings: Vec<Standing>,
    /// Each set of limits that counted the request.
    #[cfg(feature = "limit")]
    counting: Vec<Arc<Counting>>,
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
                admitted: false,
                #[cfg(feature = "compression")]
                asked: None,
                retirement: None,
                #[cfg(feature = "limit")]
                policies: Vec::new(),
                #[cfg(feature = "limit")]
                standings: Vec::new(),
                #[cfg(feature = "limit")]
                counting: Vec::new(),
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

    /// Says that an admission found who sent the request, so that its answer
    /// is theirs alone unless its handler says otherwise.
    pub(crate) fn admitted(&self) {
        self.held().admitted = true;
    }

    /// Keeps what `request` says of how its answer may be packed, and that it
    /// is as `compression` says.
    #[cfg(feature = "compression")]
    pub(crate) fn asked(&self, request: &HeaderMap, compression: Compression) {
        self.held().asked = Some((Asked::of(request), compression));
    }

    /// Packs `response` where it is to be, once its headers are written: one
    /// to a request an admission let in is an answer to someone known.
    #[cfg(feature = "compression")]
    pub(crate) fn pack(&self, response: &mut Response) {
        let mut held = self.held();
        let admitted = held.admitted;
        if let Some((asked, compression)) = &mut held.asked {
            asked.known |= admitted;
            compression.pack(response, asked);
        }
    }

    /// Says in the answer that its route is going, as `retirement` says, in
    /// place of what was held before.
    pub(crate) fn retired(&self, retirement: &Arc<Retirement>) {
        self.held().retirement = Some(Arc::clone(retirement));
    }

    /// Says in the answer that the limits of `policies` counted the
    /// request, and that `standing` is left of the one nearest its end. Two
    /// limits of one name, in any case, are said as one, by the one that
    /// has the fewest left, as a field names no limit twice.
    #[cfg(feature = "limit")]
    pub(crate) fn counted(
        &self,
        policies: impl IntoIterator<Item = Policy>,
        standing: Option<Standing>,
    ) {
        let mut held = self.held();
        held.policies.extend(policies);
        held.standings.extend(standing);
        held.standings.sort_by_key(Standing::left);
    }

    /// Keeps that `counting` counted the request, for more of its work to be
    /// counted by.
    #[cfg(feature = "limit")]
    pub(crate) fn counting(&self, counting: Counting) {
        self.held().counting.push(Arc::new(counting));
    }

    /// Each set of limits that counted the request, in the order they did.
    #[cfg(feature = "limit")]
    pub(crate) fn counted_by(&self) -> Vec<Arc<Counting>> {
        self.held().counting.clone()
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

    /// Whether the answer's nonce was asked for.
    #[cfg(feature = "idempotency")]
    pub(crate) fn has_nonce(&self) -> bool {
        self.held().nonce.is_some()
    }

    /// Writes what it holds into the headers of the answer of `status`.
    ///
    /// A header the answer has already is its handler's to say, and is left
    /// as it is. An answer whose nonce was taken is kept by no cache,
    /// whatever its handler says: a nonce read from a kept page marks the
    /// script of whoever reads it. Any other is kept as [`kept`] has it.
    ///
    /// The answer that sends a client elsewhere, a `3xx`, says nothing of
    /// the limits, as the draft of their fields asks: a client may read them
    /// as those of where it is sent.
    pub(crate) fn write(&self, status: StatusCode, answer: &mut HeaderMap) {
        let held = self.held();
        if held.nonce.is_some() {
            answer.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
            for name in KEPT_ANYWAY {
                answer.remove(name);
            }
        } else {
            kept(answer, held.admitted);
        }
        let written = held
            .security
            .iter()
            .flat_map(|security| security.write(held.nonce.as_ref(), self.0.encrypted));
        for (name, value) in written {
            put(answer, name, &value);
        }
        let going = held.retirement.iter().flat_map(|route| route.write());
        for (name, value) in going {
            if name == LINK.as_str() {
                // Its links are more of whatever links the handler wrote.
                if let Ok(value) = HeaderValue::from_str(&value) {
                    answer.append(LINK, value);
                }
            } else {
                put(answer, name, &value);
            }
        }
        #[cfg(not(feature = "limit"))]
        let _ = status;
        #[cfg(feature = "limit")]
        if !status.is_redirection() {
            let policies = quota::policies(&held.policies);
            let standings = quota::standings(&held.standings);
            for (name, value) in [(quota::POLICY, policies), (quota::LIMIT, standings)] {
                if let Some(value) = value {
                    put(answer, name, &value);
                }
            }
        }
    }
}

/// Holds an answer that is one client's own to that client.
///
/// One to a request that was `admitted` is `private, no-store`, unless its
/// handler wrote a `Cache-Control`, which names who may keep it: what an
/// answer says to whoever signed in, no cache gives to another. One that
/// sets a cookie is kept by no cache that several clients share, whatever
/// its handler says: that cookie may be a session, and RFC 9111, section
/// 7.3, has a cache keep it as any other header.
fn kept(answer: &mut HeaderMap, admitted: bool) {
    let cookie = answer.contains_key(SET_COOKIE);
    let written = if answer.contains_key(CACHE_CONTROL) {
        cookie.then(|| {
            let said = cache_control(answer);
            said.map_or_else(CacheControl::unkept, |said| said.unshared())
        })
    } else {
        (admitted || cookie).then(CacheControl::unkept)
    };
    if cookie {
        for name in KEPT_ANYWAY {
            answer.remove(name);
        }
    }
    if let Some(value) = written.and_then(|kept| HeaderValue::from_str(&kept.to_string()).ok()) {
        answer.insert(CACHE_CONTROL, value);
    }
}

/// What the `Cache-Control` of `answer` says, its lines read as one: nothing
/// where it is not one `lunarlight-http` writes.
pub(crate) fn cache_control(answer: &HeaderMap) -> Option<CacheControl> {
    let lines = answer.get_all(CACHE_CONTROL).iter();
    let lines = lines
        .map(HeaderValue::to_str)
        .collect::<Result<Vec<_>, _>>();
    CacheControl::read(&lines.ok()?.join(", "))
}

/// Puts the header `name` of `value` in `answer`, where it has none of the
/// name.
fn put(answer: &mut HeaderMap, name: &'static str, value: &str) {
    if !answer.contains_key(name)
        && let Ok(value) = HeaderValue::from_str(value)
    {
        answer.insert(HeaderName::from_static(name), value);
    }
}

#[cfg(test)]
mod tests;
