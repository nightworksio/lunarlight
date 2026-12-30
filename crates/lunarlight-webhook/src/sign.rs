//! The sending side: a delivery signed under a vendor's scheme, as that
//! vendor would sign it.

use std::future::ready;

use hmac::{Hmac, KeyInit as _, Mac as _};
use jiff::Timestamp;
use lunarlight_clock::whole_second;
use lunarlight_crypto::{CryptoError, KeyKind, PrivateKey, PublicKey, Signer, SigningKey};
use lunarlight_encoding::{encode_base64, encode_hex};
use lunarlight_http::Headers;
use lunarlight_said::Message;
use sha1::Sha1;
use sha2::{Digest as _, Sha256};

use crate::delivery::{Covered, Sent, key_bytes};
use crate::key::Key;
use crate::messages;
use crate::scheme::{Algorithm, Carried, Encoding, Hash, Scheme, Unit, names_a_signature};

/// What a delivery sends that its signature may cover.
///
/// It has no `Debug`, because a webhook's URL often has a secret in it.
#[derive(Clone, Copy)]
pub struct Outgoing<'a> {
    body: &'a [u8],
    at: Timestamp,
    id: Option<&'a str>,
    sent: Option<Sent<'a>>,
}

impl<'a> Outgoing<'a> {
    /// A delivery of `body`, signed at `at`, which is the time it is sent:
    /// a receiver refuses one signed too long before it arrives.
    #[must_use]
    pub const fn new(body: &'a [u8], at: Timestamp) -> Self {
        Self {
            body,
            at,
            id: None,
            sent: None,
        }
    }

    /// The delivery, with the id a scheme that signs one signs, such as
    /// Standard Webhooks' `webhook-id`. A receiver tells a delivery sent
    /// again by it, so it is the same each time one is sent again.
    #[must_use]
    pub const fn id(self, id: &'a str) -> Self {
        Self {
            id: Some(id),
            ..self
        }
    }

    /// The delivery, with the method and the address it is sent to, for a
    /// scheme that signs them.
    #[must_use]
    pub const fn sent(self, sent: Sent<'a>) -> Self {
        Self {
            sent: Some(sent),
            ..self
        }
    }
}

/// The key a delivery is signed with.
#[derive(Debug, Clone, Copy)]
pub enum SendingKey<'a> {
    /// A secret both sides hold, written as the scheme writes its keys,
    /// exactly as the receiver is handed it. Its id, where it has one, is
    /// the id a vendor that names keys names it by.
    Shared(&'a Key),
    /// A private key, for a scheme that signs with one, and the id the
    /// signature covers where the scheme signs one, such as the endpoint id
    /// of the asymmetric Standard Webhooks.
    Private(&'a PrivateKey, Option<&'a str>),
}

/// The headers that carry a delivery's signature, and the time and the id
/// it covers, each as its scheme names it, in lower case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedHeaders(Vec<(String, String)>);

impl SignedHeaders {
    /// Each header, as its name and its value, in the order they are sent.
    #[must_use]
    pub fn headers(&self) -> &[(String, String)] {
        &self.0
    }
}

/// Why a delivery cannot be signed under a scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unsigned {
    /// The scheme signs nothing: its vendor sends a token, which is the
    /// key as it is and needs no signer.
    Presented,
    /// The key is not of the kind the scheme signs with: a shared secret
    /// for one that signs with a private key, or the other way round.
    WrongKey,
    /// The key is not written as the scheme writes keys, is empty, or is
    /// refused by the signer.
    UnusableKey,
    /// The scheme signs the address the delivery is sent to, and none was
    /// given.
    Unaddressed,
    /// The scheme signs an id, and none was given, or it was empty or held
    /// a full stop, which would let the signature cover another time and
    /// body.
    NoId,
    /// The scheme signs the id of the key, and the key has none.
    NoKeyId,
    /// The time is before 1970, which no scheme writes.
    Time,
    /// The scheme writes its signature as text, which a signature is not.
    Encoding,
    /// The scheme names its signatures by a label that no delivery can
    /// carry, so none it signs would be accepted.
    Label,
    /// A header it would write cannot be written as one header, as
    /// `lunarlight_http::Headers::unwritable` says: what the caller gave
    /// it, the delivery's id, the key's id or the scheme's header names,
    /// prefix and label, holds a line break or another control character
    /// but a tab, a space or a tab at either end of a value, or a byte past
    /// ASCII. A line break would write a header of its own, and a byte past
    /// ASCII is sent otherwise by each client. So is a key's id that holds
    /// a `,` or a `=`, which the header of settings it is written into
    /// would read as a setting of its own.
    Unwritable,
}

impl Unsigned {
    /// Its kind in every language, in `snake_case`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Presented => "presented",
            Self::WrongKey => "wrong_key",
            Self::UnusableKey => "unusable_key",
            Self::Unaddressed => "unaddressed",
            Self::NoId => "no_id",
            Self::NoKeyId => "no_key_id",
            Self::Time => "time",
            Self::Encoding => "encoding",
            Self::Label => "label",
            Self::Unwritable => "unwritable",
        }
    }
}

impl Unsigned {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Presented => messages::unsigned_presented(),
            Self::WrongKey => messages::unsigned_wrong_key(),
            Self::UnusableKey => messages::unsigned_unusable_key(),
            Self::Unaddressed => messages::unsigned_unaddressed(),
            Self::NoId => messages::unsigned_no_id(),
            Self::NoKeyId => messages::unsigned_no_key_id(),
            Self::Time => messages::unsigned_time(),
            Self::Encoding => messages::unsigned_encoding(),
            Self::Label => messages::unsigned_label(),
            Self::Unwritable => messages::unsigned_unwritable(),
        }
    }
}

lunarlight_said::says!(Unsigned);

impl std::error::Error for Unsigned {}

/// The headers that sign `outgoing` under `scheme` with `key`, as the vendor
/// the scheme describes would send them.
///
/// It is the other side of [`verify`](crate::verify): whatever this signs,
/// that accepts with the same key, at the same time. A tool that sends
/// webhooks of its own signs them with one of the general schemes, such as
/// [`Scheme::stamped`] or [`STANDARD_WEBHOOKS`](crate::vendors::STANDARD_WEBHOOKS),
/// so its receivers verify them with what they have; a test signs a
/// delivery as a vendor would, to hold its receiver to it.
///
/// Where a vendor sends a signature in two headers, both are written:
/// Forgejo writes Gitea's beside its own. A Twilio key with an id is a
/// shared key, which Twilio signs with HMAC-SHA256 and names in a header of
/// settings.
///
/// A private key signs through `signer`, the implementation of `crypto`'s
/// port the caller chose, which signs with Ed25519 for the schemes that
/// sign with a private key. An Ed25519 signature draws no random bytes, so
/// a signer whose source of them refuses every draw is enough. A shared key
/// signs here, with HMAC, and the signer is not asked.
///
/// # Errors
///
/// [`Unsigned`], where the scheme signs nothing, the key does not fit it,
/// the delivery lacks what it signs, or a header it would write cannot be
/// written as one header.
pub fn sign(
    signer: &impl Signer,
    scheme: &Scheme<'_>,
    key: SendingKey<'_>,
    outgoing: &Outgoing<'_>,
) -> impl Future<Output = Result<SignedHeaders, Unsigned>> + Send {
    signing(signer, scheme, key, outgoing)
}

/// The signer to hand [`sign`] where every key is a shared one.
///
/// A shared key signs with an HMAC that [`sign`] makes itself, and asks no
/// signer, so a sender of its own webhooks has no implementation of the
/// port to choose. This one refuses whatever it is asked: a private key
/// handed to [`sign`] beside it signs nothing, and is
/// [`Unsigned::UnusableKey`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SharedOnly;

impl Signer for SharedOnly {
    fn sign(
        &self,
        algorithm: lunarlight_crypto::Algorithm,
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

/// What [`sign`] answers, as a future of a type nobody names, which `sign`
/// promises is `Send`.
async fn signing(
    signer: &impl Signer,
    scheme: &Scheme<'_>,
    key: SendingKey<'_>,
    outgoing: &Outgoing<'_>,
) -> Result<SignedHeaders, Unsigned> {
    if scheme.algorithm == Algorithm::Token {
        return Err(Unsigned::Presented);
    }
    let time = match scheme.time {
        None => String::new(),
        // Before 1970 the count is below zero, which no scheme writes, however
        // little of a second or of a millisecond it is short by.
        Some(_) if outgoing.at < Timestamp::UNIX_EPOCH => return Err(Unsigned::Time),
        Some(time) => match time.unit {
            Unit::Seconds => whole_second(outgoing.at),
            Unit::Milliseconds => outgoing.at.as_millisecond(),
        }
        .to_string(),
    };
    if outgoing.sent.is_none() && Covered::addressed(scheme) {
        return Err(Unsigned::Unaddressed);
    }
    let id = match scheme.id {
        None => None,
        Some(_) => Some(
            outgoing
                .id
                .filter(|id| !id.is_empty() && !id.contains('.'))
                .ok_or(Unsigned::NoId)?,
        ),
    };
    let covered = Covered {
        sent: outgoing.sent,
        body: outgoing.body,
        time: &time,
        id,
        key: None,
    };
    let (signature, settings) = signature(signer, scheme, key, covered).await?;
    let signature = match scheme.encoding {
        Encoding::Hex => encode_hex(&signature),
        Encoding::Base64 => encode_base64(&signature),
        Encoding::Text => return Err(Unsigned::Encoding),
    };
    let mut headers = carrying(scheme.carried, &time, &signature)?;
    if let Some(header) = scheme.time.and_then(|time| time.header) {
        headers.push((header, time));
    }
    if let Some((header, id)) = scheme.id.zip(id) {
        headers.push((header, id.to_owned()));
    }
    headers.extend(settings);
    // The id, the key's id and a scheme the caller made are the caller's
    // words, written into a header as they are: each header is held to
    // the rule every request's headers are, so none writes a second one.
    if headers
        .iter()
        .any(|(name, value)| Headers::unwritable(name, value).is_some())
    {
        return Err(Unsigned::Unwritable);
    }
    Ok(SignedHeaders(
        headers
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    ))
}

/// The signature of what `covered` holds under `scheme` with `key`, and
/// the header of settings that names the key, where the scheme has one.
async fn signature<'s>(
    signer: &impl Signer,
    scheme: &Scheme<'s>,
    key: SendingKey<'_>,
    covered: Covered<'_>,
) -> Result<(Vec<u8>, Option<Setting<'s>>), Unsigned> {
    match (key, scheme.algorithm) {
        (SendingKey::Shared(key), Algorithm::Hmac(hash)) => {
            let secret =
                key_bytes(&scheme.key, key.secret.expose()).ok_or(Unsigned::UnusableKey)?;
            let (hash, settings) = match (scheme.settings, key.id.as_deref()) {
                // The id is one setting of `key=<id>,algorithm=…`, so a `,`
                // in it would start another and a `=` name one, and the
                // header would read as settings the key does not have.
                (Some(_), Some(named)) if named.contains([',', '=']) => {
                    return Err(Unsigned::Unwritable);
                }
                (Some(header), Some(named)) => (
                    Hash::Sha256,
                    Some((header, format!("key={named},algorithm=HMAC_SHA256"))),
                ),
                _ => (hash, None),
            };
            let content = Covered {
                key: key.id.as_deref(),
                ..covered
            }
            .content(scheme)
            .ok_or(Unsigned::NoKeyId)?;
            Ok((mac(hash, secret.secret().expose(), &content), settings))
        }
        (SendingKey::Private(private, id), Algorithm::Ed25519 | Algorithm::Ed25519OfSha256) => {
            let content = Covered { key: id, ..covered }
                .content(scheme)
                .ok_or(Unsigned::NoKeyId)?;
            let message = if scheme.algorithm == Algorithm::Ed25519OfSha256 {
                Sha256::digest(&content).to_vec()
            } else {
                content
            };
            signer
                .sign(
                    lunarlight_crypto::Algorithm::Ed25519,
                    SigningKey::Private(private),
                    &message,
                )
                .await
                .map(|signature| (signature, None))
                .map_err(|_| Unsigned::UnusableKey)
        }
        _ => Err(Unsigned::WrongKey),
    }
}

/// The headers `carried` writes `signature`, made at `time`, in.
fn carrying<'s>(
    carried: Carried<'s>,
    time: &str,
    signature: &str,
) -> Result<Vec<(&'s str, String)>, Unsigned> {
    Ok(match carried {
        Carried::Whole { header, prefix } | Carried::Several { header, prefix } => {
            vec![(header, format!("{prefix}{signature}"))]
        }
        Carried::Either { header, or, prefix } => vec![
            (header, format!("{prefix}{signature}")),
            (or, format!("{prefix}{signature}")),
        ],
        Carried::Labelled { header, label } => vec![(header, format!("{label}{signature}"))],
        Carried::Stamped { header, label } => {
            if !names_a_signature(label) {
                return Err(Unsigned::Label);
            }
            vec![(header, format!("t={time},{label}={signature}"))]
        }
        Carried::Paired { header } => vec![(header, format!("{time};{signature}"))],
        Carried::Field(_) | Carried::AuthScheme { .. } => return Err(Unsigned::Presented),
    })
}

/// A header of settings, as its name and its value.
type Setting<'s> = (&'s str, String);

/// The HMAC of `content` under `key`.
fn mac(hash: Hash, key: &[u8], content: &[u8]) -> Vec<u8> {
    /// The HMAC over the hash `$hash`. A key of any length is one, so the
    /// key is never refused.
    macro_rules! over {
        ($hash:ty) => {
            Hmac::<$hash>::new_from_slice(key)
                .map(|mac| mac.chain_update(content).finalize().into_bytes().to_vec())
                .unwrap_or_default()
        };
    }
    match hash {
        Hash::Sha1 => over!(Sha1),
        Hash::Sha256 => over!(Sha256),
    }
}

#[cfg(test)]
mod tests;
