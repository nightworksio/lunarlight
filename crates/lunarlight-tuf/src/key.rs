//! The keys a role signs with, and how each signs.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_crypto::{
    Algorithm, CryptoError, Curve, Hash, KeyKind, PublicKey, Verifier, VerifyingKey,
};
use lunarlight_encoding::{decode_hex, encode_hex};
use lunarlight_json::{Node, Value};

use crate::canonical::canonical;
use crate::error::Kind;
use crate::once::each_once;

/// What an ML-DSA key signs before the hash of the file: `tuf` and the
/// version of the scheme (TAP 21).
const ML_DSA_BEFORE: &[u8] = b"tuf\x01";

/// The keys a file lists whose signatures are checked, each by its id. One
/// that is left out vouches for nothing, and the role's other keys may do
/// without it.
pub(crate) type Keys = BTreeMap<String, Key>;

/// A key a file lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Key {
    /// The one algorithm it signs under.
    algorithm: Algorithm,
    /// The key itself.
    pub(crate) public: PublicKey,
}

impl Key {
    /// The key `node` writes, or `None` for one of a type or a scheme that
    /// is not checked here, or that is not a key of the type it says.
    fn of(node: &Node<'_>) -> Result<Option<Self>, Kind> {
        let text = |name: &str| node.get(name.into()).and_then(|member| member.as_str());
        let kind = text("keytype").ok_or(Kind::Malformed)?;
        let scheme = text("scheme").ok_or(Kind::Malformed)?;
        let value = node.get("keyval".into()).ok_or(Kind::Malformed)?;
        let written = value
            .get("public".into())
            .and_then(|public| public.as_str());
        Ok(written.and_then(|written| Self::read(kind, scheme, written)))
    }

    /// The key `written`, of the type `kind`, which signs by `scheme`.
    fn read(kind: &str, scheme: &str, written: &str) -> Option<Self> {
        let algorithm = match (kind, scheme) {
            ("ed25519", "ed25519") => Algorithm::Ed25519,
            ("ecdsa", "ecdsa-sha2-nistp256") => Algorithm::EcdsaP256Sha256,
            ("ecdsa", "ecdsa-sha2-nistp384") => Algorithm::EcdsaP384Sha384,
            ("rsa", "rsassa-pss-sha256") => Algorithm::RsaPssSha256,
            ("rsa", "rsassa-pss-sha384") => Algorithm::RsaPssSha384,
            ("rsa", "rsassa-pss-sha512") => Algorithm::RsaPssSha512,
            ("ml-dsa", "ml-dsa-44/1") => Algorithm::MlDsa44,
            ("ml-dsa", "ml-dsa-65/1") => Algorithm::MlDsa65,
            ("ml-dsa", "ml-dsa-87/1") => Algorithm::MlDsa87,
            _ => return None,
        };
        let public = if algorithm == Algorithm::Ed25519 {
            PublicKey::ed25519(&decode_hex(written)?).ok()?
        } else {
            PublicKey::from_pem(written).ok()?
        };
        // An RSA key of fewer than 2048 bits is none the specification
        // takes, and `takes` says no to it.
        (public.kind() == algorithm.key() && public.takes()).then_some(Self { algorithm, public })
    }

    /// Whether `signature` is the key's over `message`, the canonical form
    /// of what a file says.
    pub(crate) async fn signed(
        &self,
        verifier: &impl Verifier,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        let (algorithm, key) = (self.algorithm, VerifyingKey::Public(&self.public));
        match algorithm.key() {
            KeyKind::Ec(curve) => {
                let Some(fixed) = Curve::signature_from_der(curve, signature) else {
                    return Ok(false);
                };
                verifier.verify(algorithm, key, message, &fixed).await
            }
            KeyKind::MlDsa44 | KeyKind::MlDsa65 | KeyKind::MlDsa87 => {
                let hashed = [ML_DSA_BEFORE, &Hash::Sha512.digest(message)].concat();
                verifier.verify(algorithm, key, &hashed, signature).await
            }
            _ => verifier.verify(algorithm, key, message, signature).await,
        }
    }
}

/// Which ids a file may list a key under.
///
/// A key id is a name that only has to be unique in its file (TAP 12), and
/// a key counts once however many ids it is listed under, so any id is
/// taken by default. A repository that holds itself to the older rule, one
/// id per key, is read with [`Ids::Hashed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ids {
    /// Any id, each once in its file.
    Any,
    /// The SHA-256 of the key's canonical form alone, in lower-case
    /// hexadecimal.
    Hashed,
}

/// Whether the key `node` is listed under its hash: the SHA-256 of its
/// canonical form, in lower-case hexadecimal.
fn named(node: &Node<'_>) -> Result<bool, Kind> {
    let written = canonical(node).ok_or(Kind::Malformed)?;
    Ok(encode_hex(&Hash::Sha256.digest(&written)) == node.name())
}

/// The keys the object `node` lists, each by its id, and whether any of
/// them, read or not, is listed under an id that is not its hash. An id is
/// in the file once, as the JSON is read.
pub(crate) fn keys(node: &Node<'_>) -> Result<(Keys, bool), Kind> {
    let Value::Object(listed) = node.value() else {
        return Err(Kind::Malformed);
    };
    let (mut keys, mut unhashed) = (Keys::new(), false);
    for key in listed.members() {
        unhashed |= !named(&key)?;
        if let Some(read) = Key::of(&key)? {
            keys.insert(key.name().to_owned(), read);
        }
    }
    Ok((keys, unhashed))
}

/// Which keys sign for a role, and how many of them have to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Signers {
    /// The keys' ids, each once, in one order however they are written.
    pub(crate) keys: BTreeSet<String>,
    /// How many of them have to sign, one at least.
    pub(crate) threshold: u64,
}

impl Signers {
    /// The signers `node` writes: an id that is written twice is refused,
    /// as it would look like two keys.
    pub(crate) fn of(node: &Node<'_>) -> Result<Self, Kind> {
        let Some(Value::Array(listed)) = node.get("keyids".into()).map(|ids| ids.value()) else {
            return Err(Kind::Malformed);
        };
        let ids = listed.items().map(|id| {
            let id = id.as_str().ok_or(Kind::Malformed)?;
            Ok((id.to_owned(), ()))
        });
        let keys = each_once(ids)?.into_keys().collect();
        let threshold = node
            .get("threshold".into())
            .and_then(|threshold| threshold.as_u64())
            .filter(|threshold| *threshold > 0)
            .ok_or(Kind::Malformed)?;
        Ok(Self { keys, threshold })
    }
}
