//! VAPID (RFC 8292): how an application server names itself to a push
//! service, so that a browser which subscribed with its public key takes
//! pushes from the holder of the private one alone.
//!
//! Each request to a push service carries a token signed with ES256 by the
//! application server's key, and the key's public half beside it, as one
//! `Authorization` value: `vapid t=<token>, k=<key>`. The token is a JWT
//! whose claims are:
//!
//! - `aud`, the origin of the push service the request goes to, so a token
//!   one service is handed cannot be played to another;
//! - `exp`, when the token stops being good, which RFC 8292 holds to at
//!   most 24 hours after the request is made: the time is read from the
//!   clock the caller hands in, and a token lasts [`LIFETIME`] unless it
//!   is asked to last otherwise, never past [`MOST_LIFETIME`];
//! - `sub`, who the push service may contact about the server's pushes, a
//!   `mailto:` or an `https:` address. RFC 8292 lets it be left out, and
//!   Apple's push service refuses a token whose `sub` is anything else or
//!   nothing, so it is required here and held to those two forms.
//!
//! The token's header and claims are written one way, members in one order
//! and nothing escaped (neither claim may hold a character that JSON would
//! escape), so the same claims give the same bytes to sign in every
//! language. The signature is ECDSA's, which is random: two tokens of the
//! same claims differ in it alone.
//!
//! The key is a [`VapidKey`], a private key on P-256 with its public half
//! beside it, read from any form [`PrivateKey`] reads, or from the pair of
//! base64url texts a Web Push library hands out. Its public half is what a
//! browser subscribes with, as `applicationServerKey`, and what each
//! request names as `k`. The private key never prints.

use std::fmt;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use lunarlight_clock::whole_second;
use lunarlight_secret::{Secret, SecretText};
use zeroize::Zeroizing;

use crate::algorithm::{Algorithm, Curve, KeyKind};
use crate::error::{CryptoError, KeyError, Reason};
use crate::jws;
use crate::port::Signer;
use crate::private::{PrivateKey, SigningKey};
use crate::public::PublicKey;

/// The longest a token may be good for: RFC 8292 has `exp` at most 24
/// hours after the request is made, and a push service refuses a token
/// that asks for more.
pub const MOST_LIFETIME: Duration = Duration::from_hours(24);

/// How long a token is good for unless it is asked to be good for
/// otherwise: twelve hours, half the most, so that a clock a little ahead
/// of the push service's does not push a token past the day it allows.
pub const LIFETIME: Duration = Duration::from_hours(12);

/// The most bytes of a `sub`: room for the longest mail address and a URL
/// of a site's contact page.
pub const MOST_SUBJECT_BYTES: usize = 512;

/// The most bytes of an `aud`: room for the longest host name, its port and
/// the scheme.
pub const MOST_AUDIENCE_BYTES: usize = 512;

/// The header of every token: a JWT, signed with ES256, in the order RFC
/// 8292's example writes it.
pub const HEADER: &str = r#"{"typ":"JWT","alg":"ES256"}"#;

/// The scheme and the separator of a `sub` that is a mail address.
const MAILTO: &str = "mailto:";

/// The scheme and the separator of an address over HTTPS.
const HTTPS: &str = "https://";

/// Why a key, a contact or a claim is not one a token is signed with.
///
/// It names what is wrong and never the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum VapidError {
    /// The key is not an elliptic curve key on P-256, the one curve ES256
    /// signs on.
    Curve,
    /// The key carries no public half beside its private value, which a
    /// request has to name.
    Unpaired,
    /// The contact is not a `mailto:` address with a mailbox in it or an
    /// `https:` address with a host, of at most [`MOST_SUBJECT_BYTES`]
    /// characters a URI may hold unencoded.
    Subject,
    /// The push service is not named by an origin: `https://` and a host,
    /// with nothing after it, of at most [`MOST_AUDIENCE_BYTES`].
    Audience,
    /// The token would be good for less than a second, or for longer than
    /// [`MOST_LIFETIME`].
    Lifetime,
}

impl VapidError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Curve => "curve",
            Self::Unpaired => "unpaired",
            Self::Subject => "subject",
            Self::Audience => "audience",
            Self::Lifetime => "lifetime",
        }
    }
}

impl fmt::Display for VapidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Curve => f.write_str("the key is not an EC key on P-256, which ES256 signs with"),
            Self::Unpaired => f.write_str(
                "the key carries no public half beside it; give it as a JWK, as the base64url pair, or as PEM written with its public point",
            ),
            Self::Subject => write!(
                f,
                "the contact is not a mailto: address or an https: address of at most {MOST_SUBJECT_BYTES} bytes"
            ),
            Self::Audience => write!(
                f,
                "the push service is not named by an https origin of at most {MOST_AUDIENCE_BYTES} bytes"
            ),
            Self::Lifetime => write!(
                f,
                "a token is good for at least a second and at most {} hours",
                MOST_LIFETIME.as_secs() / 3600
            ),
        }
    }
}

impl std::error::Error for VapidError {}

/// An application server's key: a private key on P-256 and the public half
/// it carries.
///
/// The private key is a [`PrivateKey`], held as PKCS#8 with its public
/// point written inside it, so an implementation of [`Signer`] that reads
/// the point checks it against the private value and refuses a pair that
/// does not match, rather than sign what no push service accepts. Its
/// `Debug` shows the public half and the private key's redaction, and its
/// `Display` the redaction alone.
#[derive(Clone)]
pub struct VapidKey {
    private: PrivateKey,
    public: PublicKey,
    /// The public point in base64url, written once.
    written: String,
}

impl VapidKey {
    /// The key `private`, read from any form [`PrivateKey`] reads, with the
    /// public point it carries: a key OpenSSL wrote, one Web Crypto
    /// exported, and one read from a JWK each carry it.
    ///
    /// # Errors
    ///
    /// [`VapidError::Curve`] where it is not on P-256, and
    /// [`VapidError::Unpaired`] where it carries no public point.
    pub fn new(private: PrivateKey) -> Result<Self, VapidError> {
        if private.kind() != KeyKind::Ec(Curve::P256) {
            return Err(VapidError::Curve);
        }
        let point = private.ec_point().ok_or(VapidError::Unpaired)?;
        // The point was read as a key on the curve when the private key
        // was, so it is one here.
        let public = PublicKey::ec(Curve::P256, &point).map_err(|_| VapidError::Unpaired)?;
        Ok(Self {
            private,
            public,
            written: URL_SAFE_NO_PAD.encode(point),
        })
    }

    /// The key of the pair a Web Push library hands out: `public`, the
    /// uncompressed point, and `private`, the 32 bytes of the scalar, each
    /// in base64url without padding. The private key is named after the
    /// secret.
    ///
    /// # Errors
    ///
    /// [`Reason::Encoding`] where either is not base64url,
    /// [`Reason::Invalid`] where the point or the scalar is not as long as
    /// one on P-256, and [`Reason::Unsupported`] where the point is
    /// compressed. An error about the scalar names the secret.
    pub fn from_base64url(public: &str, private: &Secret<String>) -> Result<Self, KeyError> {
        let point = URL_SAFE_NO_PAD
            .decode(public)
            .map_err(|_| KeyError::new(Reason::Encoding))?;
        let public = PublicKey::ec(Curve::P256, &point)?;
        let name = private.name();
        let scalar = Zeroizing::new(
            URL_SAFE_NO_PAD
                .decode(private.expose())
                .map_err(|_| KeyError::new(Reason::Encoding).named(name))?,
        );
        if scalar.len() != Curve::P256.length() {
            return Err(KeyError::new(Reason::Invalid).named(name));
        }
        let private = PrivateKey::ec(Curve::P256, &scalar, &point, name)?;
        Ok(Self {
            private,
            public,
            written: URL_SAFE_NO_PAD.encode(point),
        })
    }

    /// The private key, which signs each token.
    #[must_use]
    pub const fn private(&self) -> &PrivateKey {
        &self.private
    }

    /// The public half, which checks each token.
    #[must_use]
    pub const fn public(&self) -> &PublicKey {
        &self.public
    }

    /// The public half as the uncompressed point in base64url without
    /// padding: what a browser subscribes with, as `applicationServerKey`,
    /// and what each request names as `k`.
    #[must_use]
    pub fn application_server_key(&self) -> &str {
        &self.written
    }
}

/// Shows the public half, and the private key as its own `Debug` shows it,
/// never its bytes.
impl fmt::Debug for VapidKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VapidKey")
            .field("public", &self.application_server_key())
            .field("private", &self.private)
            .finish_non_exhaustive()
    }
}

/// The redaction, as the private key's own `Display` writes it.
impl fmt::Display for VapidKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.private, f)
    }
}

/// Who a push service may contact about an application server's pushes: a
/// `mailto:` or an `https:` address, the token's `sub`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Subject(String);

impl Subject {
    /// The contact `text`: `mailto:` and a mailbox with an `@` inside it,
    /// or `https://` and a host with no login, each scheme in lower case,
    /// of at most [`MOST_SUBJECT_BYTES`] bytes, each a character a URI
    /// holds unencoded.
    ///
    /// # Errors
    ///
    /// [`VapidError::Subject`] where it is not.
    pub fn new(text: &str) -> Result<Self, VapidError> {
        let mailbox = text.strip_prefix(MAILTO).is_some_and(|mailbox| {
            mailbox
                .find('@')
                .is_some_and(|at| at > 0 && at.saturating_add(1) < mailbox.len())
        });
        let site = text
            .strip_prefix(HTTPS)
            .is_some_and(|rest| host(rest).is_some());
        if text.len() <= MOST_SUBJECT_BYTES && unencoded(text) && (mailbox || site) {
            Ok(Self(text.to_owned()))
        } else {
            Err(VapidError::Subject)
        }
    }

    /// The contact as it was given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The claims of one token: the push service it is for, when it stops
/// being good, and who to contact.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Claims {
    audience: String,
    expires: i64,
    subject: Subject,
}

impl Claims {
    /// The claims of a token for the push service whose origin is
    /// `audience`, made at `now` and good for `lifetime`, naming `subject`.
    ///
    /// `exp` is `now` in whole seconds since 1970, rounded down, and the
    /// whole seconds of `lifetime` after it, so a token is never good for
    /// longer than it was asked to be.
    ///
    /// # Errors
    ///
    /// [`VapidError::Audience`] where `audience` is not `https://` and a
    /// host with no login, with nothing after it, of at most
    /// [`MOST_AUDIENCE_BYTES`] bytes a URI holds unencoded, and
    /// [`VapidError::Lifetime`] where `lifetime` is shorter than a second
    /// or longer than [`MOST_LIFETIME`].
    pub fn new(
        audience: &str,
        subject: &Subject,
        now: Timestamp,
        lifetime: Duration,
    ) -> Result<Self, VapidError> {
        let origin = audience
            .strip_prefix(HTTPS)
            .and_then(host)
            .is_some_and(|host| host.len().saturating_add(HTTPS.len()) == audience.len());
        if audience.len() > MOST_AUDIENCE_BYTES || !unencoded(audience) || !origin {
            return Err(VapidError::Audience);
        }
        let seconds = i64::try_from(lifetime.as_secs()).unwrap_or(i64::MAX);
        if seconds == 0 || lifetime > MOST_LIFETIME {
            return Err(VapidError::Lifetime);
        }
        // A time before 1970 is in the whole second before it, not after.
        Ok(Self {
            audience: audience.to_owned(),
            expires: whole_second(now).saturating_add(seconds),
            subject: subject.clone(),
        })
    }

    /// The origin of the push service the token is for, its `aud`.
    #[must_use]
    pub fn audience(&self) -> &str {
        &self.audience
    }

    /// When the token stops being good, in seconds since 1970, its `exp`.
    #[must_use]
    pub const fn expires(&self) -> i64 {
        self.expires
    }

    /// Who to contact, its `sub`.
    #[must_use]
    pub const fn subject(&self) -> &Subject {
        &self.subject
    }

    /// The claims as the token's payload: `aud`, `exp` and `sub`, in that
    /// order, written as [`jws::Claims`] writes any JWT's, with nothing to
    /// escape in either text. The three names differ, so it is written
    /// whole.
    fn payload(&self) -> String {
        jws::Claims::new()
            .text("aud", &self.audience)
            .number("exp", self.expires)
            .text("sub", self.subject.as_str())
            .written()
            .unwrap_or_default()
    }
}

/// The token of `claims`, signed by `signer` with `key` under ES256: the
/// [`HEADER`], the claims and the signature, as a compact JWS. It is a
/// bearer's credential until it expires, so it is answered as a secret.
///
/// # Errors
///
/// As [`Signer::sign`] refuses the key: [`CryptoError::Refused`] where its
/// public half is not its own, for an implementation that checks.
pub fn token<'a, S: Signer + ?Sized>(
    signer: &'a S,
    key: &'a VapidKey,
    claims: &'a Claims,
) -> impl Future<Output = Result<Secret<String>, CryptoError>> + Send + 'a {
    signed(signer, key, claims)
}

/// What [`token`] answers, as a future of a type nobody names, which
/// `token` promises is `Send`.
async fn signed<S: Signer + ?Sized>(
    signer: &S,
    key: &VapidKey,
    claims: &Claims,
) -> Result<Secret<String>, CryptoError> {
    let payload = claims.payload();
    jws::sign(
        signer,
        Algorithm::EcdsaP256Sha256,
        SigningKey::Private(&key.private),
        HEADER.as_bytes(),
        payload.as_bytes(),
    )
    .await
}

/// The value of the `Authorization` header that carries `token` and names
/// `key`'s public half: `vapid t=<token>, k=<key>`. The token is its
/// secret, so it shows as `vapid t=[REDACTED], k=<key>`: the key is the
/// public half a browser subscribed with, and shows which server signed.
#[must_use]
pub fn authorization(token: &Secret<String>, key: &VapidKey) -> SecretText {
    SecretText::plain("vapid t=")
        .then_secret(token.clone())
        .then(format!(", k={}", key.application_server_key()))
}

/// The host at the start of `rest`, the text after `https://`: up to the
/// first `/`, `?` or `#`, where it is not empty and holds no login.
fn host(rest: &str) -> Option<&str> {
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    rest.get(..end)
        .filter(|host| !host.is_empty() && !host.contains('@'))
}

/// Whether every byte of `text` is one a URI holds unencoded (RFC 3986,
/// section 2): a letter, a digit, an unreserved or a reserved character, or
/// `%`. None of them is one JSON escapes, so a claim is written as it is.
fn unencoded(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-._~:/?#[]@!$&'()*+,;=%".contains(&byte))
}

#[cfg(test)]
mod tests;
