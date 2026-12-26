//! A certificate issued by an authority the caller holds, rather than
//! signed by its own key: what [`SelfSigned`] writes, but for the parts
//! that say who signed it.

use super::constraints::NameConstraints;
use super::made::{Issuer, key_identifier};
use super::names::directory;
use super::{
    AlternativeName, BasicConstraints, Certificate, MadeError, SUBJECT_KEY_IDENTIFIER, SelfSigned,
    X509Error,
};
use crate::der::{self, Tag};
use crate::port::Signer;
use crate::private::PrivateKey;
use crate::public::PublicKey;

/// An authority the caller holds, its certificate and its private key,
/// which issues the certificates of the keys below it.
///
/// What it issues is what [`SelfSigned`] asks for, byte for byte as that
/// writes it for the key certified, but that:
///
/// - the issuer is the authority's subject, as its certificate writes it,
///   so that a chain links the two by the same bytes;
/// - it is signed with the authority's key, under the algorithm that key
///   signs with where the caller names none;
/// - one extension follows the others, the authority key identifier RFC
///   5280's section 4.2.1.1 has an authority write: the authority's own
///   subject key identifier, as it is written, or where it carries none
///   that is an `OCTET STRING`, the one RFC 7093's first method derives from its key. The serial number is
///   taken over the extensions, so it follows this one too.
///
/// A name outside the authority's own [`NameConstraints`] is refused before
/// anything is signed, by the rules a [`Check`](super::Check) of the chain
/// refuses it by. What the authorities above it constrain is not known
/// here, and neither is a date held to the authority's: a chain is checked
/// for both.
///
/// Its `Debug` shows the key as its own redaction.
#[derive(Debug, Clone)]
pub struct Authority<'a> {
    certificate: &'a Certificate,
    key: &'a PrivateKey,
    constraints: Option<NameConstraints>,
}

impl<'a> Authority<'a> {
    /// The authority of the certificate `certificate`, which signs with
    /// `key`.
    ///
    /// # Errors
    ///
    /// [`MadeError::NotAnAuthority`] where the certificate is no
    /// authority's by its basic constraints, may not sign certificates by
    /// its key usage, or has an empty subject, which RFC 5280 has no
    /// certificate issued under; and [`MadeError::UnreadableConstraints`]
    /// where its name constraints cannot be read.
    pub fn new(certificate: &'a Certificate, key: &'a PrivateKey) -> Result<Self, MadeError> {
        let authority = certificate
            .basic_constraints()
            .is_some_and(BasicConstraints::authority);
        if !authority || !certificate.may_sign_certificates() || certificate.subject().is_empty() {
            return Err(MadeError::NotAnAuthority);
        }
        let constraints = certificate
            .name_constraints()
            .map_err(|_| MadeError::UnreadableConstraints)?;
        Ok(Self {
            certificate,
            key,
            constraints,
        })
    }

    /// The certificate `asked` asks for, for whoever holds the private half
    /// of `key`, issued by this authority and signed by `signer`.
    ///
    /// # Errors
    ///
    /// [`MadeError::Algorithm`] where the algorithm asked does not fit the
    /// authority's key or is not one a certificate is signed under here,
    /// [`MadeError::Signing`] where `signer` refuses that key,
    /// [`MadeError::Unpaired`] where it is not the one the authority's
    /// certificate is for, [`MadeError::OutsideConstraints`] where the
    /// authority may not vouch for a name, and [`MadeError::Unread`] where
    /// the certificate would be larger than one is read, or made out to
    /// more names than are read, asked in that order.
    pub fn issue<'s, S: Signer + ?Sized>(
        &'s self,
        signer: &'s S,
        asked: &'s SelfSigned,
        key: &'s PublicKey,
    ) -> impl Future<Output = Result<Certificate, MadeError>> + Send + 's {
        self.issued(signer, asked, key)
    }

    /// What [`Authority::issue`] answers, as a future of a type nobody
    /// names, which `issue` promises is `Send`.
    async fn issued<S: Signer + ?Sized>(
        &self,
        signer: &S,
        asked: &SelfSigned,
        key: &PublicKey,
    ) -> Result<Certificate, MadeError> {
        let under = asked.under(self.key.kind())?;
        let public = signer.public(self.key).await.map_err(MadeError::Signing)?;
        if &public != self.certificate.key() {
            return Err(MadeError::Unpaired);
        }
        self.vouches(asked)?;
        let issuer = Issuer {
            name: self.certificate.subject().der(),
            identifier: self.identifier(),
        };
        let tbs = asked.to_be_signed(&under.identifier, key, Some(&issuer))?;
        under.certificate(signer, self.key, &tbs).await
    }

    /// Whether its constraints let it vouch for the subject and the names
    /// `asked` is made out to, read as a chain's check reads them.
    fn vouches(&self, asked: &SelfSigned) -> Result<(), MadeError> {
        let names = AlternativeName::list(&asked.general_names()).map_err(MadeError::Unread)?;
        let Some(constraints) = &self.constraints else {
            return Ok(());
        };
        let subject = directory(&asked.subject());
        let subject = subject.ok_or(MadeError::Unread(X509Error::Malformed))?;
        constraints
            .permits(&subject, &names)
            .map_err(|_| MadeError::OutsideConstraints)
    }

    /// The identifier of its key: the one its certificate carries, or one
    /// derived from the key.
    fn identifier(&self) -> Vec<u8> {
        self.certificate
            .extension(SUBJECT_KEY_IDENTIFIER)
            .and_then(|held| der::whole(held.value(), Tag::OCTET_STRING))
            .map_or_else(
                || key_identifier(&self.certificate.key().to_spki()),
                <[u8]>::to_vec,
            )
    }
}
