//! `tpm` (Web Authentication, section 8.3): a Trusted Platform Module
//! describes the key it holds (`pubArea`, a `TPMT_PUBLIC`) and signs a
//! structure that names that description and this ceremony (`certInfo`,
//! a `TPMS_ATTEST`), with a key its maker certified.
//!
//! Both structures are read within their own lengths, as TPM 2.0's part 2
//! writes them, big-endian, and nothing may follow either. A key that a
//! TPM signs with carries no symmetric algorithm, and its scheme, where it
//! names one, is a signing scheme with its hash.

use lunarlight_crypto::der::{self, Tag};
use lunarlight_crypto::x509::Certificate;
use lunarlight_crypto::{Algorithm, Curve, PublicKey, Verifier};
use sha1::Sha1;
use sha2::{Digest as _, Sha256, Sha384, Sha512};

use super::{
    Signed, Statement, Trust, aaguid_not_critical, certificates, rooted, same_model, signed_by,
    signing_algorithm,
};
use crate::error::{Error, Kind};
use crate::record::Attestation;

/// What a statement's `ver` names: the TPM specification it is signed
/// under, 2.0.
const SPECIFICATION: &str = "2.0";

/// What `certInfo` starts with: `TPM_GENERATED_VALUE`, which only the TPM
/// writes into what it signs, so that it signs nothing else that starts
/// the same.
const GENERATED: u32 = 0xff54_4347;

/// The type of an attestation of a key the TPM holds
/// (`TPM_ST_ATTEST_CERTIFY`).
const CERTIFY: u16 = 0x8017;

/// The algorithms of TPM 2.0 read here, by their numbers.
const RSA: u16 = 0x0001;
const SHA1: u16 = 0x0004;
const SHA256: u16 = 0x000b;
const SHA384: u16 = 0x000c;
const SHA512: u16 = 0x000d;
const NULL: u16 = 0x0010;
const RSASSA: u16 = 0x0014;
const RSAPSS: u16 = 0x0016;
const ECDSA: u16 = 0x0018;
const ECC: u16 = 0x0023;

/// The curves of TPM 2.0 read here.
const NIST_P256: u16 = 0x0003;
const NIST_P384: u16 = 0x0004;

/// The exponent an RSA key has where its `TPMT_PUBLIC` writes 0.
const DEFAULT_EXPONENT: [u8; 3] = [0x01, 0x00, 0x01];

/// The bytes of the clock and the counts of restarts `certInfo` writes,
/// which nothing here reads.
const CLOCK_BYTES: usize = 17;

/// The purpose a TPM's attestation key is certified for
/// (`tcg-kp-AIKCertificate`).
const AIK: &str = "2.23.133.8.3";

/// The subject's other names.
const SUBJECT_ALTERNATIVE_NAME: &str = "2.5.29.17";

/// The attributes a TPM's certificate names it by in its subject's other
/// names (TPM 2.0's EK profile, section 3.2.9): its maker, its model and
/// its version, by their object identifiers' bytes (2.23.133.2.1, .2 and
/// .3).
const TPM_ATTRIBUTES: [&[u8]; 3] = [
    &[0x67, 0x81, 0x05, 0x02, 0x01],
    &[0x67, 0x81, 0x05, 0x02, 0x02],
    &[0x67, 0x81, 0x05, 0x02, 0x03],
];

/// Checks a `tpm` statement over `signed`, and its chain to `trust`.
pub(super) async fn checked<V: Verifier + ?Sized>(
    verifier: &V,
    statement: &Statement<'_>,
    signed: &Signed<'_>,
    trust: &Trust<'_>,
) -> Result<Attestation, Error> {
    let (Some(SPECIFICATION), Some(alg), Some(x5c), Some(signature), Some(info), Some(area)) = (
        statement.ver,
        statement.alg,
        &statement.x5c,
        statement.sig,
        statement.cert_info,
        statement.pub_area,
    ) else {
        return Err(Kind::AttestationStatement.into());
    };
    let (own, chain) = certificates(x5c)?;
    if !fits(&own) {
        return Err(Kind::AttestationCertificate.into());
    }
    same_model(&own, signed.aaguid)?;
    // A TPM signs with RSA over SHA-1 where it was made to, and what it
    // signs is a structure it writes itself, which nobody chooses the
    // start of.
    let algorithm = signing_algorithm(alg, own.key(), true)?;
    let hash = Hash::of(algorithm).ok_or(Kind::AttestationAlgorithm)?;
    let public = Public::read(area).ok_or(Kind::PubArea)?;
    if public.key != *signed.key.key() {
        return Err(Kind::AttestedKey.into());
    }
    let attested = Attest::read(info).ok_or(Kind::CertInfo)?;
    let name = [
        &public.name_alg.to_be_bytes()[..],
        &public.name.digest(area),
    ]
    .concat();
    if attested.extra_data != hash.digest(&signed.message()) || attested.name != name {
        return Err(Kind::CertInfo.into());
    }
    signed_by(verifier, algorithm, own.key(), info, signature).await?;
    rooted(verifier, trust, &chain, true).await
}

/// Whether `own` is a certificate section 8.3.1 lets a TPM attest with: for
/// an empty subject, naming the TPM's maker, model and version among its
/// subject's other names, certified for a TPM's attestation key, no
/// authority by its basic constraints, which only a certificate of version
/// 3 has, and naming its model, where it does, in an extension that is not
/// critical.
fn fits(own: &Certificate) -> bool {
    own.subject().is_empty()
        && own
            .extension(SUBJECT_ALTERNATIVE_NAME)
            .is_some_and(|names| names_the_tpm(names.value()))
        && own
            .purposes()
            .is_some_and(|purposes| purposes.iter().any(|purpose| purpose == AIK))
        && own
            .basic_constraints()
            .is_some_and(|constraints| !constraints.authority())
        && aaguid_not_critical(own)
}

/// Whether the subject's other names `value` writes hold a directory name
/// with each of the TPM's attributes. Some TPMs write each attribute in a
/// set of its own and some all three in one, so the attributes are looked
/// for across the name's sets.
fn names_the_tpm(value: &[u8]) -> bool {
    let Some(content) = der::whole(value, Tag::SEQUENCE) else {
        return false;
    };
    let mut names = der::Reader::new(content);
    let mut found = Vec::new();
    while let Some(name) = names.any() {
        if name.tag() == Tag::explicit(4) {
            match attributes(name.content()) {
                Some(oids) => found.extend(oids),
                None => return false,
            }
        }
    }
    names.is_empty()
        && TPM_ATTRIBUTES
            .iter()
            .all(|wanted| found.iter().any(|oid| oid == wanted))
}

/// The object identifiers' bytes of the attributes the `Name` `der` holds.
fn attributes(der: &[u8]) -> Option<Vec<&[u8]>> {
    let mut sets = der::Reader::new(der::whole(der, Tag::SEQUENCE)?);
    let mut oids = Vec::new();
    while !sets.is_empty() {
        let mut set = der::Reader::new(sets.element(Tag::SET)?);
        while !set.is_empty() {
            let mut pair = der::Reader::new(set.element(Tag::SEQUENCE)?);
            oids.push(pair.element(Tag::OID)?);
            pair.any()?;
            pair.end()?;
        }
    }
    Some(oids)
}

/// A hash TPM 2.0 names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hash {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl Hash {
    /// The hash TPM 2.0 numbers `number`.
    const fn numbered(number: u16) -> Option<Self> {
        match number {
            SHA1 => Some(Self::Sha1),
            SHA256 => Some(Self::Sha256),
            SHA384 => Some(Self::Sha384),
            SHA512 => Some(Self::Sha512),
            _ => None,
        }
    }

    /// The hash `algorithm` signs over, which `extraData` is made with:
    /// none for a signature a TPM does not make.
    const fn of(algorithm: Algorithm) -> Option<Self> {
        match algorithm {
            Algorithm::RsaPkcs1Sha1 => Some(Self::Sha1),
            Algorithm::RsaPkcs1Sha256 | Algorithm::RsaPssSha256 | Algorithm::EcdsaP256Sha256 => {
                Some(Self::Sha256)
            }
            Algorithm::RsaPkcs1Sha384 | Algorithm::RsaPssSha384 | Algorithm::EcdsaP384Sha384 => {
                Some(Self::Sha384)
            }
            Algorithm::RsaPkcs1Sha512 | Algorithm::RsaPssSha512 => Some(Self::Sha512),
            _ => None,
        }
    }

    /// The hash of `bytes`.
    fn digest(self, bytes: &[u8]) -> Vec<u8> {
        match self {
            Self::Sha1 => Sha1::digest(bytes).to_vec(),
            Self::Sha256 => Sha256::digest(bytes).to_vec(),
            Self::Sha384 => Sha384::digest(bytes).to_vec(),
            Self::Sha512 => Sha512::digest(bytes).to_vec(),
        }
    }
}

/// The bytes of a TPM structure, read from the front, each read refused
/// where too few are left.
struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// The next `length` bytes.
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.rest.split_at_checked(length)?;
        self.rest = rest;
        Some(taken)
    }

    /// The next two bytes, as a number.
    fn u16(&mut self) -> Option<u16> {
        let [high, low] = self.take(2)? else {
            return None;
        };
        Some(u16::from_be_bytes([*high, *low]))
    }

    /// The next four bytes, as a number.
    fn u32(&mut self) -> Option<u32> {
        let bytes: [u8; 4] = self.take(4)?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes))
    }

    /// The bytes of a sized buffer (`TPM2B_`): two bytes of length, then
    /// that many.
    fn sized(&mut self) -> Option<&'a [u8]> {
        let length = self.u16()?;
        self.take(usize::from(length))
    }

    /// A scheme: none, or one of `signing` with the hash it signs over.
    fn scheme(&mut self, signing: u16) -> Option<()> {
        match self.u16()? {
            NULL => Some(()),
            scheme if scheme == signing || (signing == RSASSA && scheme == RSAPSS) => {
                Hash::numbered(self.u16()?).map(|_| ())
            }
            _ => None,
        }
    }

    /// Nothing, where every byte was read.
    fn end(&self) -> Option<()> {
        self.rest.is_empty().then_some(())
    }
}

/// What a `pubArea` describes: the key, and the hash its name is made
/// with.
struct Public {
    key: PublicKey,
    name_alg: u16,
    name: Hash,
}

impl Public {
    /// The key a `TPMT_PUBLIC` describes: an RSA key or an elliptic curve
    /// key on P-256 or P-384, with no symmetric algorithm, and nothing
    /// after it.
    fn read(area: &[u8]) -> Option<Self> {
        let mut reader = Reader { rest: area };
        let kind = reader.u16()?;
        let name_alg = reader.u16()?;
        let name = Hash::numbered(name_alg)?;
        // Its attributes and the policy it is used under are the TPM's.
        reader.u32()?;
        reader.sized()?;
        if reader.u16()? != NULL {
            return None;
        }
        let key = match kind {
            RSA => {
                reader.scheme(RSASSA)?;
                let bits = reader.u16()?;
                let exponent = reader.u32()?.to_be_bytes();
                let modulus = reader.sized()?;
                if modulus.len().checked_mul(8)? != usize::from(bits) {
                    return None;
                }
                let exponent = if exponent == [0; 4] {
                    &DEFAULT_EXPONENT[..]
                } else {
                    &exponent[..]
                };
                PublicKey::rsa(modulus, exponent).ok()?
            }
            ECC => {
                reader.scheme(ECDSA)?;
                let curve = match reader.u16()? {
                    NIST_P256 => Curve::P256,
                    NIST_P384 => Curve::P384,
                    _ => return None,
                };
                if reader.u16()? != NULL {
                    return None;
                }
                let x = coordinate(reader.sized()?, curve)?;
                let y = coordinate(reader.sized()?, curve)?;
                PublicKey::ec(curve, &[&[0x04][..], &x, &y].concat()).ok()?
            }
            _ => return None,
        };
        reader.end()?;
        Some(Self {
            key,
            name_alg,
            name,
        })
    }
}

/// A coordinate of a point on `curve`, at the curve's full length: a TPM
/// may leave out the zero bytes it starts with.
fn coordinate(written: &[u8], curve: Curve) -> Option<Vec<u8>> {
    let missing = curve.length().checked_sub(written.len())?;
    Some([&vec![0; missing][..], written].concat())
}

/// What a `certInfo` attests: the data the ceremony gave the TPM to sign,
/// and the name of the key it holds.
struct Attest<'a> {
    extra_data: &'a [u8],
    name: &'a [u8],
}

impl<'a> Attest<'a> {
    /// What a `TPMS_ATTEST` of a key the TPM holds says, where it is one
    /// the TPM generated, and nothing follows it.
    fn read(info: &'a [u8]) -> Option<Self> {
        let mut reader = Reader { rest: info };
        if reader.u32()? != GENERATED || reader.u16()? != CERTIFY {
            return None;
        }
        // Who signed, its clock and its firmware are the TPM's, and may be
        // hidden.
        reader.sized()?;
        let extra_data = reader.sized()?;
        reader.take(CLOCK_BYTES)?;
        reader.take(8)?;
        let name = reader.sized()?;
        reader.sized()?;
        reader.end()?;
        Some(Self { extra_data, name })
    }
}

#[cfg(test)]
mod tests;
