//! ECDSA on each curve, with the hash its algorithm names: SHA-256 on P-256
//! and SHA-384 on P-384.
//!
//! A signature is `r` and `s` at the full length of the curve, as the ports
//! write it. It is made as RFC 6979 makes it, from the key and the message
//! alone: no signature depends on how good a random number was.

/// The three things done with a key on one curve, by its library.
macro_rules! curve {
    ($curve:ident) => {
        pub(crate) mod $curve {
            use $curve::ecdsa::signature::{Signer as _, Verifier as _};
            use $curve::ecdsa::{Signature, SigningKey, VerifyingKey};
            use $curve::pkcs8::DecodePrivateKey as _;

            /// The signature of `message` by the key the PKCS#8 `der`
            /// holds. Nothing where the library refuses the key: its
            /// private value is not one on the curve, or the public key it
            /// carries is not its own.
            pub(crate) fn signed(der: &[u8], message: &[u8]) -> Option<Vec<u8>> {
                let key = SigningKey::from_pkcs8_der(der).ok()?;
                let signature: Signature = key.try_sign(message).ok()?;
                Some(signature.to_bytes().to_vec())
            }

            /// The public point of the key the PKCS#8 `der` holds, with
            /// both of its coordinates.
            pub(crate) fn half(der: &[u8]) -> Option<Vec<u8>> {
                let key = SigningKey::from_pkcs8_der(der).ok()?;
                Some(key.verifying_key().to_sec1_point(false).as_bytes().to_vec())
            }

            /// Whether `signature` is the signature of `message` by the
            /// key whose point is `point`. A point that is not on the
            /// curve signed nothing.
            pub(crate) fn holds(point: &[u8], message: &[u8], signature: &[u8]) -> bool {
                let key = VerifyingKey::from_sec1_bytes(point).ok();
                let signature = Signature::from_slice(signature).ok();
                key.zip(signature)
                    .is_some_and(|(key, signature)| key.verify(message, &signature).is_ok())
            }
        }
    };
}

curve!(p256);
curve!(p384);

#[cfg(test)]
mod tests;
