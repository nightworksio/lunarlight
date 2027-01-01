//! An authority of the caller's own: a certificate that says its key may
//! sign others, signed by that key itself, as [`SelfSignedAuthority`]
//! says, for an [`Authority`](super::Authority) to issue under.

use lunarlight_idna::host::{Rules, check};

use super::made::{
    Dates, NAME_CONSTRAINTS, Part, common_name, extension, identified, subject, under,
};
use super::{Certificate, LAST_SECOND, MOST_NAMES, MadeError};
use crate::algorithm::Algorithm;
use crate::der::{self, Tag};
use crate::port::Signer;
use crate::private::PrivateKey;

/// The key usage of an authority's key: `keyCertSign` and `cRLSign`, the
/// last bit unused.
const SIGNS_CERTIFICATES: &[u8] = &[0x03, 0x02, 0x01, 0x06];

/// The `BOOLEAN` true of an authority's basic constraints.
const AN_AUTHORITY: &[u8] = &[0x01, 0x01, 0xff];

/// An authority to be made, signed by its own key: its name, the names in
/// DNS it may vouch for, how many authorities may stand below it, the dates
/// it holds between and the algorithm it is signed under.
///
/// Whoever trusts an authority takes every certificate it signs, so one
/// that a household or a test puts on a phone is, unless it says otherwise,
/// one that can vouch for a bank. Two things it writes itself keep it to
/// its own, each critical, so that a reader that does not know one refuses
/// the authority rather than pass over it:
///
/// - the names it permits (RFC 5280, section 4.2.1.10): a host's name is
///   within `home.example` where it is that name or has labels before it.
///   One that permits every name is asked for as such,
///   [`of_any_name`](Self::of_any_name).
/// - how many authorities may stand between it and a certificate for a key
///   (section 4.2.1.9): none, unless
///   [`with_path_length`](Self::with_path_length) says more.
///
/// # What each is, and is not, held to by
///
/// The names permitted are names in DNS alone. An authority of its own is
/// not kept by them from vouching for an address, a mailbox or a name of
/// attributes, as RFC 5280 constrains each kind by itself, and a common
/// name is no host's name (RFC 9525, section 2).
///
/// A [`Check`](super::Check) holds a chain to both, the authority being the
/// root it is checked to or standing in the chain. A reader that keeps of a
/// root its name, its key and its name constraints, as `rustls-webpki` does,
/// never sees a root's path length; OpenSSL does. The names hold there all
/// the same, whoever stands between.
///
/// # What is written
///
/// It is fixed by what is asked, so every implementation writes the same
/// bytes for the same key, name and dates: version 3; the serial number,
/// the dates, the key's identifier and the signature as
/// [`SelfSigned`](super::SelfSigned) writes them; the issuer and the subject
/// the same name, its common name alone; and the extensions, in this order:
/// basic constraints, critical, that it is an authority, and its path
/// length; key usage, critical, that it signs certificates and revocation
/// lists and nothing else; the name constraints, critical, where it permits
/// some names alone; and the key's identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfSignedAuthority {
    common_name: String,
    permitted: Vec<String>,
    path_length: u32,
    dates: Dates,
    algorithm: Option<Algorithm>,
}

impl SelfSignedAuthority {
    /// An authority of the common name `name` that may vouch for the hosts
    /// of `names` and those below them, and no other, holding from the Unix
    /// epoch to [`LAST_SECOND`], with no authority below it.
    ///
    /// # Errors
    ///
    /// [`MadeError::CommonName`] where `name` is empty, longer than
    /// [`MOST_COMMON_NAME`](super::MOST_COMMON_NAME) characters, or holds a
    /// control character; [`MadeError::Name`] where one of `names` is no
    /// host's name, a wildcard and a name that starts with a dot among them,
    /// as each name permits those below it; and
    /// [`MadeError::UnreadableConstraints`] where there are none, which would
    /// permit every name, or more than [`MOST_NAMES`].
    pub fn permitting<'n>(
        name: &str,
        names: impl IntoIterator<Item = &'n str>,
    ) -> Result<Self, MadeError> {
        let mut asked = Self::of_any_name(name)?;
        for name in names {
            if check(name, Rules::new()).is_err() {
                return Err(MadeError::Name);
            }
            if asked.permitted.len() == MOST_NAMES {
                return Err(MadeError::UnreadableConstraints);
            }
            asked.permitted.push(name.to_owned());
        }
        if asked.permitted.is_empty() {
            return Err(MadeError::UnreadableConstraints);
        }
        Ok(asked)
    }

    /// An authority of the common name `name` that may vouch for any name
    /// there is: whoever holds its key is every host there is to whoever
    /// trusts it.
    ///
    /// # Errors
    ///
    /// [`MadeError::CommonName`], as [`SelfSignedAuthority::permitting`]
    /// has it.
    pub fn of_any_name(name: &str) -> Result<Self, MadeError> {
        Ok(Self {
            common_name: common_name(name)?,
            permitted: Vec::new(),
            path_length: 0,
            dates: Dates::new(0, LAST_SECOND)?,
            algorithm: None,
        })
    }

    /// The same authority, with at most `longest` authorities between it
    /// and a certificate for a key.
    #[must_use]
    pub const fn with_path_length(mut self, longest: u32) -> Self {
        self.path_length = longest;
        self
    }

    /// The same authority, holding from the second `not_before` to the
    /// second `not_after`, both included, each in seconds since the Unix
    /// epoch.
    ///
    /// # Errors
    ///
    /// [`MadeError::Dates`], as [`SelfSigned::holding`](super::SelfSigned::holding)
    /// has it.
    pub fn holding(mut self, not_before: i64, not_after: i64) -> Result<Self, MadeError> {
        self.dates = Dates::new(not_before, not_after)?;
        Ok(self)
    }

    /// The same authority, signed under `algorithm`, as
    /// [`SelfSigned::signed_under`](super::SelfSigned::signed_under) has it.
    #[must_use]
    pub const fn signed_under(mut self, algorithm: Algorithm) -> Self {
        self.algorithm = Some(algorithm);
        self
    }

    /// The authority's certificate, signed by `signer` with `key`, which it
    /// is made for: its public half is the one `signer` works out.
    ///
    /// # Errors
    ///
    /// Those of [`SelfSigned::sign`](super::SelfSigned::sign).
    pub fn sign<'a, S: Signer + ?Sized>(
        &'a self,
        signer: &'a S,
        key: &'a PrivateKey,
    ) -> impl Future<Output = Result<Certificate, MadeError>> + Send + 'a {
        self.signed(signer, key)
    }

    /// What [`SelfSignedAuthority::sign`] answers, as a future of a type
    /// nobody names, which `sign` promises is `Send`.
    async fn signed<S: Signer + ?Sized>(
        &self,
        signer: &S,
        key: &PrivateKey,
    ) -> Result<Certificate, MadeError> {
        let under = under(self.algorithm, key.kind())?;
        let public = signer.public(key).await.map_err(MadeError::Signing)?;
        let spki = public.to_spki();
        let part = Part {
            subject: &subject(Some(&self.common_name)),
            dates: self.dates,
            extensions: &self.extensions(&spki),
            issuer: None,
        };
        let tbs = part.to_be_signed(&under.identifier, &spki)?;
        under.certificate(signer, key, &tbs).await
    }

    /// The `SEQUENCE` of the extensions of the authority whose key's
    /// `SubjectPublicKeyInfo` is `spki`.
    fn extensions(&self, spki: &[u8]) -> Vec<u8> {
        let length = der::integer(&self.path_length.to_be_bytes());
        let constraints = der::write(Tag::SEQUENCE, &[AN_AUTHORITY, &length]);
        let mut written = vec![
            extension(super::made::BASIC_CONSTRAINTS, true, &constraints),
            extension(super::made::KEY_USAGE, true, SIGNS_CERTIFICATES),
        ];
        if !self.permitted.is_empty() {
            let subtrees: Vec<Vec<u8>> = self
                .permitted
                .iter()
                .map(|name| {
                    let base = der::write(Tag::implicit(2), &[name.as_bytes()]);
                    der::write(Tag::SEQUENCE, &[&base])
                })
                .collect();
            let subtrees: Vec<&[u8]> = subtrees.iter().map(Vec::as_slice).collect();
            let permitted = der::write(Tag::explicit(0), &subtrees);
            let constraints = der::write(Tag::SEQUENCE, &[&permitted]);
            written.push(extension(NAME_CONSTRAINTS, true, &constraints));
        }
        written.push(identified(spki));
        let written: Vec<&[u8]> = written.iter().map(Vec::as_slice).collect();
        der::write(Tag::SEQUENCE, &written)
    }
}
