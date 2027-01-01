//! `Lunarlight\Crypto\SelfSignedAuthority`, the certificate of an
//! authority of the caller's own, which says what names it may vouch for
//! and how many authorities may stand below it, written byte by byte as
//! the crate writes it, for an `Authority` to issue under.
//!
//! It is signed as a native process signs, with aws-lc, through the
//! crate's own steps, which answer at once. The key it is signed with is a
//! `SensitiveParameter`, which no trace shows.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_crypto::x509;
use lunarlight_crypto_native::AwsLc;

use super::drawn::drawing_or;
use super::jws::at_once;
use super::{Algorithm, Certificate, MadeError, PrivateKey};
use crate::failure;
use crate::thrown::{made_by_factories, unmade_object};

/// An authority to be made, signed by its own key. It is made by
/// `permitting()` and `ofAnyName()` alone, and each method answers an
/// authority asked anew.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\SelfSignedAuthority")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct SelfSignedAuthority(Option<x509::SelfSignedAuthority>);

#[php_impl]
impl SelfSignedAuthority {
    /// An authority of the common name `name` that may vouch for the hosts
    /// of `names`, a list of texts, and those below them, and no other.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::CommonName`, of `MadeReason::Name`
    /// where one of them is no host's name, and of
    /// `MadeReason::UnreadableConstraints` where there is none or more than
    /// are read; and a `TypeError` where one of them is no text.
    pub fn permitting(name: &str, names: &ZendHashTable) -> Result<Self, PhpException> {
        let names = names
            .values()
            .map(|given| {
                let text = given.string();
                text.ok_or_else(|| failure::type_error("a name permitted is a string"))
            })
            .collect::<Result<Vec<String>, PhpException>>()?;
        Self::made(x509::SelfSignedAuthority::permitting(
            name,
            names.iter().map(String::as_str),
        ))
    }

    /// An authority of the common name `name` that may vouch for any name
    /// there is.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::CommonName`.
    pub fn of_any_name(name: &str) -> Result<Self, PhpException> {
        Self::made(x509::SelfSignedAuthority::of_any_name(name))
    }

    /// The same authority, with at most `longest` authorities between it
    /// and a certificate for a key.
    ///
    /// # Errors
    ///
    /// A `ValueError` where that is below 0 or past 4294967295.
    pub fn with_path_length(&self, longest: i64) -> Result<Self, PhpException> {
        let longest = u32::try_from(longest)
            .map_err(|_| failure::value_error("a path length is from 0 to 4294967295"))?;
        Ok(Self(Some(self.asked()?.with_path_length(longest))))
    }

    /// The same authority, holding from the second `notBefore` to the
    /// second `notAfter`, both included, each in seconds since the Unix
    /// epoch.
    ///
    /// # Errors
    ///
    /// A `MadeError` of `MadeReason::Dates`.
    pub fn holding(&self, notBefore: i64, notAfter: i64) -> Result<Self, PhpException> {
        Self::made(self.asked()?.holding(notBefore, notAfter))
    }

    /// The same authority, signed under `algorithm`, which must fit the
    /// key it is signed with.
    ///
    /// # Errors
    ///
    /// An `Error` where the authority was not made by the extension.
    pub fn signed_under(&self, algorithm: Algorithm) -> Result<Self, PhpException> {
        Ok(Self(Some(self.asked()?.signed_under(algorithm.read()))))
    }

    /// The authority's certificate, signed by `key`, which it is made for.
    ///
    /// # Errors
    ///
    /// Those of `SelfSigned::sign()`.
    #[php(sensitive(key))]
    pub fn sign(&self, key: &PrivateKey) -> Result<Certificate, PhpException> {
        let (asked, key) = (self.asked()?, key.key()?);
        drawing_or(
            None,
            |drawn| {
                let signer = AwsLc::new(drawn);
                let refused = x509::MadeError::Signing(lunarlight_crypto::CryptoError::Refused {
                    name: None,
                });
                at_once(asked.sign(&signer, key), refused)
            },
            MadeError::thrown,
        )
        .map(Certificate::of)
    }
}

impl SelfSignedAuthority {
    /// The authority `asked` asks for, or its refusal, to be thrown.
    ///
    /// # Errors
    ///
    /// The `MadeError` it answers.
    fn made(
        asked: Result<x509::SelfSignedAuthority, x509::MadeError>,
    ) -> Result<Self, PhpException> {
        asked
            .map(|asked| Self(Some(asked)))
            .map_err(|error| MadeError::thrown(error, None))
    }

    /// What it asks for, to be asked anew.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    fn asked(&self) -> Result<x509::SelfSignedAuthority, PhpException> {
        self.0.clone().ok_or_else(unmade_object)
    }
}
