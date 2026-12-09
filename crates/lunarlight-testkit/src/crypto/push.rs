//! A key agreement and push messages with no cryptography in them.

use lunarlight_crypto::{
    AGREED_LENGTH, AGREEMENT_PUBLIC_LENGTH, AgreementPrivateKey, AgreementPublicKey, AuthSecret,
    Coding, CryptoError, FEWEST_RECORD_BYTES, KeyAgreement, MOST_PUSH_BYTES, PUSH_RECORD_SIZE,
    PushSealer, SALT_LENGTH, SharedKey, Subscription, TAG_LENGTH,
};
use lunarlight_secret::Secret;

use super::{FakeCrypto, Mixed, UNCOMPRESSED, masked, named};
use crate::awaited::awaited;

/// The delimiter that ends a sealed body, before its padding, as the coding
/// writes it.
const LAST: u8 = 2;

/// The bytes of a coded body's header before its key id: the salt, the
/// record size and the key id's length.
const HEADER: usize = SALT_LENGTH + 5;

/// The order of P-256, big-endian: a private scalar is below it, and not
/// zero. The fake does no arithmetic of the curve, but it refuses a scalar
/// the port refuses, which needs none.
const ORDER: [u8; 32] = [
    0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63, 0x25, 0x51,
];

/// The point that stands in for a public half: `0x04` and 64 bytes mixed
/// from `seed` under `usage`.
fn point(usage: &str, seed: &[u8]) -> Result<AgreementPublicKey, CryptoError> {
    let mut point = vec![UNCOMPRESSED];
    point.extend(
        Mixed::of(usage)
            .part(seed)
            .bytes(AGREEMENT_PUBLIC_LENGTH.saturating_sub(1)),
    );
    AgreementPublicKey::new(&point).map_err(|_| CryptoError::Refused { name: None })
}

/// The stand-in for the public half of the agreement key `key`, which is
/// refused where its scalar is zero or not below the curve's order.
fn agreement_stand_in(key: &AgreementPrivateKey) -> Result<AgreementPublicKey, CryptoError> {
    let refused = || CryptoError::Refused {
        name: named(key.name()),
    };
    let scalar = key.secret().expose();
    if *scalar == [0; 32] || *scalar >= ORDER {
        return Err(refused());
    }
    point("agreement public", scalar).map_err(|_| refused())
}

/// The secret two stand-in public halves agree, the same whichever side
/// asks: the two points are mixed in their order, the lesser first.
fn agreed_between(one: &AgreementPublicKey, other: &AgreementPublicKey) -> [u8; AGREED_LENGTH] {
    let mut points = [one.as_bytes(), other.as_bytes()];
    points.sort_unstable();
    let [first, second] = points;
    let mut secret = [0; AGREED_LENGTH];
    for (byte, mixed) in secret.iter_mut().zip(
        Mixed::of("agreed")
            .part(first)
            .part(second)
            .bytes(AGREED_LENGTH),
    ) {
        *byte = mixed;
    }
    secret
}

/// The mask over `length` bytes under the keying `keying` and the salt
/// `salt`.
fn coded_mask(keying: &[u8], salt: &[u8], length: usize) -> Vec<u8> {
    Mixed::of("coded mask")
        .part(keying)
        .part(salt)
        .bytes(length)
}

/// The tag of the `hidden` bytes under the keying `keying` and the header
/// `header`.
fn coded_tag(keying: &[u8], header: &[u8], hidden: &[u8]) -> Vec<u8> {
    Mixed::of("coded tag")
        .part(keying)
        .part(header)
        .part(hidden)
        .bytes(TAG_LENGTH)
}

/// The keying of a push message between the browser's point `browser` and
/// the message's `message`, under `auth`.
fn push_keying(
    auth: &AuthSecret,
    browser: &AgreementPublicKey,
    message: &AgreementPublicKey,
) -> Vec<u8> {
    let mut keying = auth.secret().expose().to_vec();
    keying.extend(agreed_between(browser, message));
    keying
}

/// The header, the tag and the masked body of `plain`, its delimiter and
/// `padding` zero bytes, under `keying`.
fn coded(
    keying: &[u8],
    salt: &[u8],
    coding: Coding<'_>,
    plain: &[u8],
    padding: usize,
) -> Option<Vec<u8>> {
    let mut sealed = salt.to_vec();
    sealed.extend(coding.record_size.to_be_bytes());
    sealed.push(u8::try_from(coding.key_id.len()).ok()?);
    sealed.extend(coding.key_id);
    let mut body = plain.to_vec();
    body.push(LAST);
    body.resize(body.len().checked_add(padding)?, 0);
    let hidden = masked(&body, &coded_mask(keying, salt, body.len()));
    sealed.extend(coded_tag(keying, &sealed, &hidden));
    sealed.extend(hidden);
    Some(sealed)
}

/// The salt, the key id and what a body coded by [`coded`] holds under the
/// keying `keying_of` makes from its key id, or nothing where it was coded
/// otherwise or changed since.
fn opened(sealed: &[u8], keying_of: impl FnOnce(&[u8]) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let (fixed, rest) = sealed.split_at_checked(HEADER)?;
    let (salt, sized) = fixed.split_at_checked(SALT_LENGTH)?;
    let length = usize::from(*sized.last()?);
    let (key_id, rest) = rest.split_at_checked(length)?;
    let (tag, hidden) = rest.split_at_checked(TAG_LENGTH)?;
    let header = sealed.get(..HEADER.checked_add(length)?)?;
    let keying = keying_of(key_id)?;
    if coded_tag(&keying, header, hidden) != tag {
        return None;
    }
    let mut body = masked(hidden, &coded_mask(&keying, salt, hidden.len()));
    let delimiter = body.iter().rposition(|byte| *byte != 0)?;
    (body.get(delimiter) == Some(&LAST)).then(|| {
        body.truncate(delimiter);
        body
    })
}

impl FakeCrypto {
    /// A salt that counts up from one, as the nonce of a sealed value does.
    fn counted_salt(&self) -> Vec<u8> {
        let count = {
            let mut state = self.0.lock();
            state.sealed = state.sealed.wrapping_add(1);
            state.sealed
        };
        let mut salt = vec![0; SALT_LENGTH.saturating_sub(size_of::<u64>())];
        salt.extend(count.to_be_bytes());
        salt
    }

    fn agreed(
        &self,
        key: &AgreementPrivateKey,
        with: &AgreementPublicKey,
    ) -> Result<Secret<[u8; AGREED_LENGTH]>, CryptoError> {
        self.asked()?;
        Ok(Secret::new(agreed_between(&agreement_stand_in(key)?, with)))
    }

    fn sealed_push(
        &self,
        to: &Subscription,
        plain: &[u8],
        padding: usize,
    ) -> Result<Vec<u8>, CryptoError> {
        self.asked()?;
        if plain
            .len()
            .checked_add(padding)
            .is_none_or(|length| length > MOST_PUSH_BYTES)
        {
            return Err(CryptoError::TooLong {
                limit: MOST_PUSH_BYTES,
            });
        }
        let salt = self.counted_salt();
        let message = point("message public", &salt)?;
        let keying = push_keying(to.auth(), to.public(), &message);
        let coding = Coding::new(PUSH_RECORD_SIZE, message.as_bytes());
        coded(&keying, &salt, coding, plain, padding).ok_or(CryptoError::Unsealable {
            name: named(to.auth().name()),
        })
    }

    fn opened_push(
        &self,
        key: &AgreementPrivateKey,
        auth: &AuthSecret,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        self.asked()?;
        let browser = agreement_stand_in(key)?;
        opened(sealed, |key_id| {
            let message = AgreementPublicKey::new(key_id).ok()?;
            Some(push_keying(auth, &browser, &message))
        })
        .map(Secret::new)
        .ok_or_else(|| CryptoError::Unsealed {
            name: named(key.name()),
        })
    }

    fn sealed_coded(
        &self,
        key: &SharedKey,
        coding: Coding<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.asked()?;
        if coding.record_size < FEWEST_RECORD_BYTES || u8::try_from(coding.key_id.len()).is_err() {
            return Err(CryptoError::Uncodable);
        }
        let unsealable = || CryptoError::Unsealable {
            name: named(key.name()),
        };
        let salt = self.counted_salt();
        coded(key.secret().expose(), &salt, coding, plain, 0).ok_or_else(unsealable)
    }

    fn opened_coded(&self, key: &SharedKey, sealed: &[u8]) -> Result<Secret<Vec<u8>>, CryptoError> {
        self.asked()?;
        opened(sealed, |_| Some(key.secret().expose().clone()))
            .map(Secret::new)
            .ok_or_else(|| CryptoError::Unsealed {
                name: named(key.name()),
            })
    }
}

impl KeyAgreement for FakeCrypto {
    async fn agree(
        &self,
        key: &AgreementPrivateKey,
        with: &AgreementPublicKey,
    ) -> Result<Secret<[u8; AGREED_LENGTH]>, CryptoError> {
        awaited(|| self.agreed(key, with)).await
    }

    async fn agreement_public(
        &self,
        key: &AgreementPrivateKey,
    ) -> Result<AgreementPublicKey, CryptoError> {
        awaited(|| self.asked().and_then(|()| agreement_stand_in(key))).await
    }
}

impl PushSealer for FakeCrypto {
    async fn seal_push(
        &self,
        to: &Subscription,
        plain: &[u8],
        padding: usize,
    ) -> Result<Vec<u8>, CryptoError> {
        awaited(|| self.sealed_push(to, plain, padding)).await
    }

    async fn open_push(
        &self,
        key: &AgreementPrivateKey,
        auth: &AuthSecret,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        awaited(|| self.opened_push(key, auth, sealed)).await
    }

    async fn seal_coded(
        &self,
        key: &SharedKey,
        coding: Coding<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        awaited(|| self.sealed_coded(key, coding, plain)).await
    }

    async fn open_coded(
        &self,
        key: &SharedKey,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        awaited(|| self.opened_coded(key, sealed)).await
    }
}

#[cfg(test)]
mod tests;
