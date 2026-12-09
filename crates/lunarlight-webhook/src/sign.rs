//! The sending side: a delivery signed under a vendor's scheme, as that
//! vendor would sign it.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit as _, Mac as _};
use jiff::Timestamp;
use lunarlight_crypto::{PrivateKey, Signer, SigningKey};
use sha1::Sha1;
use sha2::{Digest as _, Sha256};

use crate::delivery::{Covered, Sent, key_bytes};
use crate::key::Key;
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
        }
    }
}

impl fmt::Display for Unsigned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Presented => "the scheme signs nothing",
            Self::WrongKey => "the key is not of the kind the scheme signs with",
            Self::UnusableKey => "the key cannot be used",
            Self::Unaddressed => "the scheme signs the address, and none was given",
            Self::NoId => "the scheme signs an id, and none that can be signed was given",
            Self::NoKeyId => "the scheme signs the id of the key, and the key has none",
            Self::Time => "the time is before 1970",
            Self::Encoding => "the scheme writes its signature as text",
            Self::Label => "the scheme names its signatures by a label no delivery can carry",
        })
    }
}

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
/// or the delivery lacks what it signs.
pub fn sign(
    signer: &impl Signer,
    scheme: &Scheme<'_>,
    key: SendingKey<'_>,
    outgoing: &Outgoing<'_>,
) -> impl Future<Output = Result<SignedHeaders, Unsigned>> + Send {
    signing(signer, scheme, key, outgoing)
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
        Some(time) => match time.unit {
            Unit::Seconds => u64::try_from(outgoing.at.as_second()),
            Unit::Milliseconds => u64::try_from(outgoing.at.as_millisecond()),
        }
        .map_err(|_| Unsigned::Time)?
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
        Encoding::Hex => base16ct::lower::encode_string(&signature),
        Encoding::Base64 => STANDARD.encode(&signature),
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
        Carried::Field(_) => return Err(Unsigned::Presented),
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
mod tests {
    use std::future::ready;

    use lunarlight_crypto::{CryptoError, PublicKey};
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::Headers;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::{FakeRandom, answered};

    use super::*;
    use crate::vendors;
    use crate::{Keys, Refused, Verified};

    const SECRET: &str = "an invented signing secret";

    fn at() -> Timestamp {
        Timestamp::from_second(1_800_000_000).unwrap()
    }

    /// The pure implementation of the ports, which answers at once.
    fn crypto() -> RustCrypto<FakeRandom> {
        RustCrypto::new(FakeRandom::seeded(7))
    }

    fn sign_with(
        scheme: &Scheme<'_>,
        key: SendingKey<'_>,
        outgoing: &Outgoing<'_>,
    ) -> Result<SignedHeaders, Unsigned> {
        answered(sign(&crypto(), scheme, key, outgoing)).unwrap()
    }

    fn signed(scheme: &Scheme<'_>, outgoing: &Outgoing<'_>) -> Result<SignedHeaders, Unsigned> {
        sign_with(
            scheme,
            SendingKey::Shared(&Key::new(Secret::new(SECRET))),
            outgoing,
        )
    }

    fn verify(
        scheme: &Scheme<'_>,
        headers: &Headers,
        body: &[u8],
        keys: &Keys,
        now: Timestamp,
    ) -> Result<Verified, Refused> {
        answered(crate::verify(&crypto(), scheme, headers, body, keys, now)).unwrap()
    }

    fn verify_sent(
        scheme: &Scheme<'_>,
        sent: Sent<'_>,
        headers: &Headers,
        body: &[u8],
        keys: &Keys,
        now: Timestamp,
    ) -> Result<Verified, Refused> {
        answered(crate::verify_sent(
            &crypto(),
            scheme,
            sent,
            headers,
            body,
            keys,
            now,
        ))
        .unwrap()
    }

    fn received(headers: &SignedHeaders) -> Headers {
        Headers::received(
            headers
                .headers()
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        )
    }

    #[test]
    fn a_stamped_delivery_carries_its_time_and_is_accepted() {
        let scheme = Scheme::stamped("x-signature");
        let written = signed(&scheme, &Outgoing::new(b"{}", at())).unwrap();
        assert_eq!(written.headers().len(), 1, "{written:?}");
        let (name, value) = &written.headers()[0];
        assert_eq!(name, "x-signature");
        assert!(value.starts_with("t=1800000000,v1="), "{value}");
        let keys = Keys::from(Secret::new(SECRET));
        assert!(verify(&scheme, &received(&written), b"{}", &keys, at()).is_ok());
    }

    #[test]
    fn a_stamp_may_name_its_signature_by_another_label() {
        let scheme = Scheme::stamped_labelled("x-hub-signature", "sha256");
        let written = signed(&scheme, &Outgoing::new(b"{}", at())).unwrap();
        assert_eq!(written.headers().len(), 1, "{written:?}");
        let (name, value) = &written.headers()[0];
        assert_eq!(name, "x-hub-signature");
        assert!(value.starts_with("t=1800000000,sha256="), "{value}");
        let keys = Keys::from(Secret::new(SECRET));
        assert!(verify(&scheme, &received(&written), b"{}", &keys, at()).is_ok());
        let as_v1 = Scheme::stamped("x-hub-signature");
        assert!(verify(&as_v1, &received(&written), b"{}", &keys, at()).is_err());
    }

    #[test]
    fn a_label_no_delivery_can_carry_is_not_signed_under() {
        for label in ["", "t", "v1,v2", "v1=v2"] {
            let scheme = Scheme::stamped_labelled("x-signature", label);
            assert_eq!(
                signed(&scheme, &Outgoing::new(b"{}", at())),
                Err(Unsigned::Label),
                "{label}"
            );
            assert_eq!(Unsigned::Label.kind(), "label");
            assert_eq!(
                Unsigned::Label.to_string(),
                "the scheme names its signatures by a label no delivery can carry"
            );
            let keys = Keys::from(Secret::new(SECRET));
            let headers = Headers::received([("x-signature", "t=1800000000,t=00")]);
            let refused = verify(&scheme, &headers, b"{}", &keys, at()).unwrap_err();
            assert_eq!(refused.kind(), "malformed", "{label}");
        }
    }

    #[test]
    fn a_signature_carried_in_the_body_is_not_signed() {
        let scheme = Scheme {
            carried: Carried::Field("signature"),
            ..Scheme::stamped("x-signature")
        };
        assert_eq!(
            signed(&scheme, &Outgoing::new(b"{}", at())),
            Err(Unsigned::Presented)
        );
    }

    #[test]
    fn forgejo_writes_gitea_s_header_beside_its_own() {
        let written = signed(&vendors::FORGEJO_GITEA, &Outgoing::new(b"{}", at())).unwrap();
        let names: Vec<&str> = written
            .headers()
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(names, ["x-forgejo-signature", "x-gitea-signature"]);
        assert_eq!(written.headers()[0].1, written.headers()[1].1);
    }

    #[test]
    fn a_scheme_that_signs_nothing_is_not_signed() {
        for scheme in [
            vendors::GITLAB_TOKEN,
            vendors::GOOGLE_ADS,
            vendors::MATRIX_APPSERVICE,
        ] {
            assert_eq!(
                signed(&scheme, &Outgoing::new(b"{}", at())),
                Err(Unsigned::Presented)
            );
        }
    }

    #[test]
    fn a_text_encoding_writes_no_signature() {
        let scheme = Scheme::body("x-signature", "", Hash::Sha256, Encoding::Text);
        assert_eq!(
            signed(&scheme, &Outgoing::new(b"", at())),
            Err(Unsigned::Encoding)
        );
    }

    #[test]
    fn a_key_of_the_wrong_kind_is_refused() {
        let private = PrivateKey::from_pkcs8(Secret::new(seed(7))).unwrap();
        let outgoing = Outgoing::new(b"", at());
        assert_eq!(
            sign_with(
                &vendors::GITHUB,
                SendingKey::Private(&private, None),
                &outgoing
            ),
            Err(Unsigned::WrongKey)
        );
        assert_eq!(
            signed(&vendors::DISCORD, &outgoing),
            Err(Unsigned::WrongKey)
        );
        assert!(
            sign_with(
                &vendors::DISCORD,
                SendingKey::Private(&private, None),
                &outgoing
            )
            .is_ok()
        );
        assert_eq!(
            sign_with(
                &vendors::STANDARD_WEBHOOKS_ASYMMETRIC,
                SendingKey::Private(&private, None),
                &outgoing.id("msg_1")
            ),
            Err(Unsigned::NoKeyId)
        );
    }

    #[test]
    fn a_key_the_scheme_cannot_read_is_refused() {
        let outgoing = Outgoing::new(b"", at()).id("msg_1");
        for secret in ["", "whsec_not base64!"] {
            let key = Key::new(Secret::new(secret));
            assert_eq!(
                sign_with(
                    &vendors::STANDARD_WEBHOOKS,
                    SendingKey::Shared(&key),
                    &outgoing
                ),
                Err(Unsigned::UnusableKey),
                "{secret:?}"
            );
        }
    }

    #[test]
    fn an_id_that_cannot_be_signed_is_refused() {
        let outgoing = Outgoing::new(b"", at());
        for id in [None, Some(""), Some("a.b")] {
            let outgoing = id.map_or(outgoing, |id| outgoing.id(id));
            assert_eq!(
                signed(&vendors::STANDARD_WEBHOOKS, &outgoing),
                Err(Unsigned::NoId),
                "{id:?}"
            );
        }
        let key = Key::new(Secret::new("whsec_c2VjcmV0"));
        let written = sign_with(
            &vendors::STANDARD_WEBHOOKS,
            SendingKey::Shared(&key),
            &outgoing.id("msg_1"),
        )
        .unwrap();
        let names: Vec<&str> = written
            .headers()
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(
            names,
            ["webhook-signature", "webhook-timestamp", "webhook-id"]
        );
    }

    #[test]
    fn a_scheme_that_signs_the_address_needs_it() {
        let outgoing = Outgoing::new(b"a=1", at());
        assert_eq!(
            signed(&vendors::TWILIO, &outgoing),
            Err(Unsigned::Unaddressed)
        );
        let sent = Sent::new("POST", "https://hooks.example/sms");
        let written = signed(&vendors::TWILIO, &outgoing.sent(sent)).unwrap();
        let keys = Keys::from(Secret::new(SECRET));
        assert!(
            verify_sent(
                &vendors::TWILIO,
                sent,
                &received(&written),
                b"a=1",
                &keys,
                at()
            )
            .is_ok()
        );
    }

    #[test]
    fn a_twilio_key_with_an_id_is_named_and_signs_with_sha_256() {
        let key = Key::new(Secret::new(SECRET)).with_id("webhooks_sharedkey_1");
        let sent = Sent::new("POST", "https://hooks.example/sms");
        let outgoing = Outgoing::new(b"a=1", at()).sent(sent);
        let written = sign_with(&vendors::TWILIO, SendingKey::Shared(&key), &outgoing).unwrap();
        assert_eq!(
            written.headers()[1],
            (
                "x-twilio-webhooks-signature-settings".to_owned(),
                "key=webhooks_sharedkey_1,algorithm=HMAC_SHA256".to_owned()
            )
        );
        let keys: Keys = [key].into_iter().collect();
        assert!(
            verify_sent(
                &vendors::TWILIO,
                sent,
                &received(&written),
                b"a=1",
                &keys,
                at()
            )
            .is_ok()
        );
    }

    #[test]
    fn a_time_before_1970_is_written_by_no_scheme() {
        let before = Timestamp::from_second(-1).unwrap();
        assert_eq!(
            signed(&vendors::STRIPE, &Outgoing::new(b"", before)),
            Err(Unsigned::Time)
        );
        assert_eq!(
            signed(&vendors::HUBSPOT, &Outgoing::new(b"", before)),
            Err(Unsigned::Time)
        );
        assert!(signed(&vendors::GITHUB, &Outgoing::new(b"", before)).is_ok());
        let written = signed(
            &vendors::HUBSPOT,
            &Outgoing::new(b"", at()).sent(Sent::new("POST", "https://a.example/")),
        )
        .unwrap();
        assert_eq!(written.headers()[1].1, "1800000000000");
    }

    #[test]
    fn each_refusal_has_a_kind_and_a_sentence() {
        let all = [
            Unsigned::Presented,
            Unsigned::WrongKey,
            Unsigned::UnusableKey,
            Unsigned::Unaddressed,
            Unsigned::NoId,
            Unsigned::NoKeyId,
            Unsigned::Time,
            Unsigned::Encoding,
        ];
        let mut kinds: Vec<&str> = all.iter().map(|unsigned| unsigned.kind()).collect();
        for unsigned in all {
            assert_ne!(unsigned.to_string(), "");
        }
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), all.len());
    }

    /// A signer that refuses every key, as one does that does not sign
    /// with Ed25519 at all.
    struct Refusing;

    impl Signer for Refusing {
        fn sign(
            &self,
            algorithm: lunarlight_crypto::Algorithm,
            _key: SigningKey<'_>,
            _message: &[u8],
        ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
            ready(Err(CryptoError::Unsupported { algorithm }))
        }

        fn public(
            &self,
            _key: &PrivateKey,
        ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
            ready(Err(CryptoError::Refused { name: None }))
        }
    }

    #[test]
    fn a_key_the_signer_refuses_signs_nothing_and_a_shared_key_never_asks_it() {
        let private = PrivateKey::from_pkcs8(Secret::new(seed(7))).unwrap();
        let outgoing = Outgoing::new(b"{}", at());
        let refused = sign(
            &Refusing,
            &vendors::DISCORD,
            SendingKey::Private(&private, None),
            &outgoing,
        );
        assert_eq!(answered(refused).unwrap(), Err(Unsigned::UnusableKey));
        assert!(answered(Refusing.public(&private)).unwrap().is_err());
        let key = Key::new(Secret::new(SECRET));
        let shared = sign(
            &Refusing,
            &vendors::GITHUB,
            SendingKey::Shared(&key),
            &outgoing,
        );
        assert!(answered(shared).unwrap().is_ok());
    }

    /// The PKCS#8 of RFC 8410 of the Ed25519 key whose seed is 32 times
    /// `byte`.
    fn seed(byte: u8) -> Vec<u8> {
        [
            0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22,
            0x04, 0x20,
        ]
        .into_iter()
        .chain([byte; 32])
        .collect()
    }
}
