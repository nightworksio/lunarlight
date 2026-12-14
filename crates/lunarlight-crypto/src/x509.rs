//! X.509 certificates (RFC 5280), read within bounds, and a chain of them
//! checked to roots the caller gives, its signatures through the
//! [`Verifier`](crate::Verifier) port.
//!
//! A certificate is read whole, in DER's one spelling, through [`der`]:
//! version 1 or 3, a serial number of at most 20 bytes, the algorithm it
//! is signed under named the same inside the signed part as outside it,
//! the issuer and the subject, the dates it holds between, its key, which
//! must be one [`PublicKey`] reads, and in version 3 its extensions, no one
//! of them twice. The basic constraints, the key usage and the extended
//! key usage are read as they are read, so a certificate that writes one
//! of them wrongly is refused whether it marks it critical or not.
//!
//! Two things RFC 5280 has an authority never write are read all the
//! same, as [`Reading`] says, since real authenticators' certificates
//! write them: a negative serial number, which section 4.1.2.2 asks a
//! reader to handle gracefully, and ECDSA named with a `NULL` parameter,
//! which RFC 5758 has a writer leave out. A caller that wants neither
//! reads [`Reading::Strict`]ly. A basic constraint's default written out
//! is refused however a certificate is read: DER leaves a default out,
//! and a reader that took it would take two spellings of one certificate.
//!
//! A certificate signed under an algorithm not named in [`ACCEPTED`] or
//! RSA over SHA-1, RSASSA-PSS among them, is read, and signs nothing a
//! chain is checked with: no authenticator or root checked here signs
//! under RSASSA-PSS, and it is checked once one does.
//!
//! A chain is checked as [`Check`] says, and refused by the first rule it
//! breaks, in one order, so that every implementation names the same one:
//!
//! 1. It holds at least one certificate, the key's own first, and at most
//!    [`MOST_CHAIN`].
//! 2. No certificate marks critical an extension that is not understood
//!    here. Name, policy and any-policy constraints are read by no one
//!    here, so a certificate that marks one critical is refused rather
//!    than read as though it were met.
//! 3. Each certificate holds at the moment of checking, but the key's own
//!    where the caller sets its dates aside: a phone writes the dates of
//!    its key's certificate, and no authority vouched for them.
//! 4. Each certificate is issued by the next, under its name; that one is
//!    an authority by its basic constraints, may sign certificates where it
//!    says what it may do, and holds to the length of path it allows; and
//!    it signed the one below under an algorithm the caller accepts.
//! 5. The last is signed, under its issuer's name, by one of the roots,
//!    whether it is a certificate the root issued or an issue of the root
//!    itself. The key's own certificate is never its own anchor: one that
//!    has a root's name and key is that root, and vouches for no key.
//!
//! The roots are held to no dates. A root is a trust anchor the caller
//! chose, a name and a key, and not a certificate the chain relies on for
//! its validity (RFC 5280, section 6.1.1, takes the anchor's name and key
//! alone), so one past its own dates still anchors a chain.
//!
//! Nothing here asks anybody anything: no revocation list is fetched, and
//! the roots are the caller's.
//!
//! A certificate is made here too: [`SelfSigned`], signed through the
//! [`Signer`](crate::Signer) port by its own key, for the names and the
//! addresses a server is reached by, written byte by byte as its own
//! documentation says, and read back as every certificate here is read.
//! No public authority signs a name that only a private network or a
//! deployment of one's own is reached under, so whoever connects pins the
//! certificate rather than trusting a root, and a browser warns about it.
//! A party pins it by the SHA-256 of its DER,
//! [`Digest::of`](crate::Digest::of) its [`Certificate::der`]: not by that
//! of its key, which is as long and a different value, and which would
//! survive a replacement nobody was told about.

use std::fmt;

use jiff::Timestamp;
use jiff::civil::{Date, Time};

use crate::algorithm::{Algorithm, Curve, KeyKind};
use crate::der::{self, Reader, Tag};
use crate::public::PublicKey;

mod chain;
mod made;

pub use chain::{ACCEPTED, Check};
pub use made::{
    FIRST_SECOND, LAST_SECOND, MOST_COMMON_NAME, MadeError, Named, Purpose, SelfSigned,
};

/// The most bytes a certificate is read from: room for one that carries
/// the longest ML-DSA key and is signed by another, near 7.5 KiB, twice.
pub const MOST_CERTIFICATE_BYTES: usize = 16 * 1024;

/// The most certificates a chain holds, a root at its end included.
pub const MOST_CHAIN: usize = 10;

/// The most extensions a certificate carries, and the most attributes a
/// name holds.
pub const MOST_PARTS: usize = 64;

/// The most bytes of a serial number (RFC 5280, section 4.1.2.2).
const MOST_SERIAL_BYTES: usize = 20;

/// The first day of the Unix epoch, which a certificate's dates count from.
const EPOCH: Date = jiff::civil::date(1970, 1, 1);

/// The extensions read here, by their object identifiers.
const BASIC_CONSTRAINTS: &str = "2.5.29.19";
const KEY_USAGE: &str = "2.5.29.15";
const EXTENDED_KEY_USAGE: &str = "2.5.29.37";

/// The extensions a certificate may mark critical: those read here, the
/// subject's other names, which a format that reads them holds a
/// certificate to, the policies, which nothing is asked of, and the
/// identifiers of the keys, which only help find an issuer.
const UNDERSTOOD: [&str; 7] = [
    BASIC_CONSTRAINTS,
    KEY_USAGE,
    EXTENDED_KEY_USAGE,
    "2.5.29.17",
    "2.5.29.32",
    "2.5.29.14",
    "2.5.29.35",
];

/// The bit of a key usage that lets a key sign certificates.
const KEY_CERT_SIGN: u8 = 0x04;

/// How a certificate is read.
///
/// Leniently by default, as RFC 5280 asks of a reader: a certificate from
/// an authenticator is the authenticator's to write, and some write a
/// negative serial number or name ECDSA with a `NULL` parameter, neither
/// of which changes what the certificate says. A caller that holds the
/// certificates it reads to what an authority may write reads strictly,
/// and each of the two is refused for its own reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Reading {
    /// As RFC 5280 has an authority write a certificate, and a negative
    /// serial number and ECDSA named with a `NULL` parameter too.
    #[default]
    Lenient,
    /// As RFC 5280 has an authority write a certificate, and nothing
    /// else: a negative serial number is [`X509Error::NegativeSerial`],
    /// and ECDSA named with a `NULL` parameter is
    /// [`X509Error::NullParameters`].
    Strict,
}

/// Why a certificate is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum X509Error {
    /// It is longer than [`MOST_CERTIFICATE_BYTES`], or carries more than
    /// [`MOST_PARTS`] extensions or attributes of a name.
    TooLarge,
    /// It is not one certificate in DER with nothing after it: a part is
    /// missing, of another type or not in DER's one spelling, a version
    /// other than 1 or 3, a serial number that is zero or longer than 20
    /// bytes, an algorithm named one way outside and another inside,
    /// a date that is no date, an extension twice, or one read here that is
    /// not written as RFC 5280 writes it.
    Malformed,
    /// Its key is not one [`PublicKey`] reads.
    UnreadableKey,
    /// Read strictly, its serial number is negative, which RFC 5280 has an
    /// authority never write.
    NegativeSerial,
    /// Read strictly, it names ECDSA with a `NULL` parameter, which RFC
    /// 5758 has a writer leave out.
    NullParameters,
}

impl X509Error {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::Malformed => "malformed",
            Self::UnreadableKey => "unreadable_key",
            Self::NegativeSerial => "negative_serial",
            Self::NullParameters => "null_parameters",
        }
    }
}

impl fmt::Display for X509Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "the certificate is larger than a certificate is read from",
            Self::Malformed => "the bytes are not one X.509 certificate in DER",
            Self::UnreadableKey => "the certificate's key is not one that is read here",
            Self::NegativeSerial => {
                "the certificate's serial number is negative, which a strict reading refuses"
            }
            Self::NullParameters => {
                "the certificate names ECDSA with a NULL parameter, which a strict reading refuses"
            }
        })
    }
}

impl std::error::Error for X509Error {}

/// Why a chain does not vouch for its key, by the first rule it breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChainError {
    /// It holds no certificate.
    Empty,
    /// It holds more than [`MOST_CHAIN`] certificates.
    TooLong,
    /// A certificate marks critical an extension that is not understood.
    CriticalExtension,
    /// A certificate does not hold at the moment of checking.
    OutOfDate,
    /// A certificate is not issued under the name of the next one.
    Unlinked,
    /// A certificate that signed another is not an authority, or may not
    /// sign certificates.
    NotAnAuthority,
    /// An authority signed below more authorities than its path allows.
    PathTooLong,
    /// A certificate is signed under an algorithm that is not accepted, or
    /// that does not fit its issuer's key.
    UnacceptedAlgorithm,
    /// A certificate's signature is not its issuer's.
    Unsigned,
    /// The last certificate is signed by none of the roots.
    NoRoot,
}

impl ChainError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::CriticalExtension => "critical_extension",
            Self::OutOfDate => "out_of_date",
            Self::Unlinked => "unlinked",
            Self::NotAnAuthority => "not_an_authority",
            Self::PathTooLong => "path_too_long",
            Self::UnacceptedAlgorithm => "unaccepted_algorithm",
            Self::Unsigned => "unsigned",
            Self::NoRoot => "no_root",
        }
    }
}

impl fmt::Display for ChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "the chain holds no certificate",
            Self::TooLong => "the chain holds more certificates than a chain is read with",
            Self::CriticalExtension => {
                "a certificate of the chain marks critical an extension that is not understood"
            }
            Self::OutOfDate => "a certificate of the chain does not hold at this moment",
            Self::Unlinked => "a certificate of the chain is not issued by the next one",
            Self::NotAnAuthority => {
                "a certificate of the chain signed another without being an authority that may"
            }
            Self::PathTooLong => {
                "an authority of the chain signed below more authorities than it allows"
            }
            Self::UnacceptedAlgorithm => {
                "a certificate of the chain is signed under an algorithm that is not accepted"
            }
            Self::Unsigned => "a certificate of the chain is not signed by its issuer",
            Self::NoRoot => "the chain does not end in a certificate one of the roots signed",
        })
    }
}

impl std::error::Error for ChainError {}

/// What a certificate's signature algorithm names: the scheme and its
/// hash, which with the issuer's key is an [`Algorithm`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signed {
    RsaSha1,
    RsaSha256,
    RsaSha384,
    RsaSha512,
    EcdsaSha256,
    EcdsaSha384,
    Ed25519,
    MlDsa44,
    MlDsa65,
    MlDsa87,
    /// An algorithm not read here, such as RSASSA-PSS, whose parameters
    /// say which hash; a certificate signed under one is read, and signs
    /// nothing a chain is checked with.
    Other,
}

impl Signed {
    /// The algorithm an `AlgorithmIdentifier` whose content is `content`
    /// names, read as `reading` says. An RSA algorithm takes a `NULL` or no
    /// parameters, as RFC 4055 lets a writer write either; ECDSA takes none
    /// and, read leniently, a `NULL`, which RFC 5758 has a writer leave out
    /// and some authenticators write; every other takes none.
    fn of(content: &[u8], reading: Reading) -> Result<Self, X509Error> {
        let mut reader = Reader::new(content);
        let named = reader.element(Tag::OID).and_then(dotted);
        let named = named.ok_or(X509Error::Malformed)?;
        let signed = match named.as_str() {
            "1.2.840.113549.1.1.5" => Self::RsaSha1,
            "1.2.840.113549.1.1.11" => Self::RsaSha256,
            "1.2.840.113549.1.1.12" => Self::RsaSha384,
            "1.2.840.113549.1.1.13" => Self::RsaSha512,
            "1.2.840.10045.4.3.2" => Self::EcdsaSha256,
            "1.2.840.10045.4.3.3" => Self::EcdsaSha384,
            "1.3.101.112" => Self::Ed25519,
            "2.16.840.1.101.3.4.3.17" => Self::MlDsa44,
            "2.16.840.1.101.3.4.3.18" => Self::MlDsa65,
            "2.16.840.1.101.3.4.3.19" => Self::MlDsa87,
            _ => return Ok(Self::Other),
        };
        let rsa = matches!(
            signed,
            Self::RsaSha1 | Self::RsaSha256 | Self::RsaSha384 | Self::RsaSha512
        );
        let ecdsa = matches!(signed, Self::EcdsaSha256 | Self::EcdsaSha384);
        let null = if rsa || ecdsa {
            reader.optional(Tag::NULL)
        } else {
            None
        };
        if null.is_some_and(|null| !null.is_empty()) {
            return Err(X509Error::Malformed);
        }
        reader.end().ok_or(X509Error::Malformed)?;
        // The shape is asked first, so that a parameter that is no `NULL`
        // is malformed however a certificate is read.
        if ecdsa && null.is_some() && reading == Reading::Strict {
            return Err(X509Error::NullParameters);
        }
        Ok(signed)
    }

    /// The algorithm a key of the kind `key` signs under this name, where
    /// it is one: ECDSA is named by its hash alone, and the curve is the
    /// key's.
    const fn algorithm(self, key: KeyKind) -> Option<Algorithm> {
        Some(match (self, key) {
            (Self::RsaSha1, KeyKind::Rsa) => Algorithm::RsaPkcs1Sha1,
            (Self::RsaSha256, KeyKind::Rsa) => Algorithm::RsaPkcs1Sha256,
            (Self::RsaSha384, KeyKind::Rsa) => Algorithm::RsaPkcs1Sha384,
            (Self::RsaSha512, KeyKind::Rsa) => Algorithm::RsaPkcs1Sha512,
            (Self::EcdsaSha256, KeyKind::Ec(Curve::P256)) => Algorithm::EcdsaP256Sha256,
            (Self::EcdsaSha384, KeyKind::Ec(Curve::P256)) => Algorithm::EcdsaP256Sha384,
            (Self::EcdsaSha256, KeyKind::Ec(Curve::P384)) => Algorithm::EcdsaP384Sha256,
            (Self::EcdsaSha384, KeyKind::Ec(Curve::P384)) => Algorithm::EcdsaP384Sha384,
            (Self::Ed25519, KeyKind::Ed25519) => Algorithm::Ed25519,
            (Self::MlDsa44, KeyKind::MlDsa44) => Algorithm::MlDsa44,
            (Self::MlDsa65, KeyKind::MlDsa65) => Algorithm::MlDsa65,
            (Self::MlDsa87, KeyKind::MlDsa87) => Algorithm::MlDsa87,
            _ => return None,
        })
    }
}

/// A name, an issuer's or a subject's: the bytes it is written as, which
/// one name is matched to another by, and the attributes it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    der: Vec<u8>,
    attributes: Vec<Attribute>,
}

impl Name {
    /// The name as it is written, a `SEQUENCE` of sets of attributes.
    #[must_use]
    pub fn der(&self) -> &[u8] {
        &self.der
    }

    /// Every attribute of the name, in the order it is written.
    #[must_use]
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// The text of the first attribute of the type `oid`, where it is text.
    #[must_use]
    pub fn text(&self, oid: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|attribute| attribute.oid == oid)
            .and_then(Attribute::text)
    }

    /// Whether the name holds no attribute.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.attributes.is_empty()
    }

    /// The name whose `SEQUENCE` has the content `content`, and the whole
    /// encoding `der`.
    fn read(der: &[u8], content: &[u8]) -> Option<Self> {
        let mut attributes = Vec::new();
        let mut names = Reader::new(content);
        while !names.is_empty() {
            let mut set = Reader::new(names.element(Tag::SET)?);
            // A relative name holds at least one attribute.
            if set.is_empty() {
                return None;
            }
            while !set.is_empty() {
                let mut pair = Reader::new(set.element(Tag::SEQUENCE)?);
                let oid = dotted(pair.element(Tag::OID)?)?;
                let value = pair.any()?;
                pair.end()?;
                attributes.push(Attribute {
                    oid,
                    tag: value.tag(),
                    value: value.content().to_vec(),
                });
            }
        }
        Some(Self {
            der: der.to_vec(),
            attributes,
        })
    }
}

/// One attribute of a name: its type and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    oid: String,
    tag: Tag,
    value: Vec<u8>,
}

impl Attribute {
    /// The attribute's type, as dotted decimal, `2.5.4.3` for a common name.
    #[must_use]
    pub fn oid(&self) -> &str {
        &self.oid
    }

    /// The tag the value is written under.
    #[must_use]
    pub const fn tag(&self) -> Tag {
        self.tag
    }

    /// The value's content, as it is written.
    #[must_use]
    pub fn value(&self) -> &[u8] {
        &self.value
    }

    /// The value as text, where it is a `UTF8String`, a `PrintableString` or
    /// an `IA5String` that holds text.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        [Tag::UTF8_STRING, Tag::PRINTABLE_STRING, Tag::IA5_STRING]
            .contains(&self.tag)
            .then(|| std::str::from_utf8(&self.value).ok())
            .flatten()
    }
}

/// One extension of a certificate: its type, whether it is critical, and
/// the bytes of its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extension {
    oid: String,
    critical: bool,
    value: Vec<u8>,
}

impl Extension {
    /// The extension's type, as dotted decimal.
    #[must_use]
    pub fn oid(&self) -> &str {
        &self.oid
    }

    /// Whether a reader that does not understand it must refuse the
    /// certificate.
    #[must_use]
    pub const fn critical(&self) -> bool {
        self.critical
    }

    /// The DER the extension's `OCTET STRING` holds.
    #[must_use]
    pub fn value(&self) -> &[u8] {
        &self.value
    }
}

/// What a certificate's basic constraints say: whether it is an authority,
/// and how many authorities it may sign below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BasicConstraints {
    authority: bool,
    longest: Option<u32>,
}

impl BasicConstraints {
    /// Whether the certificate is an authority's.
    #[must_use]
    pub const fn authority(self) -> bool {
        self.authority
    }

    /// The most authorities that may stand between it and a key's own
    /// certificate, where it limits them.
    #[must_use]
    pub const fn longest_path(self) -> Option<u32> {
        self.longest
    }
}

/// A certificate, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    der: Vec<u8>,
    signed: Vec<u8>,
    version: u8,
    serial: Vec<u8>,
    negative_serial: bool,
    signed_with: Signed,
    issuer: Name,
    subject: Name,
    not_before: i64,
    not_after: i64,
    key: PublicKey,
    extensions: Vec<Extension>,
    constraints: Option<BasicConstraints>,
    usage: Option<Vec<u8>>,
    purposes: Option<Vec<String>>,
    signature: Vec<u8>,
}

impl Certificate {
    /// The certificate `der` is, alone, read leniently: [`Reading`] says
    /// what that takes.
    ///
    /// # Errors
    ///
    /// [`X509Error::TooLarge`] past [`MOST_CERTIFICATE_BYTES`] or
    /// [`MOST_PARTS`]; [`X509Error::UnreadableKey`] where its key is not one
    /// that is read here; and [`X509Error::Malformed`] where it is not one
    /// certificate as the module says.
    pub fn read(der: &[u8]) -> Result<Self, X509Error> {
        Self::read_as(der, Reading::Lenient)
    }

    /// The certificate `der` is, alone, read as `reading` says.
    ///
    /// # Errors
    ///
    /// Those of [`Certificate::read`], and read strictly
    /// [`X509Error::NegativeSerial`] and [`X509Error::NullParameters`],
    /// each asked where the part it is about is read, once that part is
    /// otherwise well written.
    pub fn read_as(der: &[u8], reading: Reading) -> Result<Self, X509Error> {
        if der.len() > MOST_CERTIFICATE_BYTES {
            return Err(X509Error::TooLarge);
        }
        let mut outer = Reader::new(der::whole(der, Tag::SEQUENCE).ok_or(X509Error::Malformed)?);
        let signed = outer.any().filter(|tbs| tbs.tag() == Tag::SEQUENCE);
        let signed = signed.ok_or(X509Error::Malformed)?;
        let algorithm = outer.any().filter(|named| named.tag() == Tag::SEQUENCE);
        let algorithm = algorithm.ok_or(X509Error::Malformed)?;
        let signature = outer.element(Tag::BIT_STRING).and_then(der::bits);
        let signature = signature.ok_or(X509Error::Malformed)?.to_vec();
        outer.end().ok_or(X509Error::Malformed)?;
        let mut tbs = Reader::new(signed.content());
        let version = match tbs.optional(Tag::explicit(0)) {
            None => 1,
            Some(written) => match der::whole(written, Tag::INTEGER) {
                Some([2]) => 3,
                _ => return Err(X509Error::Malformed),
            },
        };
        let serial = tbs.element(Tag::INTEGER).and_then(serial);
        let (serial, negative_serial) = serial.ok_or(X509Error::Malformed)?;
        if negative_serial && reading == Reading::Strict {
            return Err(X509Error::NegativeSerial);
        }
        let inner = tbs.any().ok_or(X509Error::Malformed)?;
        // The algorithm is named inside what is signed so that no one can
        // name another outside it: the two must be the same bytes.
        if inner.encoded() != algorithm.encoded() {
            return Err(X509Error::Malformed);
        }
        let signed_with = Signed::of(algorithm.content(), reading)?;
        let issuer = name(&mut tbs)?;
        let (not_before, not_after) = validity(&mut tbs).ok_or(X509Error::Malformed)?;
        let subject = name(&mut tbs)?;
        let spki = tbs.any().filter(|key| key.tag() == Tag::SEQUENCE);
        let spki = spki.ok_or(X509Error::Malformed)?;
        let key = PublicKey::from_spki(spki.encoded()).map_err(|_| X509Error::UnreadableKey)?;
        // The unique identifiers of version 2 are read past, and are never
        // asked for.
        if version == 3 {
            tbs.optional(Tag::implicit(1));
            tbs.optional(Tag::implicit(2));
        }
        let extensions = match tbs.optional(Tag::explicit(3)) {
            Some(written) if version == 3 => extensions(written)?,
            Some(_) => return Err(X509Error::Malformed),
            None => Vec::new(),
        };
        tbs.end().ok_or(X509Error::Malformed)?;
        let constraints = parsed(&extensions, BASIC_CONSTRAINTS, basic_constraints)?;
        let usage = parsed(&extensions, KEY_USAGE, key_usage)?;
        let purposes = parsed(&extensions, EXTENDED_KEY_USAGE, purposes)?;
        Ok(Self {
            der: der.to_vec(),
            signed: signed.encoded().to_vec(),
            version,
            serial,
            negative_serial,
            signed_with,
            issuer,
            subject,
            not_before,
            not_after,
            key,
            constraints,
            usage,
            purposes,
            extensions,
            signature,
        })
    }

    /// The certificate as it was read.
    #[must_use]
    pub fn der(&self) -> &[u8] {
        &self.der
    }

    /// Its version: 1 or 3.
    #[must_use]
    pub const fn version(&self) -> u8 {
        self.version
    }

    /// Its serial number's magnitude, unsigned and big-endian, in the
    /// fewest bytes: the number itself unless it is
    /// [negative](Certificate::negative_serial).
    #[must_use]
    pub fn serial(&self) -> &[u8] {
        &self.serial
    }

    /// Whether its serial number is negative, which a lenient reading
    /// takes: the number is then minus [`Certificate::serial`].
    #[must_use]
    pub const fn negative_serial(&self) -> bool {
        self.negative_serial
    }

    /// The name of the authority that issued it.
    #[must_use]
    pub const fn issuer(&self) -> &Name {
        &self.issuer
    }

    /// The name of whom it is for.
    #[must_use]
    pub const fn subject(&self) -> &Name {
        &self.subject
    }

    /// The first second it holds, in seconds since the Unix epoch.
    #[must_use]
    pub const fn not_before(&self) -> i64 {
        self.not_before
    }

    /// The last second it holds, in seconds since the Unix epoch: past the
    /// last moment a [`Timestamp`] holds for a certificate that RFC 5280
    /// gives no end, which writes the last second of the year 9999.
    #[must_use]
    pub const fn not_after(&self) -> i64 {
        self.not_after
    }

    /// Whether it holds within the second `now` is in, both of its dates
    /// included.
    #[must_use]
    pub fn holds_at(&self, now: Timestamp) -> bool {
        let now = now.as_second();
        self.not_before <= now && now <= self.not_after
    }

    /// The key it is for.
    #[must_use]
    pub const fn key(&self) -> &PublicKey {
        &self.key
    }

    /// Every extension it carries, in the order it writes them.
    #[must_use]
    pub fn extensions(&self) -> &[Extension] {
        &self.extensions
    }

    /// The extension of the type `oid`, where it carries one.
    #[must_use]
    pub fn extension(&self, oid: &str) -> Option<&Extension> {
        self.extensions
            .iter()
            .find(|extension| extension.oid == oid)
    }

    /// Its basic constraints, where it carries them.
    #[must_use]
    pub const fn basic_constraints(&self) -> Option<BasicConstraints> {
        self.constraints
    }

    /// Whether its key may sign certificates: where it says what its key
    /// may do, it says this.
    #[must_use]
    pub fn may_sign_certificates(&self) -> bool {
        self.usage
            .as_ref()
            .is_none_or(|usage| usage.first().is_some_and(|bits| bits & KEY_CERT_SIGN != 0))
    }

    /// The purposes its extended key usage names, as dotted decimal, where
    /// it carries one.
    #[must_use]
    pub fn purposes(&self) -> Option<&[String]> {
        self.purposes.as_deref()
    }

    /// The algorithm a certificate signed by `key` is signed under, where
    /// its name and that key make one.
    #[must_use]
    pub fn signed_with(&self, key: &PublicKey) -> Option<Algorithm> {
        self.signed_with.algorithm(key.kind())
    }

    /// Whether every extension it marks critical is one understood here.
    #[must_use]
    pub fn understood(&self) -> bool {
        self.extensions
            .iter()
            .all(|extension| !extension.critical || UNDERSTOOD.contains(&extension.oid.as_str()))
    }
}

/// What `parse` reads of the extension of the type `oid` among
/// `extensions`, where there is one: [`X509Error::Malformed`] where it is
/// not written as it is read.
fn parsed<T>(
    extensions: &[Extension],
    oid: &str,
    parse: fn(&[u8]) -> Option<T>,
) -> Result<Option<T>, X509Error> {
    extensions
        .iter()
        .find(|extension| extension.oid == oid)
        .map(|extension| parse(&extension.value).ok_or(X509Error::Malformed))
        .transpose()
}

/// The magnitude of the serial number whose `INTEGER` has the content
/// `content`, in its fewest bytes, and whether it is negative: written in
/// its fewest bytes, neither zero nor of more than [`MOST_SERIAL_BYTES`]
/// bytes of magnitude.
fn serial(content: &[u8]) -> Option<(Vec<u8>, bool)> {
    let negative = content.first().is_some_and(|first| *first >= 0x80);
    let (magnitude, negative) = if negative {
        // DER writes a negative number in its fewest bytes: a leading
        // `ff` only where the next byte would read as positive.
        if let [0xff, second, ..] = content
            && *second >= 0x80
        {
            return None;
        }
        // Its magnitude is its two's complement, taken from the last byte
        // up; its first byte is at least `80`, so nothing carries past it.
        let mut magnitude: Vec<u8> = content.iter().map(|byte| !byte).collect();
        for byte in magnitude.iter_mut().rev() {
            *byte = byte.wrapping_add(1);
            if *byte != 0 {
                break;
            }
        }
        let start = magnitude.iter().take_while(|byte| **byte == 0).count();
        magnitude.drain(..start);
        (magnitude, true)
    } else {
        (der::unsigned(content)?.to_vec(), false)
    };
    let zero = magnitude.iter().all(|byte| *byte == 0);
    (!zero && magnitude.len() <= MOST_SERIAL_BYTES).then_some((magnitude, negative))
}

/// The name the next element of `reader` is.
fn name(reader: &mut Reader<'_>) -> Result<Name, X509Error> {
    let element = reader.any().filter(|name| name.tag() == Tag::SEQUENCE);
    let element = element.ok_or(X509Error::Malformed)?;
    let name = Name::read(element.encoded(), element.content()).ok_or(X509Error::Malformed)?;
    if name.attributes.len() > MOST_PARTS {
        return Err(X509Error::TooLarge);
    }
    Ok(name)
}

/// The two moments of the validity that is the next element of `reader`.
fn validity(reader: &mut Reader<'_>) -> Option<(i64, i64)> {
    let mut dates = Reader::new(reader.element(Tag::SEQUENCE)?);
    let not_before = moment(&mut dates)?;
    let not_after = moment(&mut dates)?;
    dates.end()?;
    Some((not_before, not_after))
}

/// The moment the next element of `reader` writes: a `UTCTime` of
/// `YYMMDDHHMMSSZ`, whose years from 50 are of the 1900s, or a
/// `GeneralizedTime` of `YYYYMMDDHHMMSSZ`, each in whole seconds of UTC, as
/// RFC 5280 has a certificate write them; in seconds since the Unix epoch.
fn moment(reader: &mut Reader<'_>) -> Option<i64> {
    // What is no UTCTime is read as a GeneralizedTime, the one other form,
    // and an element of any third tag is refused there.
    let century = reader.peek()? == Tag::UTC_TIME;
    let written = reader.element(if century {
        Tag::UTC_TIME
    } else {
        Tag::GENERALIZED_TIME
    })?;
    let (zone, digits) = written.split_last()?;
    if *zone != b'Z' || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let text = std::str::from_utf8(digits).ok()?;
    let field = |from: usize| -> Option<i16> { text.get(from..from.checked_add(2)?)?.parse().ok() };
    let (year, rest) = if century {
        let year = field(0)?;
        let first = if year >= 50 { 1900_i16 } else { 2000 };
        (first.checked_add(year)?, 2)
    } else {
        (text.get(..4)?.parse().ok()?, 4)
    };
    if text.len().checked_sub(rest) != Some(10) {
        return None;
    }
    let part = |at: usize| field(rest.checked_add(at)?).and_then(|value| i8::try_from(value).ok());
    let date = Date::new(year, part(0)?, part(2)?).ok()?;
    let time = Time::new(part(4)?, part(6)?, part(8)?, 0).ok()?;
    let days = i64::from(date.since(EPOCH).ok()?.get_days());
    let seconds = [(time.hour(), 3600), (time.minute(), 60), (time.second(), 1)]
        .into_iter()
        .try_fold(0_i64, |sum, (part, unit)| {
            sum.checked_add(i64::from(part).checked_mul(unit)?)
        })?;
    days.checked_mul(86_400)?.checked_add(seconds)
}

/// The extensions `written`, the content of `[3]`, holds: at least one,
/// at most [`MOST_PARTS`], and no type twice.
fn extensions(written: &[u8]) -> Result<Vec<Extension>, X509Error> {
    let mut list = Reader::new(der::whole(written, Tag::SEQUENCE).ok_or(X509Error::Malformed)?);
    let mut read: Vec<Extension> = Vec::new();
    while !list.is_empty() {
        if read.len() == MOST_PARTS {
            return Err(X509Error::TooLarge);
        }
        let extension = extension(list.element(Tag::SEQUENCE).ok_or(X509Error::Malformed)?);
        let extension = extension.ok_or(X509Error::Malformed)?;
        if read.iter().any(|other| other.oid == extension.oid) {
            return Err(X509Error::Malformed);
        }
        read.push(extension);
    }
    if read.is_empty() {
        return Err(X509Error::Malformed);
    }
    Ok(read)
}

/// The extension whose `SEQUENCE` has the content `content`. A `critical`
/// of `FALSE`, which DER leaves out as the default, is read as it is
/// written, as every reader of certificates reads it.
fn extension(content: &[u8]) -> Option<Extension> {
    let mut reader = Reader::new(content);
    let oid = dotted(reader.element(Tag::OID)?)?;
    let critical = match reader.optional(Tag::BOOLEAN) {
        None | Some([0x00]) => false,
        Some([0xff]) => true,
        Some(_) => return None,
    };
    let value = reader.element(Tag::OCTET_STRING)?.to_vec();
    reader.end()?;
    Some(Extension {
        oid,
        critical,
        value,
    })
}

/// The basic constraints `value` writes: whether it is an authority, and
/// the length of path it allows, which only an authority's may say.
fn basic_constraints(value: &[u8]) -> Option<BasicConstraints> {
    let mut reader = Reader::new(der::whole(value, Tag::SEQUENCE)?);
    let authority = match reader.optional(Tag::BOOLEAN) {
        None => false,
        Some([0xff]) => true,
        Some(_) => return None,
    };
    let longest = match reader.optional(Tag::INTEGER) {
        None => None,
        Some(written) => {
            let digits = der::unsigned(written)?;
            if digits.len() > 4 || !authority {
                return None;
            }
            Some(
                digits
                    .iter()
                    .fold(0_u32, |sum, byte| (sum << 8) | u32::from(*byte)),
            )
        }
    };
    reader.end()?;
    Some(BasicConstraints { authority, longest })
}

/// The bits of the key usage `value` writes, the first of them first.
fn key_usage(value: &[u8]) -> Option<Vec<u8>> {
    match der::whole(value, Tag::BIT_STRING)? {
        [unused, bits @ ..] if *unused < 8 && !bits.is_empty() => Some(bits.to_vec()),
        _ => None,
    }
}

/// The purposes the extended key usage `value` names: at least one.
fn purposes(value: &[u8]) -> Option<Vec<String>> {
    let mut reader = Reader::new(der::whole(value, Tag::SEQUENCE)?);
    let mut named = Vec::new();
    while !reader.is_empty() {
        if named.len() == MOST_PARTS {
            return None;
        }
        named.push(dotted(reader.element(Tag::OID)?)?);
    }
    (!named.is_empty()).then_some(named)
}

/// The object identifier whose content is `content`, as dotted decimal:
/// arcs in base 128, each in its fewest bytes and within 64 bits, the
/// first two written as one.
pub(crate) fn dotted(content: &[u8]) -> Option<String> {
    let mut arcs: Vec<u64> = Vec::new();
    let mut arc = 0_u64;
    let mut fresh = true;
    for byte in content {
        if fresh && *byte == 0x80 {
            return None;
        }
        if arc >> 57 != 0 {
            return None;
        }
        arc = (arc << 7) | u64::from(byte & 0x7f);
        fresh = byte & 0x80 == 0;
        if fresh {
            arcs.push(arc);
            arc = 0;
        }
    }
    if !fresh {
        return None;
    }
    let (&first, rest) = arcs.split_first()?;
    let top = first.checked_div(40)?.min(2);
    let second = first.checked_sub(top.checked_mul(40)?)?;
    let mut text = format!("{top}.{second}");
    for arc in rest {
        text.push('.');
        text.push_str(&arc.to_string());
    }
    Some(text)
}

#[cfg(test)]
mod tests;
