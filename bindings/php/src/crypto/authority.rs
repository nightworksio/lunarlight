//! `Lunarlight\Crypto\Authority`, an authority the caller holds, its
//! certificate and its private key, which issues the certificates of the
//! keys below it, written byte by byte as the crate writes them.
//!
//! It holds the private key as the key's own class does: a dump shows its
//! redaction, it has no string, it cannot be serialised, and the key is a
//! `SensitiveParameter`. It signs as a native process signs, with aws-lc,
//! through the crate's own steps, which answer at once.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_crypto::x509;
use lunarlight_crypto_native::AwsLc;

use super::drawn::drawing_or;
use super::jws::at_once;
use super::{Certificate, MadeError, PrivateKey, PublicKey, SelfSigned};
use crate::thrown::{made_by_factories, unmade_object};

/// An authority the caller holds. It is made by `of()` alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Authority")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Authority(Option<Held>);

/// What an `Authority` holds: its own copy of the certificate and the key,
/// as the crate's authority borrows the two it is handed.
struct Held {
    certificate: x509::Certificate,
    key: lunarlight_crypto::PrivateKey,
}

#[php_impl]
impl Authority {
    /// The authority of the certificate `certificate`, which signs with
    /// `key`.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::NotAnAuthority` where the certificate
    /// is no authority's, may not sign certificates or has an empty
    /// subject, and of `UnreadableConstraints` where its name constraints
    /// cannot be read.
    #[php(sensitive(key))]
    pub fn of(certificate: &Certificate, key: &PrivateKey) -> Result<Self, PhpException> {
        let held = Held {
            certificate: certificate.held()?.clone(),
            key: key.key()?.clone(),
        };
        x509::Authority::new(&held.certificate, &held.key)
            .map_err(|error| MadeError::thrown(error, None))?;
        Ok(Self(Some(held)))
    }

    /// The certificate `asked` asks for, for whoever holds the private half
    /// of `key`, issued by this authority and signed with its key. An ECDSA
    /// signature draws from the system's source of random bytes, as
    /// `Signer::sign()` makes one.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::Algorithm` where the algorithm asked
    /// does not fit the authority's key, of `Unpaired` where that is not
    /// the one its certificate is for, and of `OutsideConstraints` where
    /// the authority may not vouch for a name; a `CryptoError` where its
    /// key is refused; and an `X509Error` of `X509Reason::TooLarge` where
    /// the certificate would be larger than one is read, or made out to
    /// more names.
    pub fn issue(&self, asked: &SelfSigned, key: &PublicKey) -> Result<Certificate, PhpException> {
        let held = self.held()?;
        let (asked, key) = (asked.asked()?, key.key()?);
        drawing_or(
            None,
            |drawn| {
                let signer = AwsLc::new(drawn);
                let refused = x509::MadeError::Signing(lunarlight_crypto::CryptoError::Refused {
                    name: None,
                });
                let authority = x509::Authority::new(&held.certificate, &held.key)?;
                at_once(authority.issue(&signer, &asked, key), refused)
            },
            MadeError::thrown,
        )
        .map(Certificate::of)
    }

    /// What a dump shows of it: the name of its key and the key's
    /// redaction.
    ///
    /// # Errors
    ///
    /// An `Error` where the authority was not made by the extension, and
    /// memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let held = self.held()?;
        let mut shown = ZendHashTable::new();
        shown.insert("name", held.key.name())?;
        shown.insert("key", held.key.pkcs8_der().redacted())?;
        Ok(shown)
    }
}

impl Authority {
    /// What it holds.
    fn held(&self) -> Result<&Held, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}
