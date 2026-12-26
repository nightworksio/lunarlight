//! A delivery's signature, by Standard Webhooks, under each key that is
//! valid.

use std::future::ready;

use lunarlight_clock::Clock;
use lunarlight_crypto::{
    Algorithm, CryptoError, KeyKind, PrivateKey, PublicKey, Signer, SigningKey,
};
use lunarlight_encoding::encode_base64;
use lunarlight_queue::MessageId;
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::Secret;
use lunarlight_webhook::vendors::STANDARD_WEBHOOKS;
use lunarlight_webhook::{Key, Outgoing, SendingKey, Unsigned, sign};

/// The header Standard Webhooks writes each signature in, one after the
/// other.
const SIGNATURE: &str = "webhook-signature";

/// A signing key of 32 bytes drawn from `random`, written as Standard
/// Webhooks writes one: `whsec_` and base64. It is shown to its subscriber
/// once, and kept sealed.
///
/// # Errors
///
/// [`RandomError`] where `random` has no bytes to give.
pub fn signing_key<R: Random + ?Sized>(random: &R) -> Result<Secret<String>, RandomError> {
    let mut bytes = [0; 32];
    random.fill(&mut bytes)?;
    Ok(Secret::new(format!("whsec_{}", encode_base64(&bytes))))
}

/// The headers that sign `body` under the id `id` at the time `clock`
/// tells, once under each of `keys`: the id, the time, and every signature
/// in the one header, a space between two.
pub(crate) async fn signed<'k>(
    keys: impl Iterator<Item = &'k Secret<String>> + Send,
    id: &MessageId,
    body: &str,
    clock: &impl Clock,
) -> Result<Vec<(String, String)>, Unsigned> {
    let outgoing = Outgoing::new(body.as_bytes(), clock.now()).id(id.as_str());
    let mut headers: Vec<(String, String)> = Vec::new();
    for key in keys {
        let key = Key::new(key.clone());
        let one = sign(
            &Unasked,
            &STANDARD_WEBHOOKS,
            SendingKey::Shared(&key),
            &outgoing,
        )
        .await?;
        for (name, value) in one.headers() {
            match headers.iter_mut().find(|(held, _)| held == name) {
                Some((_, held)) if name == SIGNATURE => {
                    held.push(' ');
                    held.push_str(value);
                }
                // The id and the time are the same under every key.
                Some(_) => {}
                None => headers.push((name.clone(), value.clone())),
            }
        }
    }
    Ok(headers)
}

/// The signer a shared key never asks: `lunarlight-webhook` makes an HMAC
/// itself, and asks a signer for a private key's signature alone.
struct Unasked;

impl Signer for Unasked {
    fn sign(
        &self,
        algorithm: Algorithm,
        _: SigningKey<'_>,
        _: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(Err(CryptoError::Unsupported { algorithm }))
    }

    fn public(
        &self,
        _: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        let (kind, name) = (KeyKind::Ed25519, None);
        ready(Err(CryptoError::UnsupportedKey { kind, name }))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::Headers;
    use lunarlight_testkit::{FakeClock, FakeRandom, answered};
    use lunarlight_webhook::{Keys, Refused, verify};

    use super::*;

    const BODY: &str = r#"{"id":"e-1"}"#;

    fn key(seed: u64) -> Secret<String> {
        signing_key(&FakeRandom::seeded(seed)).unwrap()
    }

    fn headers(keys: &[Secret<String>], id: &str) -> Result<Vec<(String, String)>, Unsigned> {
        let id = MessageId::new(id).unwrap();
        answered(signed(keys.iter(), &id, BODY, &FakeClock::default())).unwrap()
    }

    /// What a receiver that holds `key` alone makes of `headers`.
    fn taken(headers: &[(String, String)], key: &Secret<String>) -> Result<(), Refused> {
        let received = Headers::received(headers.iter().cloned());
        let (verifier, clock) = (RustCrypto::verifying(), FakeClock::default());
        let keys = Keys::from(key.clone());
        let body = BODY.as_bytes();
        answered(verify(
            &verifier,
            &STANDARD_WEBHOOKS,
            &received,
            body,
            &keys,
            &clock,
        ))
        .unwrap()
        .map(drop)
    }

    #[test]
    fn a_receiver_that_holds_either_key_takes_the_delivery() {
        let (new, old, other) = (key(1), key(2), key(3));
        let both = headers(&[new.clone(), old.clone()], "e-1").unwrap();
        let mut names: Vec<&str> = both.iter().map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["webhook-id", "webhook-signature", "webhook-timestamp"]
        );
        assert_eq!(taken(&both, &new), Ok(()));
        assert_eq!(taken(&both, &old), Ok(()));
        assert_eq!(taken(&both, &other), Err(Refused::WrongSignature));
        let one = headers(std::slice::from_ref(&new), "e-1").unwrap();
        assert_eq!(taken(&one, &old), Err(Refused::WrongSignature));
        // The first signature is that of the key that stays.
        let signature = |headers: &[(String, String)]| {
            let found = headers.iter().find(|(name, _)| name == SIGNATURE);
            found.unwrap().1.clone()
        };
        let (alone, together) = (signature(&one), signature(&both));
        assert_eq!(together.split(' ').next(), Some(alone.as_str()));
        assert_eq!(together.split(' ').count(), 2);
    }

    #[test]
    fn what_cannot_be_signed_says_why() {
        let bad = Secret::new("no key!");
        assert_eq!(headers(&[key(1), bad], "e-1"), Err(Unsigned::UnusableKey));
        assert_eq!(headers(&[key(1)], "e.1"), Err(Unsigned::NoId));
    }

    #[test]
    fn a_key_is_drawn_as_standard_webhooks_writes_one() {
        let drawn = signing_key(&FakeRandom::of([0; 32])).unwrap();
        let zeros = format!("whsec_{}=", "A".repeat(43));
        assert_eq!(drawn.expose(), &zeros);
        assert!(!format!("{drawn:?}").contains("AAAA"));
        assert!(signing_key(&FakeRandom::of([0; 31])).is_err());
    }

    #[test]
    fn the_signer_that_is_never_asked_signs_nothing() {
        let private = PrivateKey::from_ed25519(&Secret::new([7; 32])).unwrap();
        let algorithm = Algorithm::Ed25519;
        let signed = Unasked.sign(algorithm, SigningKey::Private(&private), b"");
        assert_eq!(
            answered(signed).unwrap(),
            Err(CryptoError::Unsupported { algorithm })
        );
        assert!(answered(Unasked.public(&private)).unwrap().is_err());
    }
}
