//! Data Integrity proofs by the `eddsa-jcs-2022` cryptosuite: a JSON
//! document that carries its own signature in a `proof` member, made by an
//! Ed25519 key and kept unchanged by whoever passes the document on.
//!
//! The key signs 64 bytes: the SHA-256 of the proof's options, which are
//! the proof without its `proofValue`, and then the SHA-256 of the document
//! without its proof, each written as RFC 8785 writes it. The signature
//! travels in `proofValue` as multibase base58btc.
//!
//! A signer makes an [`Unproved`] of a document with [`unproved`] and
//! [signs](Unproved::sign) it. A receiver reads the proof a document
//! carries with [`shown`], checks that it [`meets`](Shown::meets) its
//! [`Demands`], and [verifies](Met::verify) the [`Met`] proof that answers
//! with the key its [`method`](Shown::method) names: only a proof that
//! meets the demands is verified, and one that does not hold is an error.
//! Which key that is, and whether it may speak for the document, is the
//! receiver's to find out: no key is fetched or kept here.
//!
//! A document is read and written as text. A caller that holds it as a
//! value sets its `proof` member to [`Unproved::proof`] instead, by its
//! parts or, with the `serde` feature, as a `serde_json::Value`, and reads
//! no text again. An integer no double holds has no canonical form, so a
//! document with one is neither proved nor checked: RFC 8785 would sign
//! another number than the one written.
//!
//! One proof is read: a document whose `proof` is a list, a set or a chain
//! of proofs, is refused.

use std::borrow::Cow;
use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_crypto::Hash;
use lunarlight_json::{Document, Integers, Kind, Limits, New, Node, Step, Value, parse};
use lunarlight_said::{Message, Name};

use crate::messages;
use crate::multibase;

mod sign;

pub use sign::SignatureError;

/// The member a proof travels in.
pub const PROOF: &str = "proof";
/// The cryptosuite proved and checked with.
pub const CRYPTOSUITE: &str = "eddsa-jcs-2022";
/// The bytes of an Ed25519 signature.
pub const SIGNATURE_LENGTH: usize = 64;
/// The member holding a JSON-LD context.
const CONTEXT: &str = "@context";
/// The type of a Data Integrity proof.
const PROOF_TYPE: &str = "DataIntegrityProof";
/// The member holding the signature.
const PROOF_VALUE: &str = "proofValue";
/// The member naming a proof's type.
const TYPE: &str = "type";
/// The member naming a proof's cryptosuite.
const SUITE: &str = "cryptosuite";
/// The member naming when a proof was made.
const CREATED: &str = "created";
/// The member naming when a proof expires.
const EXPIRES: &str = "expires";
/// The member naming the signing key.
const METHOD: &str = "verificationMethod";
/// The member naming what a proof is for.
const PURPOSE: &str = "proofPurpose";
/// The members [`unproved`] writes itself, which no other option may name.
const RESERVED: [&str; 8] = [
    TYPE,
    SUITE,
    CREATED,
    EXPIRES,
    METHOD,
    PURPOSE,
    PROOF_VALUE,
    CONTEXT,
];
/// How a proof's times are written: an XML Schema `dateTimeStamp` in UTC.
const TIME_FORMAT: &str = "%Y-%m-%dT%H:%M:%SZ";

/// What is wrong with the shape of a proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// The `proof` member is not one object.
    NotOneObject,
    /// Its `type` is not `DataIntegrityProof`.
    Type,
    /// Its `cryptosuite` is not `eddsa-jcs-2022`.
    Cryptosuite,
    /// Its `proofValue` is not an Ed25519 signature in base58btc.
    Value,
    /// It names no `verificationMethod`.
    Method,
    /// It names no `proofPurpose`.
    Purpose,
    /// Its `created` or its `expires` is not a string.
    Time,
}

impl Shape {
    /// The fault's kind, in `snake_case`, as a vector expects it.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::NotOneObject => "not_one_object",
            Self::Type => "proof_type",
            Self::Cryptosuite => "cryptosuite",
            Self::Value => "proof_value",
            Self::Method => "no_method",
            Self::Purpose => "no_purpose",
            Self::Time => "time",
        }
    }
}

impl Shape {
    const fn message(self) -> Message<'static> {
        match self {
            Self::NotOneObject => messages::shape_not_one_object(),
            Self::Type => messages::shape_proof_type(),
            Self::Cryptosuite => messages::shape_cryptosuite(),
            Self::Value => messages::shape_proof_value(),
            Self::Method => messages::shape_no_method(),
            Self::Purpose => messages::shape_no_purpose(),
            Self::Time => messages::shape_time(),
        }
    }
}

lunarlight_said::says!(Shape);

/// Why a document cannot be proved, or its proof is refused before, or
/// instead of, its signature being checked.
///
/// None holds a value of the document.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProofError {
    /// The text is not JSON within the caller's limits, or the proof would
    /// take it past them.
    Unreadable(Kind),
    /// The document is not a JSON object.
    NotAnObject,
    /// The document carries no proof.
    Unproved,
    /// The proof is not one object of the cryptosuite.
    Shape(Shape),
    /// The proof's context is not the start of the document's.
    Context,
    /// The document or the proof has no canonical form.
    Uncanonical(Kind),
    /// An option to prove with names a member the proof writes itself.
    Reserved {
        /// The member.
        name: String,
    },
    /// The proof is for another purpose than the receiver demands.
    Purpose,
    /// The proof does not say when it was made where the receiver demands
    /// it, or one of its times is not a time.
    Undated,
    /// The proof was made later than now, past the skew.
    Early,
    /// The proof has expired.
    Expired,
}

impl ProofError {
    /// The reason's kind, in `snake_case`, as a vector expects it: a
    /// shape's own kind, or the reason's.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unreadable(_) => "unreadable",
            Self::NotAnObject => "not_an_object",
            Self::Unproved => "unproved",
            Self::Shape(shape) => shape.kind(),
            Self::Context => "context",
            Self::Uncanonical(_) => "uncanonical",
            Self::Reserved { .. } => "reserved",
            Self::Purpose => "purpose",
            Self::Undated => "undated",
            Self::Early => "early",
            Self::Expired => "expired",
        }
    }
}

impl ProofError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Unreadable(kind) => messages::proof_unreadable(kind),
            Self::NotAnObject => messages::proof_not_an_object(),
            Self::Unproved => messages::proof_unproved(),
            Self::Shape(shape) => messages::proof_shape(Name::of(CRYPTOSUITE), shape),
            Self::Context => messages::proof_context(),
            Self::Uncanonical(kind) => messages::proof_uncanonical(kind),
            Self::Reserved { name } => messages::proof_reserved(name),
            Self::Purpose => messages::proof_purpose(),
            Self::Undated => messages::proof_undated(),
            Self::Early => messages::proof_early(),
            Self::Expired => messages::proof_expired(),
        }
    }
}

lunarlight_said::says!(ProofError);

impl std::error::Error for ProofError {}

/// What a proof is made with, beside the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options<'a> {
    /// The verification method: the id under which the signing key's
    /// public half is published.
    pub method: &'a str,
    /// What the proof is for, such as `assertionMethod` for a statement
    /// its maker stands by, or `authentication`.
    pub purpose: &'a str,
    /// When the proof is made.
    pub created: Option<Timestamp>,
    /// After when the proof is not to be accepted.
    pub expires: Option<Timestamp>,
    /// Further options, each a name and a string, such as `domain`,
    /// `challenge` or `nonce`. They are signed with the others.
    pub others: &'a [(&'a str, &'a str)],
}

impl<'a> Options<'a> {
    /// A proof for `purpose` by the key `method` names, with no time and
    /// no further option.
    #[must_use]
    pub const fn new(method: &'a str, purpose: &'a str) -> Self {
        Self {
            method,
            purpose,
            created: None,
            expires: None,
            others: &[],
        }
    }
}

/// A document ready to be proved: the bytes the key signs, and the
/// document the signature completes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unproved {
    /// The document up to its proof.
    before: String,
    /// The proof, with no signature yet.
    proof: Proof,
    /// The document after its proof.
    after: String,
    message: Vec<u8>,
}

impl Unproved {
    /// The bytes the key signs: the SHA-256 of the canonical proof
    /// options, then the SHA-256 of the canonical document.
    #[must_use]
    pub fn message(&self) -> &[u8] {
        &self.message
    }

    /// The document carrying its proof, completed by `signature`: as it
    /// was written, with the proof in place of any it carried, or where
    /// the document's own layout puts a member named `proof`.
    #[must_use]
    pub fn proved(&self, signature: &[u8]) -> String {
        format!(
            "{}{}{}",
            self.before,
            self.proof(signature).to_json(),
            self.after
        )
    }

    /// The proof alone, completed by `signature`: what [`proved`](Self::proved)
    /// puts in the document's `proof` member, for a caller that holds the
    /// document as a value and sets the member itself, without writing the
    /// document as text or reading it again.
    #[must_use]
    pub fn proof(&self, signature: &[u8]) -> Proof {
        Proof {
            value: multibase::encode(signature),
            ..self.proof.clone()
        }
    }
}

/// A proof made by [`Unproved::proof`]: the member a proved document
/// carries as its `proof`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    /// Its options that are strings, by their names, in the order written.
    options: Vec<(String, String)>,
    /// The document's context, as RFC 8785 writes it, where it has one.
    context: Option<String>,
    /// The same context as `serde_json` holds it.
    #[cfg(feature = "serde")]
    held: Option<serde_json::Value>,
    /// The signature, as `proofValue` carries it.
    value: String,
}

impl Proof {
    /// Its options that are strings, each by its name, in the order they
    /// are written: `type`, `cryptosuite`, `created` and `expires` where
    /// they are given, `verificationMethod`, `proofPurpose`, and the
    /// others a signer gave.
    pub fn options(&self) -> impl Iterator<Item = (&str, &str)> {
        self.options
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    /// Its `@context`, the document's own, as RFC 8785 writes it, where
    /// the document has one.
    #[must_use]
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }

    /// Its `proofValue`: the signature, in multibase base58btc.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// It as JSON text, as a proved document carries it: its options,
    /// its `@context`, and its `proofValue` last, with no space.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut members: Vec<(&str, New<'_>)> = self
            .options()
            .map(|(name, value)| (name, New::String(value)))
            .collect();
        members.extend(self.context().map(|context| (CONTEXT, New::Raw(context))));
        members.push((PROOF_VALUE, New::String(&self.value)));
        New::Object(members).compact()
    }

    /// It as `serde_json` holds a value, for a caller that holds its
    /// documents so: the same members [`to_json`](Self::to_json) writes,
    /// with no text written or read.
    #[cfg(feature = "serde")]
    #[must_use]
    pub fn to_serde(&self) -> serde_json::Value {
        let mut members: serde_json::Map<String, serde_json::Value> = self
            .options
            .iter()
            .map(|(name, value)| (name.clone(), serde_json::Value::String(value.clone())))
            .collect();
        if let Some(context) = &self.held {
            members.insert(CONTEXT.to_owned(), context.clone());
        }
        members.insert(
            PROOF_VALUE.to_owned(),
            serde_json::Value::String(self.value.clone()),
        );
        serde_json::Value::Object(members)
    }
}

/// `document`, without any proof it carries, ready to be proved as
/// `options` say, read within `limits`.
///
/// The proof's options take the document's `@context`, where it has one,
/// as the cryptosuite asks: the terms of the proof are then read as the
/// document reads its own.
///
/// # Errors
///
/// The text is not a JSON object within `limits`, the proof would take it
/// past them, an option names a member the proof writes itself, or the
/// document has no canonical form.
pub fn unproved(
    document: &str,
    options: &Options<'_>,
    limits: Limits,
) -> Result<Unproved, ProofError> {
    let read = read(document, limits)?;
    let (members, _) = carried(&read)?;
    let time = |at: Timestamp| at.strftime(TIME_FORMAT).to_string();
    let mut written = vec![
        (TYPE, PROOF_TYPE.to_owned()),
        (SUITE, CRYPTOSUITE.to_owned()),
    ];
    written.extend(options.created.map(|at| (CREATED, time(at))));
    written.extend(options.expires.map(|at| (EXPIRES, time(at))));
    written.push((METHOD, options.method.to_owned()));
    written.push((PURPOSE, options.purpose.to_owned()));
    for (name, value) in options.others {
        if RESERVED.contains(name) {
            return Err(ProofError::Reserved {
                name: (*name).to_owned(),
            });
        }
        written.push((*name, (*value).to_owned()));
    }
    let held = member(&members, CONTEXT);
    let context = held
        .map(|context| context.canonical(Integers::Exact))
        .transpose()
        .map_err(|error| ProofError::Uncanonical(error.reason()))?;
    let mut options: Vec<(&str, New<'_>)> = written
        .iter()
        .map(|(name, value)| (*name, New::String(value)))
        .collect();
    options.extend(
        context
            .as_deref()
            .map(|context| (CONTEXT, New::Raw(context))),
    );
    let options = New::Object(options).compact();
    let bare = New::Object(without(&members, PROOF).collect()).compact();
    let message = [hash(&options, limits)?, hash(&bare, limits)?].concat();
    // The proof's place is found by letting the document lay out a member
    // of its name, and reading where its value went.
    let placed = read
        .put(&[Step::Key(PROOF)], &New::Null)
        .and_then(|edits| edits.apply(document))
        .map_err(|error| ProofError::Unreadable(error.reason()))?;
    let again = self::read(&placed, limits)?;
    let place = again
        .root()
        .get(Step::Key(PROOF))
        .map(|proof| proof.span())
        .unwrap_or_default();
    // A context with a canonical form holds no number past the largest
    // double, so `serde_json` holds every value of it.
    #[cfg(feature = "serde")]
    let held = held
        .map(|context| context.to_serde())
        .transpose()
        .map_err(|error| ProofError::Uncanonical(error.reason()))?;
    Ok(Unproved {
        before: placed.get(..place.start).unwrap_or_default().to_owned(),
        proof: Proof {
            options: written
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
            context,
            #[cfg(feature = "serde")]
            held,
            value: String::new(),
        },
        after: placed.get(place.end..).unwrap_or_default().to_owned(),
        message,
    })
}

/// A proof shown on a document: its options, its signature, and the bytes
/// that must be what the key signed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// Every option of the proof that is a string, as it reads, by its
    /// name. A name is there once: a proof that repeats one is refused
    /// before it is shown, as its canonical form refuses the object.
    options: BTreeMap<String, String>,
    signature: Vec<u8>,
    message: Vec<u8>,
}

impl Shown {
    /// The option `name` of the proof, where it has it and it is a string:
    /// its `domain`, its `challenge` or its `nonce`, which the receiver
    /// that asked for one compares with what it asked for.
    #[must_use]
    pub fn option(&self, name: &str) -> Option<&str> {
        self.options.get(name).map(String::as_str)
    }

    /// The verification method the proof names: the signing key's id.
    #[must_use]
    pub fn method(&self) -> &str {
        self.option(METHOD).unwrap_or_default()
    }

    /// What the proof is for.
    #[must_use]
    pub fn purpose(&self) -> &str {
        self.option(PURPOSE).unwrap_or_default()
    }

    /// When the proof was made, as written, where it says.
    #[must_use]
    pub fn created(&self) -> Option<&str> {
        self.option(CREATED)
    }

    /// When the proof expires, as written, where it says.
    #[must_use]
    pub fn expires(&self) -> Option<&str> {
        self.option(EXPIRES)
    }

    /// The signature.
    #[must_use]
    pub fn signature(&self) -> &[u8] {
        &self.signature
    }

    /// The bytes the key must have signed.
    #[must_use]
    pub fn message(&self) -> &[u8] {
        &self.message
    }

    /// The proof as it meets `demands` at the time `clock` tells, which
    /// alone can be [verified](Met::verify): it is for their purpose, says
    /// when it was made where they ask, was not made later than now and has
    /// not expired, within the skew.
    ///
    /// A proof checked before it meets what is demanded of it may hold for
    /// a purpose it was never made for, or long after it expired, so the
    /// crate checks it through what this answers and no other way.
    ///
    /// # Errors
    ///
    /// The first demand it fails.
    pub fn meets(&self, demands: &Demands<'_>, clock: &impl Clock) -> Result<Met<'_>, ProofError> {
        if self.purpose() != demands.purpose {
            return Err(ProofError::Purpose);
        }
        let time = |written: Option<&str>| {
            written
                .map(|written| {
                    written
                        .parse::<Timestamp>()
                        .map_err(|_| ProofError::Undated)
                })
                .transpose()
        };
        let created = time(self.created())?;
        let expires = time(self.expires())?;
        if demands.created && created.is_none() {
            return Err(ProofError::Undated);
        }
        let now = clock.now();
        if created.is_some_and(|created| created > now.saturating_add(demands.skew).unwrap_or(now))
        {
            return Err(ProofError::Early);
        }
        if expires.is_some_and(|expires| expires < now.saturating_sub(demands.skew).unwrap_or(now))
        {
            return Err(ProofError::Expired);
        }
        Ok(Met {
            shown: Cow::Borrowed(self),
        })
    }
}

/// A proof that meets what its receiver demands of it, still to be
/// [verified](Met::verify).
///
/// Only [`Shown::meets`] makes one, so a proof is checked only once it is
/// for the receiver's purpose and is live.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "a proof that meets its demands is verified before it is trusted"]
pub struct Met<'a> {
    shown: Cow<'a, Shown>,
}

impl Met<'_> {
    /// The proof that meets the demands.
    #[must_use]
    pub fn shown(&self) -> &Shown {
        &self.shown
    }

    /// The same, holding its own proof, for a receiver that verifies it
    /// after the document it came with is gone.
    pub fn into_owned(self) -> Met<'static> {
        Met {
            shown: Cow::Owned(self.shown.into_owned()),
        }
    }
}

/// What a receiver demands of a proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Demands<'a> {
    /// What the proof must be for: a proof made to log in is no statement
    /// its maker stands by.
    pub purpose: &'a str,
    /// Whether it must say when it was made.
    pub created: bool,
    /// How far the maker's clock and the receiver's may differ: how long
    /// its creation may lie ahead of now, and its expiry behind.
    pub skew: SignedDuration,
}

impl<'a> Demands<'a> {
    /// That it is for `purpose`, within a minute of skew, and no more. A
    /// minute covers clocks kept by NTP.
    #[must_use]
    pub const fn new(purpose: &'a str) -> Self {
        Self {
            purpose,
            created: false,
            skew: SignedDuration::from_mins(1),
        }
    }
}

/// The proof `document` carries, with the bytes its signature must be of,
/// read within `limits`.
///
/// A proof that names a `@context` is checked over the document with that
/// context in place of its own, which must start with it: whoever passed
/// the document on may have added to its context, and nothing else.
///
/// # Errors
///
/// The text is not a JSON object within `limits`, it carries no proof, its
/// proof is not one object of the cryptosuite, the contexts disagree, or
/// the document has no canonical form.
pub fn shown(document: &str, limits: Limits) -> Result<Shown, ProofError> {
    let read = read(document, limits)?;
    let (members, proof) = carried(&read)?;
    let Value::Object(proof) = proof.ok_or(ProofError::Unproved)?.value() else {
        return Err(ProofError::Shape(Shape::NotOneObject));
    };
    let proof: Vec<Node<'_>> = proof.members().collect();
    let text = |name: &str| member(&proof, name).map(|value| value.as_str());
    for (name, expected, wrong) in [
        (TYPE, PROOF_TYPE, Shape::Type),
        (SUITE, CRYPTOSUITE, Shape::Cryptosuite),
    ] {
        if text(name).flatten() != Some(expected) {
            return Err(ProofError::Shape(wrong));
        }
    }
    let signature = text(PROOF_VALUE)
        .flatten()
        .and_then(|written| multibase::decode(written, SIGNATURE_LENGTH))
        .filter(|signature| signature.len() == SIGNATURE_LENGTH)
        .ok_or(ProofError::Shape(Shape::Value))?;
    for (name, wrong) in [(METHOD, Shape::Method), (PURPOSE, Shape::Purpose)] {
        if text(name).flatten().is_none() {
            return Err(ProofError::Shape(wrong));
        }
    }
    if [CREATED, EXPIRES]
        .into_iter()
        .any(|name| text(name) == Some(None))
    {
        return Err(ProofError::Shape(Shape::Time));
    }
    let context = member(&proof, CONTEXT);
    let held = member(&members, CONTEXT);
    if let Some(context) = context
        && !starts(held, context)?
    {
        return Err(ProofError::Context);
    }
    // The document is hashed with the proof's context in place of its own.
    let bare = New::Object(
        written(&members)
            .filter(|(name, _)| *name != PROOF)
            .map(|(name, value)| match context {
                Some(context) if name == CONTEXT => (name, New::Raw(context.raw())),
                _ => (name, New::Raw(value)),
            })
            .collect(),
    )
    .compact();
    let options = New::Object(without(&proof, PROOF_VALUE).collect()).compact();
    let message = [hash(&options, limits)?, hash(&bare, limits)?].concat();
    Ok(Shown {
        options: named(&proof)
            .filter(|(name, _)| *name != PROOF_VALUE)
            .filter_map(|(name, value)| Some((name.to_owned(), value.as_str()?.to_owned())))
            .collect(),
        signature,
        message,
    })
}

/// `text` read as JSON within `limits`.
fn read(text: &str, limits: Limits) -> Result<Document<'_>, ProofError> {
    parse(text, &lunarlight_json::Options::new().limits(limits))
        .map_err(|error| ProofError::Unreadable(error.reason()))
}

/// The members of the object `document` is, and the proof it carries.
///
/// A document with two members named `proof` is refused as one that has
/// no canonical form: taking both out would hide that it repeats a key.
fn carried<'a>(
    document: &'a Document<'_>,
) -> Result<(Vec<Node<'a>>, Option<Node<'a>>), ProofError> {
    let Value::Object(object) = document.root().value() else {
        return Err(ProofError::NotAnObject);
    };
    let members: Vec<Node<'a>> = object.members().collect();
    if named(&members).filter(|(name, _)| *name == PROOF).count() > 1 {
        return Err(ProofError::Uncanonical(Kind::Repeated));
    }
    let proof = member(&members, PROOF);
    Ok((members, proof))
}

/// Each of `members` with what its key says.
fn named<'a, 'n>(members: &'n [Node<'a>]) -> impl Iterator<Item = (&'a str, Node<'a>)> + 'n {
    members
        .iter()
        .filter_map(|member| Some((member.key()?.name(), *member)))
}

/// The member `name` among `members`: the first, where a key repeats, and
/// then the canonical form refuses the object.
fn member<'a>(members: &[Node<'a>], name: &str) -> Option<Node<'a>> {
    named(members)
        .find(|(held, _)| *held == name)
        .map(|(_, value)| value)
}

/// Each of `members` with what its key says, and its value as it is
/// written.
fn written<'a, 'n>(members: &'n [Node<'a>]) -> impl Iterator<Item = (&'a str, &'a str)> + 'n {
    members
        .iter()
        .filter_map(|member| Some((member.key()?.name(), member.raw())))
}

/// Each of `members` but those named `name`, with what its key says and
/// its value as it is written.
fn without<'a, 'n>(
    members: &'n [Node<'a>],
    name: &'n str,
) -> impl Iterator<Item = (&'a str, New<'a>)> + 'n {
    written(members)
        .filter(move |(held, _)| *held != name)
        .map(|(held, value)| (held, New::Raw(value)))
}

/// The SHA-256 of `text`'s canonical form.
fn hash(text: &str, limits: Limits) -> Result<Vec<u8>, ProofError> {
    let canonical = read(text, limits)?
        .canonical(Integers::Exact)
        .map_err(|error| ProofError::Uncanonical(error.reason()))?;
    Ok(Hash::Sha256.digest(canonical.as_bytes()))
}

/// Whether the document's context `held` starts with every value of the
/// proof's context `context`, in order. A context that is no list is a
/// list of itself.
fn starts(held: Option<Node<'_>>, context: Node<'_>) -> Result<bool, ProofError> {
    let listed = |node: Node<'_>| -> Result<Vec<String>, ProofError> {
        let items = match node.value() {
            Value::Array(items) => items.items().collect(),
            _ => vec![node],
        };
        items
            .iter()
            .map(|item| item.canonical(Integers::Exact))
            .collect::<Result<_, _>>()
            .map_err(|error| ProofError::Uncanonical(error.reason()))
    };
    let Some(held) = held else {
        return Ok(false);
    };
    Ok(listed(held)?.starts_with(&listed(context)?))
}

#[cfg(test)]
mod tests;
