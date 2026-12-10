//! ML-DSA (FIPS 204), checked and never made.
//!
//! A signature is checked as COSE and X.509 make one: of the message itself
//! with an empty context, which is what the ports' callers sign with. The
//! key is decoded as FIPS 204 encodes it, and checked against its length
//! before; a signature of another length, or one whose hint or response is
//! out of its bounds, signed nothing.

use lunarlight_crypto::KeyKind;
use ml_dsa::{
    EncodedSignature, EncodedVerifyingKey, MlDsa44, MlDsa65, MlDsa87, MlDsaParams, Signature,
    VerifyingKey,
};

/// Whether `signature` is the signature of `message` by the ML-DSA key of
/// the kind `kind` that is encoded as `key`, with an empty context.
pub(crate) fn holds(kind: KeyKind, key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    holds_in(kind, key, &[], message, signature)
}

/// Whether `signature` is the signature of `message` in `context` by the
/// ML-DSA key of the kind `kind` that is encoded as `key`: the one check
/// the ports make, with the context FIPS 204's own vectors give, so that
/// those vectors hold this very code.
pub(crate) fn holds_in(
    kind: KeyKind,
    key: &[u8],
    context: &[u8],
    message: &[u8],
    signature: &[u8],
) -> bool {
    match kind {
        KeyKind::MlDsa44 => over::<MlDsa44>(key, context, message, signature),
        KeyKind::MlDsa65 => over::<MlDsa65>(key, context, message, signature),
        KeyKind::MlDsa87 => over::<MlDsa87>(key, context, message, signature),
        _ => false,
    }
}

/// The check under the parameter set `P`.
fn over<P: MlDsaParams>(key: &[u8], context: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let Ok(key) = EncodedVerifyingKey::<P>::try_from(key) else {
        return false;
    };
    let signature = EncodedSignature::<P>::try_from(signature)
        .ok()
        .and_then(|encoded| Signature::<P>::decode(&encoded));
    signature.is_some_and(|signature| {
        VerifyingKey::<P>::decode(&key).verify_with_context(message, context, &signature)
    })
}

#[cfg(test)]
mod tests;
