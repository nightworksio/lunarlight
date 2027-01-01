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
mod own;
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
mod sealing_key;
mod signing;
#[cfg(feature = "crypto-rustcrypto")]
mod unbundled;
mod vapid;
mod x509;
mod x509_error;

#[cfg(debug_assertions)]
pub(crate) use algorithm::uncased_algorithm;
#[cfg(debug_assertions)]
pub(crate) use drawn::ungiven;

use ext_php_rs::builders::ModuleBuilder;

use crate::identity::Classes;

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
pub(crate) use own::{Network, SelfSignedAuthority};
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
pub(crate) use sealing_key::SealingKey;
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
        .identity_class::<KeyError>()
        .identity_class::<PemError>()
        .identity_class::<JwsError>()
        .identity_class::<X509Error>()
        .identity_class::<ChainError>()
        .identity_class::<MadeError>()
        .identity_class::<VapidError>()
        .identity_class::<PasswordError>()
        .identity_class::<CryptoError>()
        .identity_class::<DrawError>()
        .identity_class::<SharedKey>()
        .identity_class::<SealingKey>()
        .identity_class::<Sealing>()
        .identity_class::<Coding>()
        .identity_class::<Coded>()
        .identity_class::<BoxPublicKey>()
        .identity_class::<BoxPrivateKey>()
        .identity_class::<AgreementPublicKey>()
        .identity_class::<AgreementPrivateKey>()
        .identity_class::<AuthSecret>()
        .identity_class::<Subscription>()
        .identity_class::<PublicKey>()
        .identity_class::<CoseKey>()
        .identity_class::<PrivateKey>()
        .identity_class::<Key>()
        .identity_class::<Jwk>()
        .identity_class::<Limits>()
        .identity_class::<JwkSet>()
        .identity_class::<Jws>()
        .identity_class::<Compact>()
        .identity_class::<Claims>()
        .identity_class::<Signer>()
        .identity_class::<Verifier>()
        .identity_class::<Digest>()
        .identity_class::<Parts>()
        .identity_class::<Bucket>()
        .identity_class::<Encoding>()
        .identity_class::<Tag>()
        .identity_class::<DerElement>()
        .identity_class::<DerReader>()
        .identity_class::<Der>()
        .identity_class::<Pem>()
        .identity_class::<Certificate>()
        .identity_class::<Name>()
        .identity_class::<Attribute>()
        .identity_class::<Extension>()
        .identity_class::<BasicConstraints>()
        .identity_class::<AlternativeName>()
        .identity_class::<NameConstraints>()
        .identity_class::<RevocationList>()
        .identity_class::<Check>()
        .identity_class::<Named>()
        .identity_class::<SelfSigned>()
        .identity_class::<Network>()
        .identity_class::<SelfSignedAuthority>()
        .identity_class::<Authority>()
        .identity_class::<VapidKey>()
        .identity_class::<Subject>()
        .identity_class::<VapidClaims>()
        .identity_class::<Vapid>()
        .identity_class::<Hashing>()
        .identity_class::<PasswordLimits>()
        .identity_class::<PasswordHash>();
    #[cfg(feature = "crypto-rustcrypto")]
    let module = module
        .enumeration::<BundleReason>()
        .identity_class::<BundleError>()
        .identity_class::<Bundling>()
        .enumeration::<OldAlgorithm>()
        .enumeration::<UnbundleReason>()
        .identity_class::<UnbundleError>()
        .identity_class::<Unbundling>()
        .identity_class::<Unbundled>()
        .identity_class::<Pkcs12>();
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
