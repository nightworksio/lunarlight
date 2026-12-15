//! Signatures made and checked with WebCrypto, and the public half of a
//! private key.
//!
//! A key is checked before WebCrypto is asked, so a key every
//! implementation refuses is refused here too, and a signature every
//! implementation finds does not hold does not hold here, whatever a host
//! would take.

use std::future::Future;

use lunarlight_crypto::der::{self, Reader, Tag};
use lunarlight_crypto::{
    Algorithm, CryptoError, Curve, ED25519_LENGTH, Hash, KeyKind, Material, PrivateKey, PublicKey,
    Signer, SigningKey, Verifier, VerifyingKey, ed25519_weak,
};
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;
use zeroize::Zeroizing;

use crate::WebCrypto;
use crate::ed25519::reduced;
use crate::subtle::{Subtle, Thrown, jwk_member, object};

/// The bytes of an Ed25519 signature: a point and a scalar.
const ED25519_SIGNATURE: usize = 64;

/// RFC 8410's PKCS#8 of an Ed25519 key up to its seed, with nothing after
/// it: the one form every host imports an Ed25519 key from.
const ED25519_PKCS8: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

/// WebCrypto's name for RSA with PKCS#1 v1.5 padding.
const PKCS1: &str = "RSASSA-PKCS1-v1_5";

/// How WebCrypto signs and checks under an algorithm.
#[derive(Debug, Clone, Copy)]
enum Scheme {
    /// HMAC over the hash.
    Hmac(Hash),
    /// RSA with PKCS#1 v1.5 padding, over the hash.
    Pkcs1(Hash),
    /// RSA with PSS padding, over the hash and salted with its length.
    Pss(Hash),
    /// ECDSA on the curve, over the hash.
    Ecdsa(Curve, Hash),
    /// Ed25519, which hashes the message itself.
    Ed25519,
}

impl Scheme {
    /// The scheme of `algorithm`, where WebCrypto carries it out here: every
    /// algorithm but ML-DSA, and RSA over SHA-1 only in a build that turns
    /// on `sha1`.
    const fn of(algorithm: Algorithm) -> Option<Self> {
        Some(match algorithm {
            Algorithm::HmacSha256 => Self::Hmac(Hash::Sha256),
            Algorithm::HmacSha384 => Self::Hmac(Hash::Sha384),
            Algorithm::HmacSha512 => Self::Hmac(Hash::Sha512),
            Algorithm::RsaPkcs1Sha256 => Self::Pkcs1(Hash::Sha256),
            Algorithm::RsaPkcs1Sha384 => Self::Pkcs1(Hash::Sha384),
            Algorithm::RsaPkcs1Sha512 => Self::Pkcs1(Hash::Sha512),
            Algorithm::RsaPkcs1Sha1 if cfg!(feature = "sha1") => Self::Pkcs1(Hash::Sha1),
            Algorithm::RsaPssSha256 => Self::Pss(Hash::Sha256),
            Algorithm::RsaPssSha384 => Self::Pss(Hash::Sha384),
            Algorithm::RsaPssSha512 => Self::Pss(Hash::Sha512),
            Algorithm::EcdsaP256Sha256 => Self::Ecdsa(Curve::P256, Hash::Sha256),
            Algorithm::EcdsaP256Sha384 => Self::Ecdsa(Curve::P256, Hash::Sha384),
            Algorithm::EcdsaP384Sha256 => Self::Ecdsa(Curve::P384, Hash::Sha256),
            Algorithm::EcdsaP384Sha384 => Self::Ecdsa(Curve::P384, Hash::Sha384),
            Algorithm::Ed25519 => Self::Ed25519,
            _ => return None,
        })
    }

    /// The scheme a private key of `kind` is imported as to read its public
    /// half: any of its kind, as the half is the same under each.
    const fn reading(kind: KeyKind) -> Option<Self> {
        match kind {
            KeyKind::Rsa => Some(Self::Pkcs1(Hash::Sha256)),
            KeyKind::Ec(curve) => Some(Self::Ecdsa(curve, Hash::Sha256)),
            KeyKind::Ed25519 => Some(Self::Ed25519),
            _ => None,
        }
    }

    /// What WebCrypto imports a key of the scheme as.
    fn imported_as(self) -> JsValue {
        let hashed =
            |name: &str, hash: Hash| object(&[("name", name.into()), ("hash", hash.name().into())]);
        match self {
            Self::Hmac(hash) => hashed("HMAC", hash),
            Self::Pkcs1(hash) => hashed(PKCS1, hash),
            Self::Pss(hash) => hashed("RSA-PSS", hash),
            Self::Ecdsa(curve, _) => {
                object(&[("name", "ECDSA".into()), ("namedCurve", curve.jwk().into())])
            }
            Self::Ed25519 => "Ed25519".into(),
        }
    }

    /// What WebCrypto signs and checks with under the scheme. RFC 7518
    /// salts a PSS signature with as many bytes as its hash has, in
    /// section 3.5.
    fn signed_as(self) -> JsValue {
        match self {
            Self::Hmac(_) => "HMAC".into(),
            Self::Pkcs1(_) => PKCS1.into(),
            Self::Pss(hash) => object(&[
                ("name", "RSA-PSS".into()),
                ("saltLength", hash.length().into()),
            ]),
            Self::Ecdsa(_, hash) => {
                object(&[("name", "ECDSA".into()), ("hash", hash.name().into())])
            }
            Self::Ed25519 => "Ed25519".into(),
        }
    }
}

/// Why WebCrypto made or checked nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failed {
    /// The host does not carry the algorithm.
    Unsupported,
    /// It refused the key, or the key is one every implementation refuses.
    Refused,
}

impl From<Thrown> for Failed {
    fn from(thrown: Thrown) -> Self {
        if thrown.unsupported() {
            Self::Unsupported
        } else {
            Self::Refused
        }
    }
}

impl Failed {
    /// The port's error for it, under `algorithm`, of the key named `name`.
    fn error(self, algorithm: Algorithm, name: Option<&str>) -> CryptoError {
        match self {
            Self::Unsupported => CryptoError::Unsupported { algorithm },
            Self::Refused => refused(name),
        }
    }
}

/// The refusal of the key named `name`.
fn refused(name: Option<&str>) -> CryptoError {
    CryptoError::Refused {
        name: name.map(str::to_owned),
    }
}

/// The seed of the Ed25519 PKCS#8 `der`, and the public key it carries
/// beside it, where it carries one. RFC 5958 tags that key `[1]` in place
/// of a `BIT STRING`, and some writers wrap a `BIT STRING` in `[1]`, so
/// both are read, as the crypto crate reads them.
fn ed25519_parts(der: &[u8]) -> Option<(&[u8], Option<&[u8]>)> {
    let mut info = Reader::new(der::whole(der, Tag::SEQUENCE)?);
    info.element(Tag::INTEGER)?;
    info.element(Tag::SEQUENCE)?;
    let seed = der::whole(info.element(Tag::OCTET_STRING)?, Tag::OCTET_STRING)?;
    // The attributes say nothing a signature needs.
    info.optional(Tag::explicit(0));
    let carried = match info.optional(Tag::explicit(1)) {
        Some(wrapped) => Some(der::whole(wrapped, Tag::BIT_STRING)?),
        None => info.optional(Tag::implicit(1)),
    };
    let public = match carried {
        Some(content) => Some(der::bits(content)?),
        None => None,
    };
    Some((seed, public))
}

/// The public half of the private key `made`, which WebCrypto exports, of
/// `kind`: nothing where it does not export it, or it is an RSA key a
/// [`PublicKey`] does not take.
async fn half_of(subtle: &Subtle, kind: KeyKind, made: &JsValue) -> Option<PublicKey> {
    let jwk = subtle.jwk(made).await.ok()?;
    let member = |name: &str| jwk_member(&jwk, name);
    let half = match kind {
        KeyKind::Rsa => PublicKey::rsa(&member("n")?, &member("e")?),
        KeyKind::Ec(curve) => {
            let mut point = vec![0x04];
            point.extend(member("x")?);
            point.extend(member("y")?);
            PublicKey::ec(curve, &point)
        }
        KeyKind::Ed25519 => PublicKey::ed25519(&member("x")?),
        _ => return None,
    }
    .ok()?;
    half.takes().then_some(half)
}

/// The Ed25519 key `key` holds, imported for signing from its seed alone,
/// and its public half where `half` asks for it. A key that carries a
/// public key that is not the one its seed makes is refused.
async fn ed25519_key(
    subtle: &Subtle,
    key: &PrivateKey,
    half: bool,
) -> Result<(JsValue, Option<PublicKey>), Failed> {
    let (seed, carried) = ed25519_parts(key.pkcs8_der().expose()).ok_or(Failed::Refused)?;
    let pkcs8 = Zeroizing::new([ED25519_PKCS8.as_slice(), seed].concat());
    let exported = half || carried.is_some();
    let scheme = Scheme::Ed25519.imported_as();
    let made = subtle
        .imported("pkcs8", &pkcs8, &scheme, exported, &["sign"])
        .await?;
    if !exported {
        return Ok((made, None));
    }
    let public = half_of(subtle, KeyKind::Ed25519, &made)
        .await
        .ok_or(Failed::Refused)?;
    let Material::Ed25519(point) = public.material() else {
        return Err(Failed::Refused);
    };
    if carried.is_some_and(|carried| carried != point.as_slice()) {
        return Err(Failed::Refused);
    }
    Ok((made, Some(public)))
}

/// The signature of `message` by the private key `key` under `scheme`. An
/// RSA or ECDSA key signs only what its public half checks: one whose
/// public half is not its own, or a host that signs wrong, would sign what
/// nobody checks.
async fn private_signed(
    subtle: &Subtle,
    scheme: Scheme,
    key: &PrivateKey,
    message: &[u8],
) -> Result<Vec<u8>, Failed> {
    if matches!(scheme, Scheme::Ed25519) {
        let (made, _) = ed25519_key(subtle, key, false).await?;
        return Ok(subtle.sign(&scheme.signed_as(), &made, message).await?);
    }
    let der = key.pkcs8_der().expose();
    let made = subtle
        .imported("pkcs8", der, &scheme.imported_as(), true, &["sign"])
        .await?;
    let half = half_of(subtle, key.kind(), &made)
        .await
        .ok_or(Failed::Refused)?;
    let signature = subtle.sign(&scheme.signed_as(), &made, message).await?;
    if public_holds(subtle, scheme, &half, message, &signature).await? {
        Ok(signature)
    } else {
        Err(Failed::Refused)
    }
}

/// Whether `signature` is `key`'s of `message` under `scheme`.
///
/// A signature is as long as the key writes one: an Ed25519 one 64 bytes,
/// an ECDSA one twice its curve's length, and an RSA one, once its key is
/// taken, as long as the modulus in bytes, as RFC 8017 has a verifier
/// check first. An Ed25519 key or a signature's point that
/// [`ed25519_weak`] names signed nothing, as no implementation of the port
/// takes them. A point WebCrypto does not import is not on its curve, and
/// signed nothing; an RSA key it does not import is refused.
async fn public_holds(
    subtle: &Subtle,
    scheme: Scheme,
    key: &PublicKey,
    message: &[u8],
    signature: &[u8],
) -> Result<bool, Failed> {
    let imported = |format: &'static str, data: Vec<u8>| async move {
        subtle
            .imported(format, &data, &scheme.imported_as(), false, &["verify"])
            .await
    };
    let made = match key.material() {
        Material::Ed25519(point) => {
            let Some((point_of, scalar_of)) = signature.split_at_checked(ED25519_LENGTH) else {
                return Ok(false);
            };
            if signature.len() != ED25519_SIGNATURE
                || ed25519_weak(point)
                || ed25519_weak(point_of)
                || !reduced(scalar_of)
            {
                return Ok(false);
            }
            match imported("raw", point.to_vec()).await {
                Ok(made) => made,
                Err(thrown) if thrown.unsupported() => return Err(Failed::Unsupported),
                Err(_) => return Ok(false),
            }
        }
        Material::Rsa { .. } => {
            if !key.takes() {
                return Err(Failed::Refused);
            }
            let made = imported("spki", key.to_spki())
                .await
                .map_err(|_| Failed::Refused)?;
            if signature.len() != key.bits().div_ceil(8) {
                return Ok(false);
            }
            made
        }
        Material::Ec { curve, .. } => {
            if curve.length().checked_mul(2) != Some(signature.len()) {
                return Ok(false);
            }
            let Ok(made) = imported("spki", key.to_spki()).await else {
                return Ok(false);
            };
            made
        }
        _ => return Err(Failed::Unsupported),
    };
    // A signature WebCrypto cannot read is no signature of the key's,
    // wherever a host throws rather than answers.
    let checking = scheme.signed_as();
    let held = subtle.verify(&checking, &made, signature, message).await;
    Ok(held.unwrap_or(false))
}

/// Whether `signature` is the HMAC of `message` under the bytes `key`, as
/// `scheme` makes it, compared by WebCrypto in time that says nothing of
/// where the two differ.
async fn mac_holds(
    subtle: &Subtle,
    scheme: Scheme,
    key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<bool, Failed> {
    let made = subtle
        .imported("raw", key, &scheme.imported_as(), false, &["verify"])
        .await?;
    Ok(subtle
        .verify(&scheme.signed_as(), &made, signature, message)
        .await?)
}

impl<R> WebCrypto<R> {
    /// The signature of `message` by `key` under `algorithm`, as
    /// [`Signer::sign`] answers it.
    async fn signed(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let key = key.fitting(algorithm)?;
        let unsupported = CryptoError::Unsupported { algorithm };
        // What is checked and never made is refused here as everywhere.
        if !algorithm.signs() {
            return Err(unsupported);
        }
        let (Some(scheme), Some(subtle)) = (Scheme::of(algorithm), Subtle::of_host()) else {
            return Err(unsupported);
        };
        let made = match key {
            SigningKey::Shared(shared) => {
                let secret = shared.secret().expose();
                let made = subtle
                    .imported("raw", secret, &scheme.imported_as(), false, &["sign"])
                    .await;
                match made {
                    Ok(made) => subtle
                        .sign(&scheme.signed_as(), &made, message)
                        .await
                        .map_err(Failed::from),
                    Err(thrown) => Err(thrown.into()),
                }
            }
            SigningKey::Private(private) => private_signed(&subtle, scheme, private, message).await,
        };
        made.map_err(|failed| failed.error(algorithm, key.name()))
    }

    /// The public half of `key`, as [`Signer::public`] answers it. A host
    /// that does not carry the key's algorithm refuses it, as one that
    /// does not read it does.
    async fn public_half(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        let half = match (Subtle::of_host(), Scheme::reading(key.kind())) {
            (Some(subtle), Some(Scheme::Ed25519)) => ed25519_key(&subtle, key, true)
                .await
                .ok()
                .and_then(|(_, half)| half),
            (Some(subtle), Some(scheme)) => {
                let der = key.pkcs8_der().expose();
                let made = subtle
                    .imported("pkcs8", der, &scheme.imported_as(), true, &["sign"])
                    .await;
                match made {
                    Ok(made) => half_of(&subtle, key.kind(), &made).await,
                    Err(_) => None,
                }
            }
            _ => None,
        };
        half.ok_or_else(|| refused(key.name()))
    }

    /// Whether `signature` is `key`'s signature of `message` under
    /// `algorithm`, as [`Verifier::verify`] answers it. ML-DSA, which
    /// WebCrypto does not check, is checked by the `RustCrypto` it holds.
    async fn verified(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        let key = key.fitting(algorithm)?;
        if let VerifyingKey::Public(public) = key
            && matches!(public.material(), Material::MlDsa { .. })
        {
            return self.rest.verified(algorithm, key, message, signature);
        }
        let unsupported = CryptoError::Unsupported { algorithm };
        let (Some(scheme), Some(subtle)) = (Scheme::of(algorithm), Subtle::of_host()) else {
            return Err(unsupported);
        };
        let held = match key {
            VerifyingKey::Shared(shared) => {
                let secret = shared.secret().expose();
                mac_holds(&subtle, scheme, secret, message, signature).await
            }
            VerifyingKey::Public(public) => {
                public_holds(&subtle, scheme, public, message, signature).await
            }
        };
        // A public key is named after no secret.
        held.map_err(|failed| failed.error(algorithm, key.name()))
    }
}

impl<R: Sync> Signer for WebCrypto<R> {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        SendWrapper::new(self.signed(algorithm, key, message))
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        SendWrapper::new(self.public_half(key))
    }
}

impl<R: Sync> Verifier for WebCrypto<R> {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        SendWrapper::new(self.verified(algorithm, key, message, signature))
    }
}
