//! The HTTP signatures of the draft RFC 9421 came of,
//! `draft-cavage-http-signatures`, which many servers still send and
//! expect: one `Signature` header of `keyId`, `algorithm`, `headers`,
//! `signature`, `created` and `expires`, made over a signing string of the
//! request's method and path and the headers it names.
//!
//! A signer builds an [`Input`] of the key's id and the names it covers,
//! and [signs](Input::sign) the request, which gives the header to send.
//! A receiver reads the header with [`Presented::find`], checks that it
//! [`meets`](Presented::meets) its [`Demands`], and
//! [verifies](Met::verify) the [`Met`] signature that answers with the key
//! its [`key_id`](Input::key_id) names: only a signature that meets the
//! demands is verified, and one that does not hold is an error. A body is
//! covered through the `Digest` header, which [`digest`] writes and
//! checks.
//!
//! The draft changed between its versions, and what is read here is what
//! any of them writes: `(created)` and `(expires)` beside
//! `(request-target)`, a signature that names no headers covering
//! `(created)` where it says when it was made and `Date` where it does
//! not, and `hs2019` or no `algorithm` at all leaving the algorithm to
//! what the receiver knows of the key.
//!
//! The signing string holds the values of the headers it covers, an
//! `Authorization` among them where one is covered, so it is handed out as
//! a [`Secret`].

use std::borrow::Cow;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::{Clock, whole_second};
use lunarlight_crypto::Algorithm;
use lunarlight_http::Headers;
use lunarlight_said::Message;
use lunarlight_secret::Secret;

use crate::message::combined;
use crate::message::target::Target;
use crate::messages;

pub mod digest;
mod header;
mod sign;

pub use crate::message::Request;
pub use sign::SignatureError;

/// The header the signature travels in.
pub const SIGNATURE: &str = "signature";
/// The header saying when the request was made, where the signature does
/// not.
pub const DATE: &str = "date";
/// The name the request's method and path are covered by.
pub const REQUEST_TARGET: &str = "(request-target)";
/// The name the signature's `created` is covered by.
pub const CREATED: &str = "(created)";
/// The name the signature's `expires` is covered by.
pub const EXPIRES: &str = "(expires)";

/// A name the draft's registry gives an algorithm.
///
/// `rsa-sha1` is in the registry and not here: a signature over SHA-1 is
/// one an attacker can make.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlgorithmName {
    /// `hs2019`: the algorithm is whatever the receiver knows the key to
    /// be used with, and the name says nothing about it.
    Hs2019,
    /// `rsa-sha256`: RSASSA-PKCS1-v1_5 over SHA-256.
    RsaSha256,
    /// `hmac-sha256`: HMAC over SHA-256.
    HmacSha256,
    /// `ecdsa-sha256`: ECDSA on P-256 over SHA-256.
    EcdsaSha256,
}

// `AlgorithmName::named`, the name an `algorithm` parameter writes as the one
// asked for, where it is one of these.
lunarlight_named::named!(AlgorithmName);

impl AlgorithmName {
    /// Every name, in the order they are declared.
    pub const ALL: [Self; 4] = [
        Self::Hs2019,
        Self::RsaSha256,
        Self::HmacSha256,
        Self::EcdsaSha256,
    ];

    /// The name, as the `algorithm` parameter writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hs2019 => "hs2019",
            Self::RsaSha256 => "rsa-sha256",
            Self::HmacSha256 => "hmac-sha256",
            Self::EcdsaSha256 => "ecdsa-sha256",
        }
    }

    /// The algorithm the name means, or nothing for `hs2019`, which
    /// leaves it to the key.
    #[must_use]
    pub const fn algorithm(self) -> Option<Algorithm> {
        match self {
            Self::Hs2019 => None,
            Self::RsaSha256 => Some(Algorithm::RsaPkcs1Sha256),
            Self::HmacSha256 => Some(Algorithm::HmacSha256),
            Self::EcdsaSha256 => Some(Algorithm::EcdsaP256Sha256),
        }
    }
}

/// A time of the signature: as it is written, which is what is signed,
/// and when that is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    written: String,
    at: Timestamp,
}

impl Stamp {
    /// The time `at`, written as the whole second it is in.
    fn of(at: Timestamp) -> Self {
        Self {
            written: whole_second(at).to_string(),
            at,
        }
    }

    /// The time `written` says: seconds since the Unix epoch, with or
    /// without a decimal fraction, which the draft allows and which is
    /// signed as written and read to the second.
    fn read(written: &str) -> Option<Self> {
        let (whole, fraction) = match written.split_once('.') {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (written, None),
        };
        let digits =
            |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        if !digits(whole) || !fraction.is_none_or(digits) {
            return None;
        }
        let at = Timestamp::from_second(whole.parse().ok()?).ok()?;
        Some(Self {
            written: written.to_owned(),
            at,
        })
    }
}

/// What a covered name names.
enum Covered<'n> {
    /// The request's method and path.
    Target,
    /// The signature's `created`.
    Created,
    /// The signature's `expires`.
    Expires,
    /// A header of the request.
    Header(&'n str),
}

impl<'n> Covered<'n> {
    /// What `name` names: one of the three in parentheses, or a header by
    /// its name in lower case.
    fn read(name: &'n str) -> Result<Self, CheckError> {
        match name {
            REQUEST_TARGET => Ok(Self::Target),
            CREATED => Ok(Self::Created),
            EXPIRES => Ok(Self::Expires),
            other if other.starts_with('(') => Err(CheckError::Component),
            header => {
                let token = !header.is_empty()
                    && header.bytes().all(|byte| {
                        byte.is_ascii_lowercase()
                            || byte.is_ascii_digit()
                            || b"!#$%&'*+-.^_`|~".contains(&byte)
                    });
                token
                    .then_some(Self::Header(header))
                    .ok_or(CheckError::Malformed { field: SIGNATURE })
            }
        }
    }
}

/// What one signature says of itself: the key's id, the algorithm's name,
/// the names it covers, in order, and when it was made and expires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    key_id: String,
    algorithm: Option<AlgorithmName>,
    covered: Vec<String>,
    created: Option<Stamp>,
    expires: Option<Stamp>,
}

impl Input {
    /// A signature by the key `key_id` names, covering `covered` in order:
    /// header names, in any case, and [`REQUEST_TARGET`], [`CREATED`] and
    /// [`EXPIRES`]. It names no algorithm and no time yet.
    #[must_use]
    pub fn new<N: AsRef<str>>(key_id: &str, covered: impl IntoIterator<Item = N>) -> Self {
        Self {
            key_id: key_id.to_owned(),
            algorithm: None,
            covered: covered
                .into_iter()
                .map(|name| name.as_ref().to_ascii_lowercase())
                .collect(),
            created: None,
            expires: None,
        }
    }

    /// With `algorithm` as the name the header writes.
    #[must_use]
    pub fn with_algorithm(mut self, algorithm: AlgorithmName) -> Self {
        self.algorithm = Some(algorithm);
        self
    }

    /// With `created`, when the signature is made, written as the whole
    /// second `at` is in.
    #[must_use]
    pub fn with_created(mut self, at: Timestamp) -> Self {
        self.created = Some(Stamp::of(at));
        self
    }

    /// With `expires`, after which the signature is not to be accepted,
    /// written as the whole second `at` is in.
    #[must_use]
    pub fn with_expires(mut self, at: Timestamp) -> Self {
        self.expires = Some(Stamp::of(at));
        self
    }

    /// The id of the key that signs.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// The algorithm's name, where the header writes one.
    #[must_use]
    pub const fn algorithm(&self) -> Option<AlgorithmName> {
        self.algorithm
    }

    /// The names covered, in order and in lower case.
    #[must_use]
    pub fn covered(&self) -> &[String] {
        &self.covered
    }

    /// When the signature was made, where it says.
    #[must_use]
    pub fn created(&self) -> Option<Timestamp> {
        self.created.as_ref().map(|stamp| stamp.at)
    }

    /// When the signature expires, where it says.
    #[must_use]
    pub fn expires(&self) -> Option<Timestamp> {
        self.expires.as_ref().map(|stamp| stamp.at)
    }

    /// Whether `name` is among the names covered.
    fn covers(&self, name: &str) -> bool {
        self.covered.iter().any(|covered| covered == name)
    }

    /// The signing string of `request`: the bytes the key signs, a line of
    /// `name: value` for each name covered, in order.
    ///
    /// A header sent more than once is covered as its values joined by
    /// `, `, each trimmed.
    ///
    /// # Errors
    ///
    /// The signature covers nothing, a name is none the draft knows or no
    /// header's, the request lacks what a name covers, its target cannot
    /// be read, a value holds a line break, or `(created)` or `(expires)`
    /// is covered under an algorithm name the draft forbids them with.
    pub fn signing_string(&self, request: &Request<'_>) -> Result<Secret<Vec<u8>>, CheckError> {
        if self.covered.is_empty() {
            return Err(CheckError::Nothing);
        }
        // The draft has the names that say the algorithm themselves
        // refuse a signature's own times: they are older than those.
        let legacy = self
            .algorithm
            .is_some_and(|named| named.algorithm().is_some());
        let mut lines = Vec::with_capacity(self.covered.len());
        for name in &self.covered {
            let missing = || CheckError::Missing { name: name.clone() };
            let stamp = |stamp: &Option<Stamp>| match stamp {
                _ if legacy => Err(CheckError::Legacy),
                Some(stamp) => Ok(stamp.written.clone()),
                None => Err(missing()),
            };
            let value = match Covered::read(name)? {
                Covered::Target => target(request)?,
                Covered::Created => stamp(&self.created)?,
                Covered::Expires => stamp(&self.expires)?,
                Covered::Header(header) => combined(request.headers, header)
                    .ok_or_else(missing)?
                    .expose()
                    .as_str()
                    .to_owned(),
            };
            if value.contains(['\r', '\n']) {
                return Err(CheckError::Broken { name: name.clone() });
            }
            lines.push(format!("{name}: {value}"));
        }
        Ok(Secret::new(lines.join("\n").into_bytes()))
    }
}

/// The value `(request-target)` covers: the method in lower case, a space,
/// and the path and the query as they were sent.
fn target(request: &Request<'_>) -> Result<String, CheckError> {
    let target = Target::read(request.target).ok_or(CheckError::Target)?;
    let method = request.method.to_ascii_lowercase();
    Ok(match target.query {
        Some(query) => format!("{method} {}?{query}", target.path),
        None => format!("{method} {}", target.path),
    })
}

/// How much of a `Signature` header a receiver reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// The most bytes of the header.
    pub most: usize,
    /// The most names it may cover: each is a header looked up and a line
    /// of the signing string.
    pub covered: usize,
}

impl Bounds {
    /// 8192 bytes, covering 16 names: a signature of an RSA key of 4096
    /// bits is under 700 bytes of base64, and a request is signed over a
    /// handful of headers.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            most: 8192,
            covered: 16,
        }
    }
}

impl Default for Bounds {
    fn default() -> Self {
        Self::new()
    }
}

/// A signature a request carries: what it says of itself, and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presented {
    input: Input,
    signature: Vec<u8>,
}

impl Presented {
    /// The signature the `Signature` header of `headers` carries, read
    /// within `bounds`.
    ///
    /// # Errors
    ///
    /// The request carries no such header or more than one, it is longer
    /// than is read or not in the draft's form, it names an algorithm or a
    /// component the draft does not, or it covers nothing or more names
    /// than are read.
    pub fn find(headers: &Headers, bounds: Bounds) -> Result<Self, CheckError> {
        let mut lines = headers.all(SIGNATURE);
        let line = lines.next().ok_or(CheckError::Unsigned)?;
        if lines.next().is_some() {
            return Err(CheckError::Malformed { field: SIGNATURE });
        }
        Self::read(&line.expose(), bounds)
    }

    /// The signature `value` writes, as the `Signature` header does and as
    /// `Authorization` does after its `Signature` scheme, read within
    /// `bounds`.
    ///
    /// # Errors
    ///
    /// As [`find`](Self::find), but for the header's absence.
    pub fn read(value: &str, bounds: Bounds) -> Result<Self, CheckError> {
        header::read(value, bounds)
    }

    /// What it says of itself.
    #[must_use]
    pub const fn input(&self) -> &Input {
        &self.input
    }

    /// Its bytes, as the header carries them: an ECDSA signature as DER.
    ///
    /// They are no name of the request: a second ECDSA signature that holds
    /// is made of the first by whoever sees it. Nor is the key's id, which
    /// nothing signs. A receiver that knows a request it has seen goes by
    /// the [`signing_string`](Self::signing_string), once it is verified.
    #[must_use]
    pub fn signature(&self) -> &[u8] {
        &self.signature
    }

    /// The signing string of `request` it must be the signature of.
    ///
    /// # Errors
    ///
    /// As [`Input::signing_string`].
    pub fn signing_string(&self, request: &Request<'_>) -> Result<Secret<Vec<u8>>, CheckError> {
        self.input.signing_string(request)
    }

    /// The signature as it meets `demands` for `request` at the time
    /// `clock` tells, which alone can be [verified](Met::verify): it covers
    /// every name they ask for, was not made later than now and has not
    /// expired, within the skew, and was signed no longer ago than they
    /// allow.
    ///
    /// A signature checked before it meets what is demanded of it may hold
    /// for a request it was never meant for, or for one long gone, so the
    /// crate checks it through what this answers and no other way.
    ///
    /// When it was signed is its `created` where it covers `(created)`,
    /// and the request's `Date` where it covers that: a time the signature
    /// does not cover is one anybody can write.
    ///
    /// # Errors
    ///
    /// The first demand it fails.
    pub fn meets(
        &self,
        demands: &Demands<'_>,
        request: &Request<'_>,
        clock: &impl Clock,
    ) -> Result<Met<'_>, CheckError> {
        let input = &self.input;
        if let Some(left_out) = demands.covered.iter().find(|name| !input.covers(name)) {
            return Err(CheckError::Uncovered {
                name: (*left_out).to_owned(),
            });
        }
        let now = clock.now();
        let ahead = now.saturating_add(demands.skew).unwrap_or(now);
        let behind = now.saturating_sub(demands.skew).unwrap_or(now);
        if input.created().is_some_and(|created| created > ahead) {
            return Err(CheckError::Early);
        }
        if input.expires().is_some_and(|expires| expires < behind) {
            return Err(CheckError::Expired);
        }
        let signed = if input.covers(CREATED) {
            input.created()
        } else if input.covers(DATE) {
            Some(date(request.headers)?)
        } else {
            None
        };
        let signed = signed.ok_or(CheckError::Undated)?;
        if signed > ahead {
            return Err(CheckError::Early);
        }
        // An age is measured against the receiver's clock, so the skew is
        // allowed for.
        if now.duration_since(signed).saturating_sub(demands.skew) > demands.longest {
            return Err(CheckError::Stale);
        }
        Ok(Met {
            presented: Cow::Borrowed(self),
        })
    }
}

/// A signature that meets what its receiver demands of it, still to be
/// [verified](Met::verify).
///
/// Only [`Presented::meets`] makes one, so a signature is checked only
/// once it covers what its receiver demands and is live.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "a signature that meets its demands is verified before it is trusted"]
pub struct Met<'a> {
    presented: Cow<'a, Presented>,
}

impl Met<'_> {
    /// The signature that meets the demands.
    #[must_use]
    pub fn presented(&self) -> &Presented {
        &self.presented
    }

    /// The same, holding its own signature, for a receiver that verifies
    /// it after the request it came with is gone, once it has fetched the
    /// key.
    pub fn into_owned(self) -> Met<'static> {
        Met {
            presented: Cow::Owned(self.presented.into_owned()),
        }
    }
}

/// When the `Date` header of `headers` says the request was made.
fn date(headers: &Headers) -> Result<Timestamp, CheckError> {
    let written = headers.get(DATE).ok_or_else(|| CheckError::Missing {
        name: DATE.to_owned(),
    })?;
    jiff::fmt::rfc2822::parse(written.expose().trim())
        .map(|at| at.timestamp())
        .map_err(|_| CheckError::Malformed { field: DATE })
}

/// What a receiver demands of a signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Demands<'a> {
    /// The names it must cover, in lower case: [`REQUEST_TARGET`], so that
    /// it is for this method and path, `host`, so that it is for this
    /// server, [`CREATED`] or `date`, and `digest` where the request has a
    /// body.
    pub covered: &'a [&'a str],
    /// How far the sender's clock and the receiver's may differ: how long
    /// its signing may lie ahead of now, and its expiry behind.
    pub skew: SignedDuration,
    /// The longest ago it may have been signed, less the skew: for as long
    /// a request that was overheard can be sent again.
    pub longest: SignedDuration,
}

impl<'a> Demands<'a> {
    /// That it covers `covered`, within a minute of skew, signed at most
    /// five minutes ago. A minute covers clocks kept by NTP, and five the
    /// time a request waits in a sender's queue.
    #[must_use]
    pub const fn new(covered: &'a [&'a str]) -> Self {
        Self {
            covered,
            skew: SignedDuration::from_mins(1),
            longest: SignedDuration::from_mins(5),
        }
    }
}

/// Why a signature shown with a request is refused before, or instead of,
/// its bytes being checked.
///
/// None holds a value of the request: a header may carry a credential.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckError {
    /// The request carries no `Signature` header.
    Unsigned,
    /// The header is longer than the receiver reads.
    TooLong {
        /// The most bytes read.
        most: usize,
    },
    /// A header is not in its form: the `Signature` header's parameters,
    /// its key id, its signature, a time or a name it covers, or the
    /// `Date` header's date.
    Malformed {
        /// The header.
        field: &'static str,
    },
    /// The header names an algorithm that is not one of [`AlgorithmName`].
    Algorithm,
    /// The signature covers more names than the receiver reads.
    TooMany {
        /// The most names read.
        most: usize,
    },
    /// The signature covers a name in parentheses that the draft does not
    /// know.
    Component,
    /// The signature covers nothing.
    Nothing,
    /// The key's id cannot be written in a header: it is empty, or holds a
    /// quote or a character that is not printable ASCII.
    KeyId,
    /// The request lacks what a covered name names.
    Missing {
        /// The name.
        name: String,
    },
    /// A covered value holds a line break, which would forge a line of the
    /// signing string.
    Broken {
        /// The name.
        name: String,
    },
    /// The request's target is not an absolute URI with a host, or it
    /// holds user information.
    Target,
    /// `(created)` or `(expires)` is covered under an algorithm name that
    /// says the algorithm itself, which the draft forbids.
    Legacy,
    /// The signature leaves out a name the receiver demands.
    Uncovered {
        /// The name.
        name: String,
    },
    /// The signature covers neither `(created)` nor `Date`, or covers
    /// `(created)` and says none.
    Undated,
    /// The signature was made later than now, past the skew.
    Early,
    /// The signature has expired.
    Expired,
    /// The signature was made longer ago than the receiver allows.
    Stale,
}

impl CheckError {
    /// The reason's kind, in `snake_case`, as a vector expects it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unsigned => "unsigned",
            Self::TooLong { .. } => "too_long",
            Self::Malformed { .. } => "malformed",
            Self::Algorithm => "algorithm",
            Self::TooMany { .. } => "too_many",
            Self::Component => "component",
            Self::Nothing => "nothing",
            Self::KeyId => "key_id",
            Self::Missing { .. } => "missing",
            Self::Broken { .. } => "broken",
            Self::Target => "target",
            Self::Legacy => "legacy",
            Self::Uncovered { .. } => "uncovered",
            Self::Undated => "undated",
            Self::Early => "early",
            Self::Expired => "expired",
            Self::Stale => "stale",
        }
    }
}

impl CheckError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Unsigned => messages::draft_unsigned(),
            Self::TooLong { most } => messages::draft_too_long(*most),
            Self::Malformed { field } => messages::draft_malformed(field),
            Self::Algorithm => messages::draft_algorithm(),
            Self::TooMany { most } => messages::draft_too_many(*most),
            Self::Component => messages::draft_component(),
            Self::Nothing => messages::draft_nothing(),
            Self::KeyId => messages::draft_key_id(),
            Self::Missing { name } => messages::draft_missing(name),
            Self::Broken { name } => messages::draft_broken(name),
            Self::Target => messages::target(),
            Self::Legacy => messages::draft_legacy(),
            Self::Uncovered { name } => messages::refused_uncovered(name),
            Self::Undated => messages::draft_undated(),
            Self::Early => messages::refused_early(),
            Self::Expired => messages::refused_expired(),
            Self::Stale => messages::draft_stale(),
        }
    }
}

lunarlight_said::says!(CheckError);

impl std::error::Error for CheckError {}

#[cfg(test)]
mod tests;
