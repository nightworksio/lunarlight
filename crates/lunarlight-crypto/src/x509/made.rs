//! A certificate made: signed by its own key, for the names and the
//! addresses a server is reached by, written in DER through [`der`] and
//! signed through the [`Signer`] port, as [`SelfSigned`] says.

use std::net::IpAddr;

use lunarlight_idna::host::{Rules, check};
use lunarlight_said::Message;

use super::{Certificate, EPOCH, MOST_CERTIFICATE_BYTES, X509Error};
use crate::algorithm::{Algorithm, Curve, KeyKind};
use crate::der::{self, Reader, Tag};
use crate::error::CryptoError;
use crate::hash::Hash;
use crate::messages;
use crate::port::Signer;
use crate::private::{PrivateKey, SigningKey};
use crate::public::{PublicKey, oid};

/// The first second a certificate's date is written for:
/// `00000101000000Z`, the first a `GeneralizedTime` of four digits holds.
pub const FIRST_SECOND: i64 = -62_167_219_200;

/// The last second a certificate's date is written for: `99991231235959Z`,
/// which RFC 5280 gives a certificate with no end.
pub const LAST_SECOND: i64 = 253_402_300_799;

/// The most characters of a common name (RFC 5280's `ub-common-name`).
pub const MOST_COMMON_NAME: usize = 64;

/// The seconds of a day.
const DAY: i64 = 86_400;

/// How many bytes of the SHA-256 of a key's bits its identifier keeps:
/// RFC 7093's 160 bits, as long as an identifier of RFC 5280's is.
const IDENTIFIER_BYTES: usize = 20;

/// The contents of the object identifiers written here.
const COMMON_NAME: &[u8] = &[0x55, 0x04, 0x03];
pub(super) const BASIC_CONSTRAINTS: &[u8] = &[0x55, 0x1d, 0x13];
pub(super) const KEY_USAGE: &[u8] = &[0x55, 0x1d, 0x0f];
pub(super) const NAME_CONSTRAINTS: &[u8] = &[0x55, 0x1d, 0x1e];
const EXTENDED_KEY_USAGE: &[u8] = &[0x55, 0x1d, 0x25];
const SUBJECT_ALT_NAME: &[u8] = &[0x55, 0x1d, 0x11];
const SUBJECT_KEY_IDENTIFIER: &[u8] = &[0x55, 0x1d, 0x0e];
const AUTHORITY_KEY_IDENTIFIER: &[u8] = &[0x55, 0x1d, 0x23];
const SERVER_AUTH: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01];
const CLIENT_AUTH: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02];
const SHA256_WITH_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];
const SHA384_WITH_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c];
const SHA512_WITH_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d];
const ECDSA_WITH_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
const ECDSA_WITH_SHA384: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03];

/// The key usage of a key that signs: `digitalSignature` alone, a `BIT
/// STRING` of one byte whose seven last bits are unused.
const SIGNS: &[u8] = &[0x03, 0x02, 0x07, 0x80];

/// The key usage of an RSA key: `digitalSignature` and `keyEncipherment`,
/// the five last bits unused.
const SIGNS_AND_ENCIPHERS: &[u8] = &[0x03, 0x02, 0x05, 0xa0];

/// The basic constraints of a certificate that is no authority's: an empty
/// `SEQUENCE`, since DER leaves `cA`'s default of false out.
const NO_AUTHORITY: &[u8] = &[0x30, 0x00];

/// The `BOOLEAN` true that marks an extension critical.
const CRITICAL: &[u8] = &[0x01, 0x01, 0xff];

/// The version, 3, as `[0]` around its `INTEGER` of 2.
const VERSION_3: &[u8] = &[0xa0, 0x03, 0x02, 0x01, 0x02];

/// Why a certificate is not made.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MadeError {
    /// It is made out to no name and no address.
    NoName,
    /// A name is not one a certificate is made out to in DNS.
    Name,
    /// A network is of more bits than its address has, or its address has a
    /// bit set past them.
    Network,
    /// The common name is empty, longer than [`MOST_COMMON_NAME`]
    /// characters, or holds a control character.
    CommonName,
    /// A date is before [`FIRST_SECOND`] or after [`LAST_SECOND`], or the
    /// first is after the last.
    Dates,
    /// The algorithm is not one a certificate is signed under here, or does
    /// not fit the key.
    Algorithm,
    /// The certificate that is to issue it is no authority's, may not sign
    /// certificates, or has no name to issue under.
    NotAnAuthority,
    /// The authority's name constraints are not ones that are read here.
    UnreadableConstraints,
    /// The key an authority signs with is not the one its certificate is
    /// for.
    Unpaired,
    /// It would bear a name the authority may not vouch for.
    OutsideConstraints,
    /// The certificate would not be one [`Certificate::read`] reads: larger
    /// than [`MOST_CERTIFICATE_BYTES`], or of a key that is not read here.
    Unread(X509Error),
    /// The signer refused to work out the key's public half or to sign.
    Signing(CryptoError),
}

impl MadeError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as. A certificate that is not read,
    /// and a signer's refusal, are named as their own errors name them.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NoName => "no_name",
            Self::Name => "name",
            Self::Network => "network",
            Self::CommonName => "common_name",
            Self::Dates => "dates",
            Self::Algorithm => "algorithm",
            Self::NotAnAuthority => "not_an_authority",
            Self::UnreadableConstraints => "unreadable_constraints",
            Self::Unpaired => "unpaired",
            Self::OutsideConstraints => "outside_constraints",
            Self::Unread(error) => error.kind(),
            Self::Signing(error) => error.kind(),
        }
    }
}

impl MadeError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::NoName => messages::made_no_name(),
            Self::Name => messages::made_name(),
            Self::Network => messages::made_network(),
            Self::CommonName => messages::made_common_name(MOST_COMMON_NAME),
            Self::Dates => messages::made_dates(),
            Self::Algorithm => messages::made_algorithm(),
            Self::NotAnAuthority => messages::made_not_an_authority(),
            Self::UnreadableConstraints => messages::made_unreadable_constraints(),
            Self::Unpaired => messages::made_unpaired(),
            Self::OutsideConstraints => messages::made_outside_constraints(),
            Self::Unread(error) => messages::made_unread(error).into_owned(),
            Self::Signing(error) => messages::made_signing(error).into_owned(),
        }
    }
}

lunarlight_said::says!(MadeError);

impl std::error::Error for MadeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unread(error) => Some(error),
            Self::Signing(error) => Some(error),
            _ => None,
        }
    }
}

/// A name a certificate is made out to: a host's name in DNS, or an address.
///
/// A name in DNS is made by [`Named::dns`] alone, so that each one written
/// is a host's name; a text it refuses cannot be put in the variant by hand:
///
/// ```compile_fail,E0603
/// use lunarlight_crypto::x509::Named;
///
/// let named = Named::Dns(String::from("evil\nhost"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Named {
    /// A host's name in DNS, as [`Named::dns`] takes it.
    #[non_exhaustive]
    Dns(String),
    /// An IPv4 or IPv6 address.
    Address(IpAddr),
}

impl Named {
    /// The host's name `name`: at most 253 bytes of labels joined by dots,
    /// each of one to 63 letters, digits and hyphens that neither starts nor
    /// ends with a hyphen, the first of them `*` alone where at least one
    /// label follows it, and the last of them no number. It is kept as it
    /// is written. It is the grammar `lunarlight_idna::host` holds every
    /// host's name to, with a wildcard taken.
    ///
    /// # Errors
    ///
    /// [`MadeError::Name`] where it is not one: a name in another script is
    /// written as its A-labels, a name ends without a dot, and an address is
    /// a [`Named::Address`]: a client matches an address only against an
    /// address a certificate is made out to, so `192.0.2.1` written as a
    /// name in DNS would match no host.
    pub fn dns(name: &str) -> Result<Self, MadeError> {
        if check(name, Rules::new().wildcard()).is_ok() {
            Ok(Self::Dns(name.to_owned()))
        } else {
            Err(MadeError::Name)
        }
    }

    /// The name as a `GeneralName`: `[2]` around a name in DNS, written in
    /// IA5, and `[7]` around an address's four or sixteen bytes.
    fn general(&self) -> Vec<u8> {
        match self {
            Self::Dns(name) => der::write(Tag::implicit(2), &[name.as_bytes()]),
            Self::Address(IpAddr::V4(address)) => {
                der::write(Tag::implicit(7), &[&address.octets()])
            }
            Self::Address(IpAddr::V6(address)) => {
                der::write(Tag::implicit(7), &[&address.octets()])
            }
        }
    }
}

impl From<IpAddr> for Named {
    fn from(address: IpAddr) -> Self {
        Self::Address(address)
    }
}

/// A purpose a certificate's key is for, which its extended key usage
/// names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Purpose {
    /// A server that presents it: `id-kp-serverAuth`.
    Server,
    /// A client that presents it: `id-kp-clientAuth`.
    Client,
}

/// Which purposes a certificate names, each once whatever a caller lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Purposes {
    server: bool,
    client: bool,
}

impl Purposes {
    /// Those of `purposes`.
    pub(super) fn of(purposes: &[Purpose]) -> Self {
        Self {
            server: purposes.contains(&Purpose::Server),
            client: purposes.contains(&Purpose::Client),
        }
    }

    /// The extended key usage that names them, and nothing where there are
    /// none.
    pub(super) fn extension(self) -> Option<Vec<u8>> {
        let purposes: Vec<Vec<u8>> = [(self.server, SERVER_AUTH), (self.client, CLIENT_AUTH)]
            .into_iter()
            .filter(|(named, _)| *named)
            .map(|(_, purpose)| oid(purpose))
            .collect();
        let purposes: Vec<&[u8]> = purposes.iter().map(Vec::as_slice).collect();
        let named = !purposes.is_empty();
        named.then(|| {
            extension(
                EXTENDED_KEY_USAGE,
                false,
                &der::write(Tag::SEQUENCE, &purposes),
            )
        })
    }
}

/// A certificate to be made, signed by its own key: the names and addresses
/// it is made out to, its common name, the dates it holds between, the
/// purposes of its key and the algorithm it is signed under.
///
/// What is written is fixed by what is asked, so every implementation
/// writes the same bytes for the same key, names and dates:
///
/// - version 3, and a serial number of 20 bytes taken from the SHA-256 of
///   the key's `SubjectPublicKeyInfo`, the subject's name, the validity and
///   the extensions, as DER one after the other, its first bit cleared so
///   that it is positive and its second set so that it is written in all
///   20 bytes and is never zero. Two certificates that differ in anything
///   but the serial differ in it too, as a reader that sees one issuer's
///   serial twice refuses the second.
/// - the issuer and the subject the same name: the common name the caller
///   gives, or the first name in DNS among the names that fits in the 64
///   characters RFC 5280 gives a common name, as a `UTF8String`; and where
///   there is neither, an empty name, with the names marked critical, as
///   RFC 5280 has a certificate of an empty subject mark them.
/// - the dates as `UTCTime` from 1950 to 2049 and `GeneralizedTime`
///   otherwise, as RFC 5280 has them written. By default from the Unix
///   epoch to `99991231235959Z`, the date RFC 5280 gives a certificate with
///   no end: nothing renews a certificate that is pinned, and replacing it
///   is every party that pinned it refusing the server until it pins the new
///   one, which is a choice to make and not a date to miss.
/// - the extensions, in this order: basic constraints, critical, that it is
///   no authority, since a reader that is handed an authority's certificate
///   as a server's refuses it; key usage, critical, a digital signature and,
///   for an RSA key, a key's encipherment, which TLS 1.2 exchanges a key
///   with; the extended key usage, the purposes the caller names, a
///   server's by default, and none where it names none; the names, each a
///   `dNSName` or an `iPAddress` of four or sixteen bytes, in the caller's
///   order; and the key's identifier, the first 20 bytes of the SHA-256 of
///   its `BIT STRING`'s bytes, as RFC 7093's first method derives one: an
///   identifier only tells one key from another, and taken this way it is
///   as long as RFC 5280's SHA-1 one without a hash that is broken.
/// - the signature under the algorithm the key signs with: RSASSA-PKCS1-v1_5
///   over SHA-256 for an RSA key, ECDSA over the curve's own hash, and
///   Ed25519, or another the caller names that fits the key among those a
///   certificate is signed under here. An ECDSA signature is written as
///   the DER X.509 takes.
///
/// A name in DNS is written as it is given, in the letters, digits and
/// hyphens of a host's name, with a wildcard as its first label alone; a
/// name in another script is written by the caller as its A-labels.
///
/// An [`Authority`](super::Authority) the caller holds issues the same
/// certificate, but for the parts that say who signed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfSigned {
    names: Vec<Named>,
    common_name: Option<String>,
    dates: Dates,
    purposes: Purposes,
    algorithm: Option<Algorithm>,
}

impl SelfSigned {
    /// A certificate made out to `names`, in their order, for a server,
    /// holding from the Unix epoch to [`LAST_SECOND`].
    ///
    /// # Errors
    ///
    /// [`MadeError::NoName`] where `names` is empty.
    pub fn new(names: impl IntoIterator<Item = Named>) -> Result<Self, MadeError> {
        let names: Vec<Named> = names.into_iter().collect();
        if names.is_empty() {
            return Err(MadeError::NoName);
        }
        Ok(Self {
            names,
            common_name: None,
            dates: Dates::new(0, LAST_SECOND)?,
            purposes: Purposes::of(&[Purpose::Server]),
            algorithm: None,
        })
    }

    /// The same certificate, of the common name `name`.
    ///
    /// # Errors
    ///
    /// [`MadeError::CommonName`] where it is empty, longer than
    /// [`MOST_COMMON_NAME`] characters, or holds a control character.
    pub fn with_common_name(mut self, name: &str) -> Result<Self, MadeError> {
        self.common_name = Some(common_name(name)?);
        Ok(self)
    }

    /// The same certificate, holding from the second `not_before` to the
    /// second `not_after`, both included, each in seconds since the Unix
    /// epoch, as [`Certificate::not_before`] and [`Certificate::not_after`]
    /// read them back.
    ///
    /// # Errors
    ///
    /// [`MadeError::Dates`] where either is before [`FIRST_SECOND`] or after
    /// [`LAST_SECOND`], or the first is after the last.
    pub fn holding(mut self, not_before: i64, not_after: i64) -> Result<Self, MadeError> {
        self.dates = Dates::new(not_before, not_after)?;
        Ok(self)
    }

    /// The same certificate, its key for `purposes`, and for no purpose
    /// named where they are none, which leaves its extended key usage out.
    #[must_use]
    pub fn for_purposes(mut self, purposes: &[Purpose]) -> Self {
        self.purposes = Purposes::of(purposes);
        self
    }

    /// The same certificate, signed under `algorithm`, which must fit the
    /// key it is signed with and be one a certificate is signed under here:
    /// RSASSA-PKCS1-v1_5 over SHA-256, SHA-384 or SHA-512, ECDSA over
    /// either hash, or Ed25519.
    #[must_use]
    pub const fn signed_under(mut self, algorithm: Algorithm) -> Self {
        self.algorithm = Some(algorithm);
        self
    }

    /// The certificate, signed by `signer` with `key`, which it is made for:
    /// its public half is the one `signer` works out.
    ///
    /// # Errors
    ///
    /// [`MadeError::Algorithm`] where the algorithm does not fit the key or
    /// is not one a certificate is signed under here,
    /// [`MadeError::Signing`] where `signer` refuses the key, and
    /// [`MadeError::Unread`] where the certificate would be larger than one
    /// is read. The signed part alone is held to that size before `signer`
    /// is asked to sign it, so a signed part that fits can still make a
    /// certificate the signature and its algorithm take past the size,
    /// which is then refused as it is read.
    pub fn sign<'a, S: Signer + ?Sized>(
        &'a self,
        signer: &'a S,
        key: &'a PrivateKey,
    ) -> impl Future<Output = Result<Certificate, MadeError>> + Send + 'a {
        self.signed(signer, key)
    }

    /// What [`SelfSigned::sign`] answers, as a future of a type nobody
    /// names, which `sign` promises is `Send`.
    async fn signed<S: Signer + ?Sized>(
        &self,
        signer: &S,
        key: &PrivateKey,
    ) -> Result<Certificate, MadeError> {
        let under = self.under(key.kind())?;
        let public = signer.public(key).await.map_err(MadeError::Signing)?;
        let tbs = self.to_be_signed(&under.identifier, &public, None)?;
        under.certificate(signer, key, &tbs).await
    }

    /// The algorithm a key of the kind `kind` signs it under.
    pub(super) fn under(&self, kind: KeyKind) -> Result<Under, MadeError> {
        under(self.algorithm, kind)
    }

    /// The common name it is given, or the first name in DNS that fits one.
    fn common(&self) -> Option<&str> {
        self.common_name.as_deref().or_else(|| {
            self.names.iter().find_map(|name| match name {
                Named::Dns(name) if name.chars().count() <= MOST_COMMON_NAME => Some(name.as_str()),
                _ => None,
            })
        })
    }

    /// The name of its subject, as DER.
    pub(super) fn subject(&self) -> Vec<u8> {
        subject(self.common())
    }

    /// The names it is made out to, as the `GeneralNames` its extension
    /// holds.
    pub(super) fn general_names(&self) -> Vec<u8> {
        let names: Vec<Vec<u8>> = self.names.iter().map(Named::general).collect();
        let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
        der::write(Tag::SEQUENCE, &names)
    }

    /// The signed part of the certificate of `key`, under the algorithm
    /// `identifier` names, issued by `issuer`, or by the key itself where
    /// there is none.
    pub(super) fn to_be_signed(
        &self,
        identifier: &[u8],
        key: &PublicKey,
        issuer: Option<&Issuer<'_>>,
    ) -> Result<Vec<u8>, MadeError> {
        let spki = key.to_spki();
        let part = Part {
            subject: &self.subject(),
            dates: self.dates,
            extensions: &self.extensions(key, &spki, issuer),
            issuer: issuer.map(|issuer| issuer.name),
        };
        part.to_be_signed(identifier, &spki)
    }

    /// The `SEQUENCE` of the extensions of a certificate of `key`, whose
    /// `SubjectPublicKeyInfo` is `spki`, its names marked critical where its
    /// subject is empty, and the key of `issuer` named last where there is
    /// one.
    fn extensions(&self, key: &PublicKey, spki: &[u8], issuer: Option<&Issuer<'_>>) -> Vec<u8> {
        let usage = if key.kind() == KeyKind::Rsa {
            SIGNS_AND_ENCIPHERS
        } else {
            SIGNS
        };
        let mut written = vec![
            extension(BASIC_CONSTRAINTS, true, NO_AUTHORITY),
            extension(KEY_USAGE, true, usage),
        ];
        written.extend(self.purposes.extension());
        written.push(extension(
            SUBJECT_ALT_NAME,
            self.common().is_none(),
            &self.general_names(),
        ));
        written.push(identified(spki));
        if let Some(issuer) = issuer {
            let named = der::write(Tag::implicit(0), &[&issuer.identifier]);
            written.push(extension(
                AUTHORITY_KEY_IDENTIFIER,
                false,
                &der::write(Tag::SEQUENCE, &[&named]),
            ));
        }
        let written: Vec<&[u8]> = written.iter().map(Vec::as_slice).collect();
        der::write(Tag::SEQUENCE, &written)
    }
}

/// The seconds a certificate holds between, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Dates {
    not_before: i64,
    not_after: i64,
}

impl Dates {
    /// From the second `not_before` to the second `not_after`:
    /// [`MadeError::Dates`] where either is not one a date is written for,
    /// or the first is after the last.
    pub(super) fn new(not_before: i64, not_after: i64) -> Result<Self, MadeError> {
        let written = FIRST_SECOND..=LAST_SECOND;
        if !written.contains(&not_before) || !written.contains(&not_after) || not_before > not_after
        {
            return Err(MadeError::Dates);
        }
        Ok(Self {
            not_before,
            not_after,
        })
    }

    /// The validity they are written as, as DER.
    fn validity(self) -> Result<Vec<u8>, MadeError> {
        let not_before = moment(self.not_before).ok_or(MadeError::Dates)?;
        let not_after = moment(self.not_after).ok_or(MadeError::Dates)?;
        Ok(der::write(Tag::SEQUENCE, &[&not_before, &not_after]))
    }
}

/// What a certificate says beside its key, each but the dates as DER: its
/// subject, its extensions, and the name it is issued under where that is
/// not its own.
pub(super) struct Part<'a> {
    pub(super) subject: &'a [u8],
    pub(super) dates: Dates,
    pub(super) extensions: &'a [u8],
    pub(super) issuer: Option<&'a [u8]>,
}

impl Part<'_> {
    /// The signed part of the certificate of the key whose
    /// `SubjectPublicKeyInfo` is `spki`, under the algorithm `identifier`
    /// names.
    pub(super) fn to_be_signed(
        &self,
        identifier: &[u8],
        spki: &[u8],
    ) -> Result<Vec<u8>, MadeError> {
        let validity = self.dates.validity()?;
        let digest =
            Hash::Sha256.digest(&[spki, self.subject, &validity, self.extensions].concat());
        let mut serial = digest.get(..20).unwrap_or_default().to_vec();
        if let Some(first) = serial.first_mut() {
            *first = (*first & 0x7f) | 0x40;
        }
        Ok(der::write(
            Tag::SEQUENCE,
            &[
                VERSION_3,
                &der::write(Tag::INTEGER, &[&serial]),
                identifier,
                self.issuer.unwrap_or(self.subject),
                &validity,
                self.subject,
                spki,
                &der::write(Tag::explicit(3), &[self.extensions]),
            ],
        ))
    }
}

/// `name` as a common name: [`MadeError::CommonName`] where it is empty,
/// longer than [`MOST_COMMON_NAME`] characters, or holds a control
/// character.
pub(super) fn common_name(name: &str) -> Result<String, MadeError> {
    let count = name.chars().count();
    if count == 0 || count > MOST_COMMON_NAME || name.chars().any(char::is_control) {
        return Err(MadeError::CommonName);
    }
    Ok(name.to_owned())
}

/// The name of the common name `common` alone, as DER, or an empty one.
pub(super) fn subject(common: Option<&str>) -> Vec<u8> {
    match common {
        Some(name) => {
            let pair = der::write(
                Tag::SEQUENCE,
                &[
                    &oid(COMMON_NAME),
                    &der::write(Tag::UTF8_STRING, &[name.as_bytes()]),
                ],
            );
            der::write(Tag::SEQUENCE, &[&der::write(Tag::SET, &[&pair])])
        }
        None => der::write(Tag::SEQUENCE, &[]),
    }
}

/// The algorithm a key of the kind `kind` signs a certificate under:
/// `asked`, where the caller names one, and [`MadeError::Algorithm`] where
/// it does not fit the key or is not one a certificate is signed under here.
pub(super) fn under(asked: Option<Algorithm>, kind: KeyKind) -> Result<Under, MadeError> {
    let algorithm = asked.unwrap_or(match kind {
        KeyKind::Ec(Curve::P384) => Algorithm::EcdsaP384Sha384,
        KeyKind::Ec(_) => Algorithm::EcdsaP256Sha256,
        KeyKind::Ed25519 => Algorithm::Ed25519,
        _ => Algorithm::RsaPkcs1Sha256,
    });
    let identifier = identifier(algorithm)
        .filter(|_| algorithm.fits(kind))
        .ok_or(MadeError::Algorithm)?;
    Ok(Under {
        algorithm,
        identifier,
    })
}

/// Who issues a certificate, where that is not its own key: the name it
/// issues under, as DER, and the identifier of its key.
pub(super) struct Issuer<'a> {
    pub(super) name: &'a [u8],
    pub(super) identifier: Vec<u8>,
}

/// What a certificate is signed under: the algorithm, and the
/// `AlgorithmIdentifier` that names it.
pub(super) struct Under {
    algorithm: Algorithm,
    pub(super) identifier: Vec<u8>,
}

impl Under {
    /// The certificate whose signed part is `tbs`, signed by `signer` with
    /// `key`, read back.
    pub(super) async fn certificate<S: Signer + ?Sized>(
        &self,
        signer: &S,
        key: &PrivateKey,
        tbs: &[u8],
    ) -> Result<Certificate, MadeError> {
        // The certificate wraps the signed part with its algorithm and its
        // signature, so a signed part of the most bytes alone is too large.
        if tbs.len() >= MOST_CERTIFICATE_BYTES {
            return Err(MadeError::Unread(X509Error::TooLarge));
        }
        let signature = signer
            .sign(self.algorithm, SigningKey::Private(key), tbs)
            .await
            .map_err(MadeError::Signing)?;
        // X.509 writes an ECDSA signature as DER, and the ports make `r`
        // and `s` at the length of the curve.
        let signature = match key.kind() {
            KeyKind::Ec(curve) => curve.signature_to_der(&signature),
            _ => Some(signature),
        };
        let signature = signature.ok_or_else(|| {
            MadeError::Signing(CryptoError::Refused {
                name: key.name().map(str::to_owned),
            })
        })?;
        let bits = der::write(Tag::BIT_STRING, &[&[0], &signature]);
        let written = der::write(Tag::SEQUENCE, &[tbs, &self.identifier, &bits]);
        Certificate::read(&written).map_err(MadeError::Unread)
    }
}

/// The `AlgorithmIdentifier` a certificate signed under `algorithm` names,
/// where it is one a certificate is signed under here: RSA's with a `NULL`
/// parameter, as RFC 4055 writes it, and ECDSA's and Ed25519's with none.
fn identifier(algorithm: Algorithm) -> Option<Vec<u8>> {
    let (named, null): (&[u8], bool) = match algorithm {
        Algorithm::RsaPkcs1Sha256 => (SHA256_WITH_RSA, true),
        Algorithm::RsaPkcs1Sha384 => (SHA384_WITH_RSA, true),
        Algorithm::RsaPkcs1Sha512 => (SHA512_WITH_RSA, true),
        Algorithm::EcdsaP256Sha256 | Algorithm::EcdsaP384Sha256 => (ECDSA_WITH_SHA256, false),
        Algorithm::EcdsaP256Sha384 | Algorithm::EcdsaP384Sha384 => (ECDSA_WITH_SHA384, false),
        Algorithm::Ed25519 => (der::ED25519, false),
        _ => return None,
    };
    let parameters: &[u8] = if null { &der::NULL_ELEMENT } else { &[] };
    Some(der::write(Tag::SEQUENCE, &[&oid(named), parameters]))
}

/// The extension that identifies the key whose `SubjectPublicKeyInfo` is
/// `spki`.
pub(super) fn identified(spki: &[u8]) -> Vec<u8> {
    let identifier = der::write(Tag::OCTET_STRING, &[&key_identifier(spki)]);
    extension(SUBJECT_KEY_IDENTIFIER, false, &identifier)
}

/// One extension of the type whose object identifier's content is `named`,
/// marked critical where `critical` says so, whose value is `value`.
pub(super) fn extension(named: &[u8], critical: bool, value: &[u8]) -> Vec<u8> {
    let critical: &[u8] = if critical { CRITICAL } else { &[] };
    der::write(
        Tag::SEQUENCE,
        &[
            &oid(named),
            critical,
            &der::write(Tag::OCTET_STRING, &[value]),
        ],
    )
}

/// The identifier of the key whose `SubjectPublicKeyInfo` is `spki`, as RFC
/// 7093's first method derives one.
pub(super) fn key_identifier(spki: &[u8]) -> Vec<u8> {
    let mut identifier = Hash::Sha256.digest(subject_key(spki).unwrap_or_default());
    identifier.truncate(IDENTIFIER_BYTES);
    identifier
}

/// The bytes of the `BIT STRING` of the `SubjectPublicKeyInfo` `spki`.
fn subject_key(spki: &[u8]) -> Option<&[u8]> {
    let mut info = Reader::new(der::whole(spki, Tag::SEQUENCE)?);
    info.element(Tag::SEQUENCE)?;
    info.element(Tag::BIT_STRING).and_then(der::bits)
}

/// The second `seconds` since the Unix epoch, as RFC 5280 has a certificate
/// write it: a `UTCTime` of `YYMMDDHHMMSSZ` from 1950 to 2049, and a
/// `GeneralizedTime` of `YYYYMMDDHHMMSSZ` otherwise. Nothing past the years
/// a date of four digits holds.
fn moment(seconds: i64) -> Option<Vec<u8>> {
    let days = seconds.checked_div_euclid(DAY)?;
    let within = seconds.checked_rem_euclid(DAY)?;
    let date = EPOCH
        .checked_add(jiff::Span::new().try_days(days).ok()?)
        .ok()?;
    let (hour, minute, second) = (
        within.checked_div(3600)?,
        within.checked_rem(3600)?.checked_div(60)?,
        within.checked_rem(60)?,
    );
    let (month, day) = (date.month(), date.day());
    let year = date.year();
    if !(0..=9999).contains(&year) {
        return None;
    }
    let (tag, text) = if (1950..2050).contains(&year) {
        let year = year.checked_rem(100)?;
        (
            Tag::UTC_TIME,
            format!("{year:02}{month:02}{day:02}{hour:02}{minute:02}{second:02}Z"),
        )
    } else {
        (
            Tag::GENERALIZED_TIME,
            format!("{year:04}{month:02}{day:02}{hour:02}{minute:02}{second:02}Z"),
        )
    };
    Some(der::write(tag, &[text.as_bytes()]))
}

#[cfg(test)]
mod tests;
