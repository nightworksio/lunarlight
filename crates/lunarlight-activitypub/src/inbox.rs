//! What an inbox checks of a delivery before anything reads its body.
//!
//! Every server signs a delivery with the `Signature` header of the draft
//! RFC 9421 came of, over its target, its `Host`, its `Date` and, where it
//! has a body, its digest: the `Digest` header of RFC 3230, which every
//! server sends, or the `Content-Digest` of RFC 9530, which replaces it. An
//! inbox takes a delivery as its sender's only where all of these hold:
//!
//! 1. the signature covers the request's target, its `Host` and its `Date`,
//!    and a digest where it has a body, so that it is for this method and
//!    path, on this server, now, and of this body;
//! 2. it was signed within the window either side of the inbox's clock, so
//!    that a delivery overheard cannot be sent again later;
//! 3. its `Host` is the host the inbox serves, as the inbox knows itself
//!    and not as the sender says;
//! 4. each digest it carries, `Digest`, `Content-Digest` or both, names
//!    its body, so that no two readers of it can take two bodies for the
//!    one that was signed;
//! 5. the key it names is fetched from the key's document, and is held by
//!    the actor whose document lists it;
//! 6. the signature is that key's;
//! 7. the activity names that actor as its own, and has its own id, where
//!    it has one, on that actor's origin.
//!
//! [`Inbox::check`] holds the first four, with no fetch, so a delivery that
//! fails them costs nothing more; it answers the [`Signed`] delivery, which
//! names the key to [`fetch`](Signed::fetch), and once the key is known,
//! [`verify`](Signed::verify) holds the rest. Only a delivery that passes
//! every one may reach a reader of its body.
//!
//! Within the window a delivery overheard holds once more, as it is, so an
//! inbox that acts on each once remembers its [`name`](Verified::name).
//!
//! A key that is kept from an earlier delivery may be used without
//! fetching it again, as [`Owned::kept`] holds one. Where a delivery does
//! not hold under a kept key, the actor may have changed its key since:
//! fetch it again before the delivery is refused, unless it was fetched a
//! moment ago.

use std::fmt;
use std::future::Future;

use jiff::SignedDuration;
use lunarlight_clock::Clock;
use lunarlight_crypto::{
    Algorithm, Curve, Digest, Framing, KeyKind, Parts, Verifier, VerifyingKey,
};
use lunarlight_http::{Headers, Request};
use lunarlight_secret::withheld::{path_without_credentials, without_credentials};
use lunarlight_signature::cavage::{self, AlgorithmName, Bounds, Demands, Met, Presented, Refused};
use lunarlight_signature::digest::{self, CONTENT_DIGEST, Hash, Unnamed};

use crate::activity::Activity;
use crate::actor::Owned;
use crate::error::{Error, Kind};
use crate::fetch::fetch;
use crate::read::Rules;

/// The names every delivery's signature covers, beside a digest where it
/// has a body.
pub const COVERED: [&str; 3] = ["(request-target)", "host", "date"];

/// The name a body is covered by where the signature covers no
/// `Content-Digest`.
const DIGEST: &str = "digest";

/// The most bytes of a `Digest` or a `Content-Digest` header read: a
/// SHA-512 and a SHA-256 in base64 are under 160.
pub const MOST_DIGEST: usize = 1024;

/// What a delivery's name is a digest of: this, and then its signing string.
pub(crate) const NAME: &str = "activitypub/delivery/1";

/// What checks a digest field: its lines joined, the body, and the most
/// bytes read.
type Reader = fn(&str, &[u8], usize) -> Result<Hash, Unnamed>;

/// The fields a body's digest travels in, each with its reader: the
/// `Digest` of RFC 3230, and the `Content-Digest` of RFC 9530.
const DIGESTS: [(&str, Reader); 2] = [
    (DIGEST, cavage::digest::check),
    (CONTENT_DIGEST, digest::check),
];

/// A delivery to an inbox, as it was received.
///
/// Its `Debug` shows its path without its credentials and its body by its
/// length.
#[derive(Clone, Copy)]
pub struct Delivery<'a> {
    /// Its method, as it was sent.
    pub method: &'a str,
    /// Its path and query, as they were sent.
    pub path: &'a str,
    /// Its headers.
    pub headers: &'a Headers,
    /// Its body, as it was received, before anything reads it.
    pub body: &'a [u8],
}

impl fmt::Debug for Delivery<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Delivery")
            .field("method", &self.method)
            .field("path", &path_without_credentials(self.path))
            .field("headers", &self.headers)
            .field("body", &format_args!("{} bytes", self.body.len()))
            .finish()
    }
}

/// An inbox, and what it demands of a delivery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inbox {
    host: String,
    covered: Vec<String>,
    window: SignedDuration,
    bounds: Bounds,
}

impl Inbox {
    /// The inbox of the server that serves `host`, its name and any port,
    /// as a delivery's `Host` names it.
    ///
    /// It demands that a signature covers [`COVERED`], and a digest where
    /// a delivery has a body; that it was signed within five minutes of
    /// now either way, which is as far as a clock kept by NTP and a sender's
    /// queue drift; and reads a `Signature` header within the draft's
    /// default [`Bounds`].
    #[must_use]
    pub fn new(host: &str) -> Self {
        Self {
            host: host.to_owned(),
            covered: COVERED.iter().map(|name| (*name).to_owned()).collect(),
            window: SignedDuration::from_mins(5),
            bounds: Bounds::new(),
        }
    }

    /// The inbox, demanding that a signature covers `covered`, names in any
    /// case, in place of [`COVERED`], and a digest still where a delivery
    /// has a body.
    #[must_use]
    pub fn covering<N: AsRef<str>>(self, covered: impl IntoIterator<Item = N>) -> Self {
        Self {
            covered: covered
                .into_iter()
                .map(|name| name.as_ref().to_ascii_lowercase())
                .collect(),
            ..self
        }
    }

    /// The inbox, taking a delivery signed within `window` of now either
    /// way.
    #[must_use]
    pub fn within(self, window: SignedDuration) -> Self {
        Self {
            window: window.abs(),
            ..self
        }
    }

    /// The inbox, reading a `Signature` header within `bounds`.
    #[must_use]
    pub fn bounded(self, bounds: Bounds) -> Self {
        Self { bounds, ..self }
    }

    /// The host it serves.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The delivery, signed as the inbox demands at the time `clock`
    /// tells, before any key is fetched.
    ///
    /// # Errors
    ///
    /// The signature is missing or cannot be read, names an algorithm no
    /// actor's key is used with, leaves out a name the inbox demands, was
    /// signed outside the window, or covers a header the delivery lacks or
    /// holds a line break in; the delivery's `Host` is another host than
    /// the inbox's; or it carries no digest of its body, or a digest that
    /// names another body or no algorithm that is checked.
    pub fn check<'d>(
        &self,
        delivery: Delivery<'d>,
        clock: &impl Clock,
    ) -> Result<Signed<'d>, Error> {
        let presented = Presented::find(delivery.headers, self.bounds)?;
        // An HMAC is keyed by a secret both sides hold, and an actor
        // publishes none.
        if presented.input().algorithm() == Some(AlgorithmName::HmacSha256) {
            return Err(Kind::Algorithm.into());
        }
        let bodied = !delivery.body.is_empty();
        let mut covered: Vec<&str> = self.covered.iter().map(String::as_str).collect();
        if bodied {
            // A body is covered through either digest: the one the
            // signature covers is demanded, and `Digest`, which every
            // server sends, where it covers neither.
            let signs = presented
                .input()
                .covered()
                .iter()
                .any(|name| name == CONTENT_DIGEST);
            covered.push(if signs { CONTENT_DIGEST } else { DIGEST });
        }
        // A window either way: a signature may be made as far ahead as the
        // skew, and as long ago as the skew and nothing more.
        let demands = Demands {
            covered: &covered,
            skew: self.window,
            longest: SignedDuration::ZERO,
        };
        let target = format!("https://{}{}", self.host, delivery.path);
        let request = cavage::Request {
            method: delivery.method,
            target: &target,
            headers: delivery.headers,
        };
        // Only a signature that meets the demands is verified, once its key
        // is fetched and the delivery's request is gone.
        let met = presented.meets(&demands, &request, clock)?.into_owned();
        let host = delivery.headers.get("host").ok_or(Refused::Missing {
            name: "host".to_owned(),
        })?;
        if !host.expose().trim().eq_ignore_ascii_case(&self.host) {
            return Err(Kind::Misdirected.into());
        }
        if bodied {
            // Every digest the delivery carries is checked, the one the
            // signature does not cover too: a reader that trusts the other
            // field would take another body for the one that was signed.
            let mut carried = false;
            for (name, check) in DIGESTS {
                let lines: Vec<String> = delivery
                    .headers
                    .all(name)
                    .map(|value| value.expose().to_string())
                    .collect();
                if lines.is_empty() {
                    continue;
                }
                carried = true;
                check(&lines.join(", "), delivery.body, MOST_DIGEST).map_err(Kind::Digest)?;
            }
            if !carried {
                return Err(Refused::Missing {
                    name: DIGEST.to_owned(),
                }
                .into());
            }
        }
        // Every value it covers is there and on one line, so no key is
        // fetched for a delivery that cannot hold.
        let signed = presented.signing_string(&request)?;
        let name = Parts::new(Framing::BigEndian, NAME)
            .part(signed.expose())
            .digest();
        Ok(Signed {
            met,
            delivery,
            target,
            name,
        })
    }
}

/// A delivery that is signed as its inbox demands, whose key is still to be
/// fetched and its signature checked.
#[derive(Clone)]
pub struct Signed<'d> {
    met: Met<'static>,
    delivery: Delivery<'d>,
    target: String,
    /// Its name, which is nobody's word until its signature holds.
    name: Digest,
}

impl fmt::Debug for Signed<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Signed")
            .field("presented", self.presented())
            .field("delivery", &self.delivery)
            .field("target", &without_credentials(&self.target))
            .finish()
    }
}

impl Signed<'_> {
    /// The id of the key it is signed with.
    #[must_use]
    pub fn key_id(&self) -> &str {
        self.presented().input().key_id()
    }

    /// The signature it carries, still to be checked.
    ///
    /// Neither its bytes nor its key's id tell this delivery from another.
    /// Whoever sees an ECDSA signature writes a second one that holds as
    /// well, and nothing signs the id, which names another key as soon as
    /// an actor lists one key twice. An inbox that refuses a delivery seen
    /// before keeps the [`name`](Verified::name) of the one it verified.
    #[must_use]
    pub fn presented(&self) -> &Presented {
        self.met.presented()
    }

    /// The request for the document of the key it is signed with, as
    /// [`fetch`] makes it.
    ///
    /// # Errors
    ///
    /// As [`fetch`].
    pub fn fetch(&self, rules: &Rules, agent: &str) -> Result<Request, Error> {
        fetch(self.key_id(), rules, agent)
    }

    /// The delivery's sender, where its signature is `owned`'s key's, as
    /// `verifier` checks it, and its activity, read within `rules`, names
    /// that key's owner as its actor, with its own id, where it has one, on
    /// that actor's origin.
    ///
    /// # Errors
    ///
    /// `owned` is another key than the one the signature names, or of a
    /// kind no delivery is signed with; the signature names another
    /// algorithm than the key is used with; the verifier refuses the key;
    /// the signature is not the key's; the activity cannot be read; or it
    /// names another actor, or has its id on another origin.
    pub fn verify<'a>(
        &'a self,
        verifier: &'a impl Verifier,
        owned: &'a Owned,
        rules: &'a Rules,
    ) -> impl Future<Output = Result<Verified, Error>> + Send + 'a {
        // What is known of the key without the verifier is settled first.
        let named = if owned.key_id() == self.key_id() {
            algorithm(owned.key().kind())
        } else {
            Err(Kind::Misnamed.into())
        };
        async move {
            let algorithm = named?;
            let request = cavage::Request {
                method: self.delivery.method,
                target: &self.target,
                headers: self.delivery.headers,
            };
            // A signature that is not the key's is a forgery, which
            // `From<SignatureError>` names so.
            self.met
                .verify(
                    verifier,
                    algorithm,
                    VerifyingKey::Public(owned.key()),
                    &request,
                )
                .await?;
            let activity = Activity::read(self.delivery.body, rules)?;
            let actor = owned.actor();
            let own = activity
                .id()
                .is_none_or(|id| rules.ids.same_origin(id, actor));
            if activity.actor() != actor || !own {
                return Err(Kind::Impersonated.into());
            }
            Ok(Verified {
                actor: actor.to_owned(),
                activity,
                name: self.name,
            })
        }
    }
}

/// The algorithm a key of `kind` signs a delivery with.
fn algorithm(kind: KeyKind) -> Result<Algorithm, Error> {
    match kind {
        KeyKind::Rsa => Ok(Algorithm::RsaPkcs1Sha256),
        KeyKind::Ed25519 => Ok(Algorithm::Ed25519),
        KeyKind::Ec(Curve::P256) => Ok(Algorithm::EcdsaP256Sha256),
        KeyKind::Ec(Curve::P384) => Ok(Algorithm::EcdsaP384Sha384),
        _ => Err(Kind::Algorithm.into()),
    }
}

/// A delivery that passed every check: its sender, and its activity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    actor: String,
    activity: Activity,
    name: Digest,
}

impl Verified {
    /// The actor that sent it, which holds the key it is signed with.
    #[must_use]
    pub fn actor(&self) -> &str {
        &self.actor
    }

    /// Its activity.
    #[must_use]
    pub const fn activity(&self) -> &Activity {
        &self.activity
    }

    /// The delivery's name, by which an inbox knows one it has seen: a
    /// digest of the signing string, which is what the sender signed and
    /// nothing else.
    ///
    /// So one delivery has one name, whatever of it is changed that its
    /// signature still holds for: the signature itself, the id or the
    /// algorithm its header gives, or a header it does not cover. Two that
    /// differ in what is signed, their target, their date or their body,
    /// have two. A sender
    /// that tries again signs anew, and the activity's own
    /// [`id`](Activity::id) is what the two have in common.
    ///
    /// The actor is no part of it, and need not be: the signature covers a
    /// digest of the body, the body names one actor, and that actor holds
    /// the key.
    ///
    /// Keep it for twice the inbox's [window](Inbox::within) from when the
    /// delivery came, ten minutes where nothing else is set. A signature is
    /// taken until the window after the moment it says, which may itself
    /// lie as far ahead. Write it where nothing is there yet, in one step,
    /// and act on the delivery where that was the first: of two copies that
    /// arrive together, a read and then a write lets both by.
    #[must_use]
    pub const fn name(&self) -> &Digest {
        &self.name
    }
}

#[cfg(test)]
mod tests;
