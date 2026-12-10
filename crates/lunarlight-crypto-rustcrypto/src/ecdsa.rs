//! ECDSA on each curve, with the hash its algorithm names: SHA-256 or
//! SHA-384 on either curve.
//!
//! A signature is `r` and `s` at the full length of the curve, as the ports
//! write it. It is made as RFC 6979 makes it, from the key and the message
//! alone: no signature depends on how good a random number was. A hash
//! longer than the curve is cut to its bits, and a shorter one taken as it
//! is, as SEC 1 has it, so P-256 signs over SHA-384 and P-384 over SHA-256
//! as a certificate may ask.

/// The three things done with a key on one curve, by its library.
macro_rules! curve {
    ($curve:ident, $named:ident) => {
        pub(crate) mod $curve {
            use $curve::ecdsa::signature::hazmat::PrehashVerifier as _;
            use $curve::ecdsa::{Signature, SigningKey, VerifyingKey};
            use $curve::pkcs8::DecodePrivateKey as _;

            use crate::scheme::Hash;

            /// The signature over `hash` of `message` by the key the PKCS#8
            /// `der` holds. Nothing where the library refuses the key: its
            /// private value is not one on the curve, or the public key it
            /// carries is not its own.
            pub(crate) fn signed(der: &[u8], hash: Hash, message: &[u8]) -> Option<Vec<u8>> {
                use ecdsa::hazmat::sign_prehashed_rfc6979;
                let key = SigningKey::from_pkcs8_der(der).ok()?;
                let (private, digest) = (key.as_nonzero_scalar(), hash.digest(message));
                // RFC 6979 derives the nonce with the hash of the message,
                // whichever curve signs it.
                let (signature, _): (Signature, _) = match hash {
                    Hash::Sha256 => sign_prehashed_rfc6979::<$curve::$named, sha2::Sha256>(
                        private,
                        &digest,
                        &[],
                    ),
                    Hash::Sha384 => sign_prehashed_rfc6979::<$curve::$named, sha2::Sha384>(
                        private,
                        &digest,
                        &[],
                    ),
                    Hash::Sha512 => sign_prehashed_rfc6979::<$curve::$named, sha2::Sha512>(
                        private,
                        &digest,
                        &[],
                    ),
                };
                Some(signature.to_bytes().to_vec())
            }

            /// The public point of the key the PKCS#8 `der` holds, with
            /// both of its coordinates.
            pub(crate) fn half(der: &[u8]) -> Option<Vec<u8>> {
                let key = SigningKey::from_pkcs8_der(der).ok()?;
                Some(key.verifying_key().to_sec1_point(false).as_bytes().to_vec())
            }

            /// Whether `signature` is the signature over `hash` of `message`
            /// by the key whose point is `point`. A point that is not on
            /// the curve signed nothing.
            pub(crate) fn holds(
                point: &[u8],
                hash: Hash,
                message: &[u8],
                signature: &[u8],
            ) -> bool {
                let key = VerifyingKey::from_sec1_bytes(point).ok();
                let signature = Signature::from_slice(signature).ok();
                key.zip(signature).is_some_and(|(key, signature)| {
                    key.verify_prehash(&hash.digest(message), &signature)
                        .is_ok()
                })
            }
        }
    };
}

curve!(p256, NistP256);
curve!(p384, NistP384);

#[cfg(test)]
mod tests;
