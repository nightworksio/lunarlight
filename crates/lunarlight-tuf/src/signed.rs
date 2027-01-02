//! A file of the repository's metadata: what a role says, until when, and
//! who signed it.

use std::collections::BTreeMap;

use jiff::Timestamp;
use lunarlight_crypto::{PublicKey, Verifier};
use lunarlight_encoding::decode_hex;
use lunarlight_json::{Limits, Node, Options, Value, parse_object};

use crate::canonical::canonical;
use crate::error::{Error, Kind};
use crate::key::{Ids, Keys, Signers};
use crate::once::each_once;

/// The major version of the specification that is read. Sigstore writes
/// `1.0`, and others `1.0.31`.
const SPEC_MAJOR: &str = "1";

/// The length of a date and time as the specification writes one:
/// `YYYY-MM-DDTHH:MM:SSZ`.
const DATE_TIME: usize = 20;

/// What a role's file says, beside what every role's does.
pub(crate) trait Role: Sized {
    /// What its `_type` is.
    const TYPE: &str;

    /// Whether the one that is kept is what tells an older one, and not a
    /// copy of what another file lists.
    const REMEMBERED: bool = false;

    /// What the object `signed` says.
    fn read(signed: &Node<'_>) -> Result<Self, Kind>;

    /// Whether it lists a key under an id that is not the key's hash.
    fn unhashed(&self) -> bool {
        false
    }

    /// Whether this may follow `older`, which was trusted before it: not
    /// where it lists an older file than `older` does.
    fn follows(&self, _older: &Self) -> bool {
        true
    }
}

/// A role's file, read, and not yet held to its signatures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Signed<T> {
    /// The file's version, 1 at least.
    pub(crate) version: u64,
    /// What the role says.
    pub(crate) role: T,
    expires: Timestamp,
    /// Each signature by its key's id.
    signatures: BTreeMap<String, Vec<u8>>,
    /// What the signatures are over.
    over: Vec<u8>,
}

impl<T: Role> Signed<T> {
    /// The file `bytes`, which were read within the caller's bound, its
    /// keys listed under the `ids` the repository takes.
    pub(crate) fn read(bytes: &[u8], ids: Ids) -> Result<Self, Kind> {
        let options = Options::new().limits(Limits::default().bytes(bytes.len()));
        let document = parse_object(bytes, &options).map_err(|_| Kind::Malformed)?;
        let root = document.root();
        let signed = root.get("signed".into()).ok_or(Kind::Malformed)?;
        let text = |name: &str| signed.get(name.into()).and_then(|member| member.as_str());
        if text("_type") != Some(T::TYPE) {
            return Err(Kind::Malformed);
        }
        let spec = text("spec_version").ok_or(Kind::Malformed)?;
        if spec.split('.').next() != Some(SPEC_MAJOR) {
            return Err(Kind::SpecVersion);
        }
        let version = version(&signed)?;
        let role = T::read(&signed)?;
        if ids == Ids::Hashed && role.unhashed() {
            return Err(Kind::KeyId);
        }
        Ok(Self {
            version,
            role,
            expires: text("expires").and_then(date_time).ok_or(Kind::Malformed)?,
            signatures: signatures(&root)?,
            over: canonical(&signed).ok_or(Kind::Malformed)?,
        })
    }
}

impl<T> Signed<T> {
    /// Refuses the file unless `signers` signed it, their keys among
    /// `keys`: as many of them as their threshold asks for, each key
    /// counted once.
    pub(crate) async fn verify(
        &self,
        verifier: &impl Verifier,
        keys: &Keys,
        signers: &Signers,
    ) -> Result<(), Error> {
        // Two ids are two keys only where the keys differ: a key listed
        // with another member beside it has another id and is the same.
        let mut held: Vec<&PublicKey> = Vec::new();
        let mut left = signers.threshold;
        let mut refused = None;
        for id in &signers.keys {
            let Some(key) = keys.get(id) else { continue };
            if held.contains(&&key.public) {
                continue;
            }
            let Some(signature) = self.signatures.get(id) else {
                continue;
            };
            match key.signed(verifier, &self.over, signature).await {
                Ok(true) => {
                    held.push(&key.public);
                    left = left.saturating_sub(1);
                }
                Ok(false) => {}
                Err(error) => refused = Some(error),
            }
            if left == 0 {
                return Ok(());
            }
        }
        Err(refused.map_or_else(|| Error::new(Kind::Signature), Error::unverifiable))
    }

    /// What the signatures are over: what the file says, in its one form.
    pub(crate) fn said(&self) -> &[u8] {
        &self.over
    }

    /// Refuses the file where it has expired by `now`.
    pub(crate) fn current(&self, now: Timestamp) -> Result<(), Kind> {
        if self.expires > now {
            Ok(())
        } else {
            Err(Kind::Freeze)
        }
    }
}

/// The `version` of `node`, which is 1 or higher.
pub(crate) fn version(node: &Node<'_>) -> Result<u64, Kind> {
    node.get("version".into())
        .and_then(|version| version.as_u64())
        .filter(|version| *version > 0)
        .ok_or(Kind::Malformed)
}

/// The moment `text` writes in the one form the specification gives it.
fn date_time(text: &str) -> Option<Timestamp> {
    let written = text.len() == DATE_TIME && text.ends_with('Z') && text.contains('T');
    written.then(|| text.parse().ok()).flatten()
}

/// The signatures of the file `root`. A key that signs twice is refused, as
/// the specification says. A signature that is no hexadecimal is none: a
/// repository writes an empty one for whoever is still to sign.
fn signatures(root: &Node<'_>) -> Result<BTreeMap<String, Vec<u8>>, Kind> {
    let Some(Value::Array(listed)) = root.get("signatures".into()).map(|list| list.value()) else {
        return Err(Kind::Malformed);
    };
    each_once(listed.items().map(|signature| {
        let text = |name: &str| {
            signature
                .get(name.into())
                .and_then(|member| member.as_str())
                .ok_or(Kind::Malformed)
        };
        let id = text("keyid")?.to_owned();
        Ok((id, decode_hex(text("sig")?).unwrap_or_default()))
    }))
}
