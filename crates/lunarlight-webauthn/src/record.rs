//! What a relying party keeps of a passkey once it is registered.

use lunarlight_crypto::{CoseKey, PublicKey};
use lunarlight_encoding::{decode_base64url, encode_base64url};
use lunarlight_http::idempotency::uuid_text;
use serde_json::{Map, Value, json};

use crate::encoding::from_uuid;
use crate::error::{Error, Kind};
use crate::party::Format;

/// The most bytes of a passkey's id, which Web Authentication has a
/// relying party refuse more than.
pub const MOST_ID_BYTES: usize = 1023;

/// The most bytes of a user's handle.
pub const MOST_USER_BYTES: usize = 64;

/// The most transports kept of a passkey: Web Authentication names six.
pub const MOST_TRANSPORTS: usize = 8;

/// The most characters of a transport's name.
pub const MOST_TRANSPORT_CHARS: usize = 32;

/// The most bytes a record's JSON is read from: a passkey's id, an
/// ML-DSA-87 key and the rest, in base64url, with room to spare.
pub const MOST_RECORD_BYTES: usize = 16 * 1024;

/// What the authenticator's attestation vouched for.
///
/// With the format beside it, it is the attestation type Web
/// Authentication names: `packed` and `fido-u2f` certified are Basic or
/// `AttCA` attestation, which only knowledge of the model tells apart,
/// `tpm` certified is `AttCA`, `android-key` certified is Basic, and
/// `apple` certified is Anonymization CA. A `compound` attestation
/// vouched for what the most of its statements did, in the order
/// none, self-signed, uncertified, certified past its end, certified, as
/// each of them held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Attestation {
    /// Nothing: the format was `none`.
    None,
    /// That the authenticator holds the passkey's private key, which it
    /// signed the attestation with, and nothing of what it is.
    SelfSigned,
    /// That the authenticator is of a model one of the relying party's
    /// roots vouches for, by a chain of certificates to it.
    Certified,
    /// The same, by a chain with a certificate past its end: one of a key
    /// put into an Android phone in the factory, which Google has verifiers
    /// trust still where its status list does not name it. A relying party
    /// that holds every chain to its dates refuses it.
    CertifiedExpired,
    /// That a certificate was made for the authenticator's key, by a chain
    /// that reaches none of the relying party's roots, which it allowed.
    Uncertified,
}

impl Attestation {
    /// Every attestation.
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::SelfSigned,
        Self::Certified,
        Self::CertifiedExpired,
        Self::Uncertified,
    ];

    /// Its name in a record.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::SelfSigned => "self",
            Self::Certified => "certified",
            Self::CertifiedExpired => "certified_expired",
            Self::Uncertified => "uncertified",
        }
    }

    /// How much it vouches for, for the record of a `compound`
    /// attestation: a chain that reaches no root still says a certificate
    /// was made for the key, which a self-signed statement does not.
    pub(crate) const fn strength(self) -> u8 {
        match self {
            Self::None => 0,
            Self::SelfSigned => 1,
            Self::Uncertified => 2,
            Self::CertifiedExpired => 3,
            Self::Certified => 4,
        }
    }
}

lunarlight_named::named!(Attestation);

/// A registered passkey as a relying party keeps it: its id, its user, its
/// public key in its COSE form, its signature counter and its flags, what
/// it can be reached over, and what its attestation said.
///
/// It holds no secret: what is kept is the public half, which proves
/// nothing to anybody who copies it. It is written as JSON, the same in
/// every language, by [`to_json`](Self::to_json), and read back by
/// [`from_json`](Self::from_json); an assertion answers it updated, which
/// the caller keeps in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialRecord {
    pub(crate) id: Vec<u8>,
    pub(crate) user: Vec<u8>,
    pub(crate) key: Vec<u8>,
    pub(crate) algorithm: i64,
    pub(crate) sign_count: u32,
    pub(crate) uv_initialized: bool,
    pub(crate) backup_eligible: bool,
    pub(crate) backup_state: bool,
    pub(crate) transports: Vec<String>,
    pub(crate) aaguid: [u8; 16],
    pub(crate) format: Format,
    pub(crate) attestation: Attestation,
    pub(crate) discoverable: Option<bool>,
}

impl CredentialRecord {
    /// The record as JSON: an object of its members by name, in the order
    /// of their names, its bytes in base64url and its AAGUID as a UUID.
    #[must_use]
    pub fn to_json(&self) -> String {
        json!({
            "aaguid": uuid_text(&self.aaguid),
            "algorithm": self.algorithm,
            "attestation": self.attestation.name(),
            "backup_eligible": self.backup_eligible,
            "backup_state": self.backup_state,
            "discoverable": self.discoverable,
            "format": self.format.name(),
            "id": encode_base64url(&self.id),
            "key": encode_base64url(&self.key),
            "sign_count": self.sign_count,
            "transports": self.transports,
            "user": encode_base64url(&self.user),
            "uv_initialized": self.uv_initialized,
        })
        .to_string()
    }

    /// The record [`to_json`](Self::to_json) wrote. A member it does not
    /// write is passed over.
    ///
    /// # Errors
    ///
    /// [`Kind::Record`] where the JSON is longer than
    /// [`MOST_RECORD_BYTES`], lacks a member or holds one that is not of
    /// its type, or its key is not a COSE key of its algorithm.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        if json.len() > MOST_RECORD_BYTES {
            return Err(Kind::Record.into());
        }
        let value: Value = crate::encoding::json(json).ok_or(Kind::Record)?;
        let members = value.as_object().ok_or(Kind::Record)?;
        // Whether the passkey can be found with no id named is not always
        // known, and is written as `null` or left out then.
        if members
            .get("discoverable")
            .is_some_and(|known| !known.is_null() && !known.is_boolean())
        {
            return Err(Kind::Record.into());
        }
        let record = Read {
            id: bytes(members, "id").filter(|id| (1..=MOST_ID_BYTES).contains(&id.len())),
            user: bytes(members, "user").filter(|user| (1..=MOST_USER_BYTES).contains(&user.len())),
            key: bytes(members, "key"),
            algorithm: members.get("algorithm").and_then(Value::as_i64),
            sign_count: members
                .get("sign_count")
                .and_then(Value::as_u64)
                .and_then(|count| u32::try_from(count).ok()),
            uv_initialized: flag(members, "uv_initialized"),
            backup_eligible: flag(members, "backup_eligible"),
            backup_state: flag(members, "backup_state"),
            transports: transports(members.get("transports")),
            aaguid: members
                .get("aaguid")
                .and_then(Value::as_str)
                .and_then(from_uuid),
            format: members
                .get("format")
                .and_then(Value::as_str)
                .and_then(Format::named),
            attestation: members
                .get("attestation")
                .and_then(Value::as_str)
                .and_then(Attestation::named),
            discoverable: members.get("discoverable").and_then(Value::as_bool),
        }
        .whole()
        .ok_or(Kind::Record)?;
        let key = record.public_key().map_err(|_| Error::new(Kind::Record))?;
        let algorithm = lunarlight_crypto::Algorithm::from_cose(record.algorithm);
        if key.length() != record.key.len() || algorithm != Some(key.algorithm()) {
            return Err(Kind::Record.into());
        }
        Ok(record)
    }

    /// The passkey's id.
    #[must_use]
    pub fn id(&self) -> &[u8] {
        &self.id
    }

    /// The handle of the user it belongs to, which the relying party gave
    /// when it was registered.
    #[must_use]
    pub fn user(&self) -> &[u8] {
        &self.user
    }

    /// The passkey's public key, in its COSE form.
    #[must_use]
    pub fn key(&self) -> &[u8] {
        &self.key
    }

    /// The passkey's public key, read.
    ///
    /// # Errors
    ///
    /// [`Kind::PublicKey`] where it cannot be read, which a record read
    /// whole never has.
    pub fn public_key(&self) -> Result<CoseKey, Error> {
        PublicKey::from_cose(&self.key).map_err(Error::key)
    }

    /// The COSE number of the algorithm the passkey signs with.
    #[must_use]
    pub const fn algorithm(&self) -> i64 {
        self.algorithm
    }

    /// The signature counter, as it was last seen.
    #[must_use]
    pub const fn sign_count(&self) -> u32 {
        self.sign_count
    }

    /// Whether the authenticator has ever verified the user with it.
    #[must_use]
    pub const fn uv_initialized(&self) -> bool {
        self.uv_initialized
    }

    /// Whether the passkey can be backed up, as a synced one is. It does not
    /// change.
    #[must_use]
    pub const fn backup_eligible(&self) -> bool {
        self.backup_eligible
    }

    /// Whether it was backed up when it was last used.
    #[must_use]
    pub const fn backup_state(&self) -> bool {
        self.backup_state
    }

    /// The transports the browser said it can be reached over, which the
    /// options name it with.
    #[must_use]
    pub fn transports(&self) -> &[String] {
        &self.transports
    }

    /// The AAGUID of the authenticator's model, all zeros where it named
    /// none.
    ///
    /// It is as true as the attestation is: only the passkey says it where
    /// that is `none` or `self`. A `fido-u2f` attestation's signature covers
    /// no AAGUID, so beside one nothing vouches for it either, whatever its
    /// certificate's chain leads to. Where the relying party takes
    /// [`Models`](crate::Models), one that is named there is refused;
    /// without them it is kept as the authenticator data has it.
    #[must_use]
    pub const fn aaguid(&self) -> &[u8; 16] {
        &self.aaguid
    }

    /// The format of its attestation.
    #[must_use]
    pub const fn format(&self) -> Format {
        self.format
    }

    /// What its attestation vouched for.
    #[must_use]
    pub const fn attestation(&self) -> Attestation {
        self.attestation
    }

    /// Whether the browser said it can be found with no id named, where it
    /// said.
    #[must_use]
    pub const fn discoverable(&self) -> Option<bool> {
        self.discoverable
    }
}

/// A record's members as they are read, each `None` where it is wrong.
struct Read {
    id: Option<Vec<u8>>,
    user: Option<Vec<u8>>,
    key: Option<Vec<u8>>,
    algorithm: Option<i64>,
    sign_count: Option<u32>,
    uv_initialized: Option<bool>,
    backup_eligible: Option<bool>,
    backup_state: Option<bool>,
    transports: Option<Vec<String>>,
    aaguid: Option<[u8; 16]>,
    format: Option<Format>,
    attestation: Option<Attestation>,
    discoverable: Option<bool>,
}

impl Read {
    /// The record, where every member was read.
    fn whole(self) -> Option<CredentialRecord> {
        Some(CredentialRecord {
            id: self.id?,
            user: self.user?,
            key: self.key?,
            algorithm: self.algorithm?,
            sign_count: self.sign_count?,
            uv_initialized: self.uv_initialized?,
            backup_eligible: self.backup_eligible?,
            backup_state: self.backup_state?,
            transports: self.transports?,
            aaguid: self.aaguid?,
            format: self.format?,
            attestation: self.attestation?,
            discoverable: self.discoverable,
        })
    }
}

/// The bytes the member `name` writes in base64url.
fn bytes(members: &Map<String, Value>, name: &str) -> Option<Vec<u8>> {
    members
        .get(name)
        .and_then(Value::as_str)
        .and_then(decode_base64url)
}

/// The truth value of the member `name`.
fn flag(members: &Map<String, Value>, name: &str) -> Option<bool> {
    members.get(name).and_then(Value::as_bool)
}

/// The transports a record keeps: each a transport's name, none twice, at
/// most [`MOST_TRANSPORTS`].
fn transports(value: Option<&Value>) -> Option<Vec<String>> {
    let names: Vec<String> = value?
        .as_array()?
        .iter()
        .map(|name| name.as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    (names.len() <= MOST_TRANSPORTS
        && names.iter().enumerate().all(|(at, name)| {
            is_transport(name) && !names.get(..at).unwrap_or_default().contains(name)
        }))
    .then_some(names)
}

/// Whether `name` is written as a transport's name is: lower-case letters,
/// digits and hyphens, at most [`MOST_TRANSPORT_CHARS`] of them.
pub(crate) fn is_transport(name: &str) -> bool {
    (1..=MOST_TRANSPORT_CHARS).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[cfg(test)]
mod tests;
