//! `Lunarlight\Crypto\…`: the hashes, the HMACs and the digests of framed
//! parts every language computes alike, the encodings bytes are written
//! in, the DER and PEM keys travel in, keys read and drawn, signatures,
//! JSON Web Keys and tokens, X.509 certificates read, checked to roots,
//! made and issued, VAPID's tokens, passwords' hashes, and values sealed, agreed and
//! opened, over the crate.
//!
//! A hash, an HMAC and a digest have one answer, which every library gives,
//! so the crate computes them itself rather than through a port, and so
//! does the extension: no PHP function is asked. A hash is an enum whose
//! cases answer their digest (`Hash::Sha256->digest()`), each method a
//! handler registered with its cases when PHP starts the extension
//! (`cases`).
//!
//! A key is held as the crate holds it, in a secret that no printer of
//! PHP reaches: a dump shows its redaction, it has no string, it cannot be
//! serialised, and its bytes leave only through a method whose name starts
//! with `expose`, as in every language. Every parameter that takes a key,
//! or bytes that may be one, is a `SensitiveParameter`, which no trace
//! shows.
//!
//! What is sealed is sealed as a native process seals it: a value under a
//! `SharedKey` with aws-lc, through `lunarlight-crypto-native`, and what
//! that hands on, a sealed box, a secret agreed on P-256, a push message
//! and a coded body, with `lunarlight-crypto-rustcrypto`. Each draws its
//! random bytes from the `Random\Randomizer` the caller hands over, or
//! from PHP's own `random_bytes()`, and answers what it opens as a
//! `Secret`. Where the build carries `crypto-rustcrypto`, a certificate
//! and its key are written in a PKCS#12 bundle, and read from one, with the
//! adapter too.

mod algorithm;
mod authority;
mod claims;
mod cose_key;
mod der;
mod digest;
mod draw;
mod drawn;
mod encoding;
mod error;
mod jwk;
mod jwk_set;
mod jws;
mod jws_error;
mod key;
mod made;
mod names;
mod password;
mod pem;
#[cfg(feature = "crypto-rustcrypto")]
mod pkcs12;
mod private;
mod public;
mod push;
mod revocation_list;
mod sealed_box;
mod sealing;
mod signing;
#[cfg(feature = "crypto-rustcrypto")]
mod unbundled;
mod vapid;
mod x509;
mod x509_error;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use algorithm::{Algorithm, Curve, KeyKind};
pub(crate) use authority::Authority;
pub(crate) use claims::Claims;
pub(crate) use cose_key::CoseKey;
pub(crate) use der::{Der, DerElement, DerReader, Tag, TagClass};
pub(crate) use digest::{Bucket, Digest, Framing, Hash, Parts};
pub(crate) use draw::{DrawError, DrawReason};
#[cfg(feature = "gateway")]
pub(crate) use drawn::Drawn;
#[cfg(any(
    feature = "activitypub",
    feature = "gateway",
    feature = "oauth",
    feature = "token",
    feature = "webpush"
))]
pub(crate) use drawn::drawing_or;
pub(crate) use encoding::Encoding;
pub(crate) use error::{CryptoError, Failure, KeyError, Reason};
pub(crate) use jwk::Jwk;
pub(crate) use jwk_set::{JwkSet, Limits};
#[cfg(any(
    feature = "activitypub",
    feature = "oauth",
    feature = "token",
    feature = "webpush"
))]
pub(crate) use jws::at_once;
pub(crate) use jws::{Compact, Jws};
pub(crate) use jws_error::{JwsError, JwsReason};
pub(crate) use key::SharedKey;
#[cfg(feature = "webpush")]
pub(crate) use key::text;
pub(crate) use made::{Named, Purpose, SelfSigned};
pub(crate) use names::{AlternativeName, NameConstraints, NameKind};
pub(crate) use password::{Hashing, PasswordError, PasswordHash, PasswordLimits, PasswordReason};
pub(crate) use pem::{Pem, PemError, PemReason};
#[cfg(feature = "crypto-rustcrypto")]
pub(crate) use pkcs12::{BundleError, BundleReason, Bundling, Pkcs12};
#[cfg(feature = "oauth")]
pub(crate) use private::signing;
pub(crate) use private::{Key, PrivateKey};
pub(crate) use public::PublicKey;
pub(crate) use push::{AgreementPrivateKey, AgreementPublicKey, AuthSecret, Subscription};
pub(crate) use revocation_list::RevocationList;
pub(crate) use sealed_box::{BoxPrivateKey, BoxPublicKey};
pub(crate) use sealing::{Cipher, Coded, Coding, Sealing};
pub(crate) use signing::{Signer, Verifier};
#[cfg(feature = "crypto-rustcrypto")]
pub(crate) use unbundled::{OldAlgorithm, UnbundleError, UnbundleReason, Unbundled, Unbundling};
pub(crate) use vapid::{Subject, Vapid, VapidClaims, VapidError, VapidKey, VapidReason};
pub(crate) use x509::{Attribute, BasicConstraints, Certificate, Check, Extension, Name, Reading};
pub(crate) use x509_error::{
    ChainError, ChainReason, MadeError, MadeReason, X509Error, X509Reason,
};

/// The classes of the component, and of its bundles where the build
/// carries `crypto-rustcrypto`.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    let module = module
        .enumeration::<Framing>()
        .enumeration::<Reason>()
        .enumeration::<Failure>()
        .enumeration::<Cipher>()
        .enumeration::<DrawReason>()
        .enumeration::<TagClass>()
        .enumeration::<PemReason>()
        .enumeration::<JwsReason>()
        .enumeration::<Reading>()
        .enumeration::<X509Reason>()
        .enumeration::<ChainReason>()
        .enumeration::<MadeReason>()
        .enumeration::<Purpose>()
        .enumeration::<NameKind>()
        .enumeration::<VapidReason>()
        .enumeration::<PasswordReason>()
        .class::<KeyError>()
        .class::<PemError>()
        .class::<JwsError>()
        .class::<X509Error>()
        .class::<ChainError>()
        .class::<MadeError>()
        .class::<VapidError>()
        .class::<PasswordError>()
        .class::<CryptoError>()
        .class::<DrawError>()
        .class::<SharedKey>()
        .class::<Sealing>()
        .class::<Coding>()
        .class::<Coded>()
        .class::<BoxPublicKey>()
        .class::<BoxPrivateKey>()
        .class::<AgreementPublicKey>()
        .class::<AgreementPrivateKey>()
        .class::<AuthSecret>()
        .class::<Subscription>()
        .class::<PublicKey>()
        .class::<CoseKey>()
        .class::<PrivateKey>()
        .class::<Key>()
        .class::<Jwk>()
        .class::<Limits>()
        .class::<JwkSet>()
        .class::<Jws>()
        .class::<Compact>()
        .class::<Claims>()
        .class::<Signer>()
        .class::<Verifier>()
        .class::<Digest>()
        .class::<Parts>()
        .class::<Bucket>()
        .class::<Encoding>()
        .class::<Tag>()
        .class::<DerElement>()
        .class::<DerReader>()
        .class::<Der>()
        .class::<Pem>()
        .class::<Certificate>()
        .class::<Name>()
        .class::<Attribute>()
        .class::<Extension>()
        .class::<BasicConstraints>()
        .class::<AlternativeName>()
        .class::<NameConstraints>()
        .class::<RevocationList>()
        .class::<Check>()
        .class::<Named>()
        .class::<SelfSigned>()
        .class::<Authority>()
        .class::<VapidKey>()
        .class::<Subject>()
        .class::<VapidClaims>()
        .class::<Vapid>()
        .class::<Hashing>()
        .class::<PasswordLimits>()
        .class::<PasswordHash>();
    #[cfg(feature = "crypto-rustcrypto")]
    let module = module
        .enumeration::<BundleReason>()
        .class::<BundleError>()
        .class::<Bundling>()
        .enumeration::<OldAlgorithm>()
        .enumeration::<UnbundleReason>()
        .class::<UnbundleError>()
        .class::<Unbundling>()
        .class::<Unbundled>()
        .class::<Pkcs12>();
    module
}

/// Registers `Hash`, whose cases answer their length and their digest,
/// and `Algorithm`, `KeyKind` and `Curve`, whose cases answer what the
/// crate answers of them, when PHP starts the extension.
///
/// # Errors
///
/// Where PHP refuses it, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    digest::startup()?;
    algorithm::startup()
}
