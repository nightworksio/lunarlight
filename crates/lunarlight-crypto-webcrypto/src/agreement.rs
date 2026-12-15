//! Elliptic curve Diffie-Hellman on P-256 with WebCrypto, as every
//! implementation of the port agrees a secret: the `x` coordinate of the
//! point a private scalar makes of a public point (SEC 1, section 3.3.1).
//!
//! A public point is imported by WebCrypto, which takes only a point on
//! the curve: one off it can give away the private scalar it is multiplied
//! by. A private scalar is held to the curve here, before WebCrypto is
//! asked, so one that is zero or not below the curve's order is refused
//! whatever a host would take.

use std::future::Future;

use lunarlight_crypto::{
    AGREED_LENGTH, AGREEMENT_PRIVATE_LENGTH, AgreementPrivateKey, AgreementPublicKey, CryptoError,
    KeyAgreement,
};
use lunarlight_secret::Secret;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;
use zeroize::Zeroizing;

use crate::WebCrypto;
use crate::subtle::{Subtle, Thrown, jwk_member, object};

/// The order of P-256, big-endian: a private scalar is below it.
const ORDER: [u8; AGREEMENT_PRIVATE_LENGTH] = [
    0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63, 0x25, 0x51,
];

/// A PKCS#8 of RFC 5915's `ECPrivateKey` on P-256 up to its scalar, with no
/// public point in it, which WebCrypto imports a scalar from and works the
/// point out of.
const UNPAIRED: [u8; 35] = [
    0x30, 0x41, 0x02, 0x01, 0x00, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01,
    0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x04, 0x27, 0x30, 0x25, 0x02, 0x01,
    0x01, 0x04, 0x20,
];

/// The bits of an agreed secret, as WebCrypto asks for its length.
const AGREED_BITS: u32 = 256;

/// Whether `scalar`, read big-endian, is a scalar of the curve: not zero,
/// and below its order. Two arrays of one length compare as the numbers
/// they write.
pub(crate) fn is_scalar(scalar: &[u8; AGREEMENT_PRIVATE_LENGTH]) -> bool {
    scalar.iter().any(|byte| *byte != 0) && *scalar < ORDER
}

/// ECDH on P-256, as WebCrypto imports a key of it.
fn ecdh() -> JsValue {
    object(&[("name", "ECDH".into()), ("namedCurve", "P-256".into())])
}

/// The key WebCrypto holds for `scalar`, a scalar of the curve, exported
/// where `exported`, so its point can be read.
pub(crate) async fn private_key(
    subtle: &Subtle,
    scalar: &[u8; AGREEMENT_PRIVATE_LENGTH],
    exported: bool,
) -> Result<JsValue, Thrown> {
    let pkcs8 = Zeroizing::new([UNPAIRED.as_slice(), scalar.as_slice()].concat());
    subtle
        .imported("pkcs8", &pkcs8, &ecdh(), exported, &["deriveBits"])
        .await
}

/// The key WebCrypto holds for `point`, which it refuses where the point is
/// not on the curve.
pub(crate) async fn public_key(
    subtle: &Subtle,
    point: &AgreementPublicKey,
) -> Result<JsValue, Thrown> {
    subtle
        .imported("raw", point.as_bytes(), &ecdh(), true, &[])
        .await
}

/// The point of the private key `key`, uncompressed: `0x04`, then `x` and
/// `y`, each at the length of the curve as a JWK writes it.
pub(crate) async fn point_of(subtle: &Subtle, key: &JsValue) -> Option<AgreementPublicKey> {
    let jwk = subtle.jwk(key).await.ok()?;
    let mut point = vec![0x04];
    point.extend(jwk_member(&jwk, "x")?);
    point.extend(jwk_member(&jwk, "y")?);
    AgreementPublicKey::new(&point).ok()
}

/// The secret the private key `ours` agrees with the public key `theirs`.
pub(crate) async fn agreed(
    subtle: &Subtle,
    ours: &JsValue,
    theirs: &JsValue,
) -> Result<Zeroizing<Vec<u8>>, Thrown> {
    let ecdh = object(&[("name", "ECDH".into()), ("public", theirs.clone())]);
    subtle.derived_bits(&ecdh, ours, AGREED_BITS).await
}

impl<R> WebCrypto<R> {
    /// The secret `key` agrees with `with`, as [`KeyAgreement::agree`]
    /// answers it. A host without WebCrypto agrees none, and refuses.
    async fn agreed_with(
        &self,
        key: &AgreementPrivateKey,
        with: &AgreementPublicKey,
    ) -> Result<Secret<[u8; AGREED_LENGTH]>, CryptoError> {
        let refused = || CryptoError::Refused {
            name: key.name().map(str::to_owned),
        };
        let scalar = key.secret().expose();
        if !is_scalar(scalar) {
            return Err(refused());
        }
        let subtle = Subtle::of_host().ok_or_else(refused)?;
        let ours = private_key(&subtle, scalar, false)
            .await
            .map_err(|_| refused())?;
        let theirs = public_key(&subtle, with).await.map_err(|_| refused())?;
        let secret = agreed(&subtle, &ours, &theirs)
            .await
            .map_err(|_| refused())?;
        let bytes = <[u8; AGREED_LENGTH]>::try_from(secret.as_slice()).map_err(|_| refused())?;
        Ok(Secret::new(bytes))
    }

    /// The public half of `key`, as [`KeyAgreement::agreement_public`]
    /// answers it.
    async fn agreement_public_half(
        &self,
        key: &AgreementPrivateKey,
    ) -> Result<AgreementPublicKey, CryptoError> {
        let refused = || CryptoError::Refused {
            name: key.name().map(str::to_owned),
        };
        let scalar = key.secret().expose();
        if !is_scalar(scalar) {
            return Err(refused());
        }
        let subtle = Subtle::of_host().ok_or_else(refused)?;
        let ours = private_key(&subtle, scalar, true)
            .await
            .map_err(|_| refused())?;
        point_of(&subtle, &ours).await.ok_or_else(refused)
    }
}

impl<R: Sync> KeyAgreement for WebCrypto<R> {
    fn agree(
        &self,
        key: &AgreementPrivateKey,
        with: &AgreementPublicKey,
    ) -> impl Future<Output = Result<Secret<[u8; AGREED_LENGTH]>, CryptoError>> + Send {
        SendWrapper::new(self.agreed_with(key, with))
    }

    fn agreement_public(
        &self,
        key: &AgreementPrivateKey,
    ) -> impl Future<Output = Result<AgreementPublicKey, CryptoError>> + Send {
        SendWrapper::new(self.agreement_public_half(key))
    }
}
