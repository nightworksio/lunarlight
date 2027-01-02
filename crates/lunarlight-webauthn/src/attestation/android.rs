//! `android-key` (Web Authentication, section 8.4): an Android phone's
//! keystore certifies the passkey's key, and the certificate carries the
//! key's description, which says where the key is kept, that the keystore
//! made it rather than took it in from outside, what it may do, and the
//! challenge it was certified for.
//!
//! The description says where the key lives and where the attestation was
//! made, each as software, the phone's trusted environment or a secure chip
//! of its own; and it lists what the keystore enforces itself apart from
//! what the operating system enforces in software. A key the secure
//! hardware keeps is taken unless the relying party also takes one kept in
//! software, and its origin and purpose are then read from what the
//! hardware enforces alone.
//!
//! Where the relying party is given Google's status list, a chain one of
//! whose certificates the list names is refused, after the signature and
//! before the chain is checked to the roots, so that a revoked key is
//! refused as that whether its chain reaches a root or not.
//!
//! The description is read here for Android's key attestation outside Web
//! Authentication too, which also reads the app it names and the phone's
//! root of trust: whether its bootloader is locked and what verified boot
//! found.

use jiff::Timestamp;
use lunarlight_crypto::Verifier;
use lunarlight_crypto::der::{self, Class, Reader, Tag};
use lunarlight_crypto::x509::{Certificate, Check};

use super::{Signed, Statement, Trust, certificates, rooted, signed_by, signing_algorithm};
use crate::error::{Error, Kind};
use crate::party::Keystore;
use crate::record::Attestation;

/// The extension the key's description is written in.
const KEY_DESCRIPTION: &str = "1.3.6.1.4.1.11129.2.1.17";

/// The extension a key provisioned remotely carries beside its authority's
/// name, `ProvisioningInfo`, and one of a factory never does.
const PROVISIONING_INFO: &str = "1.3.6.1.4.1.11129.2.1.30";

/// The type of a serial number in a subject.
const SERIAL_NUMBER: &str = "2.5.4.5";

/// The serial number that is the whole subject of the root Google has its
/// factories' certificates hold past their ends under.
const FACTORY_ROOT: &str = "f92009e853b6b045";

/// The authorizations read here, by their numbers.
const PURPOSE: u32 = 1;
const ALL_APPLICATIONS: u32 = 600;
const ORIGIN: u32 = 702;
const ROOT_OF_TRUST: u32 = 704;
const APPLICATION: u32 = 709;

/// The authorizations a list may write once at the most.
const ONCE: [u32; 4] = [PURPOSE, ALL_APPLICATIONS, ORIGIN, ROOT_OF_TRUST];

/// The purpose of a key that signs (`KM_PURPOSE_SIGN`).
const SIGN: &[u8] = &[2];

/// The origin of a key the keystore made itself (`KM_ORIGIN_GENERATED`).
const GENERATED: &[u8] = &[0];

/// The security level of software, below the trusted environment (1) and
/// a secure chip (2).
const SOFTWARE: u8 = 0;

/// The verified boot state of a phone whose boot verified boot checked to
/// the key built into it (`Verified`), before `SelfSigned` (1), a key the
/// owner set, `Unverified` (2) and `Failed` (3).
const VERIFIED: u8 = 0;

/// Checks an `android-key` statement over `signed`, and its chain to
/// `trust`. The dates of the key's own certificate are the phone's, which
/// no authority vouched for, so they are set aside.
pub(super) async fn checked<V: Verifier + ?Sized>(
    verifier: &V,
    statement: &Statement<'_>,
    signed: &Signed<'_>,
    trust: &Trust<'_>,
) -> Result<Attestation, Error> {
    let (Some(alg), Some(signature), Some(x5c)) = (statement.alg, statement.sig, &statement.x5c)
    else {
        return Err(Kind::AttestationStatement.into());
    };
    let (own, chain) = certificates(x5c)?;
    let algorithm = signing_algorithm(alg, own.key(), false)?;
    if own.key() != signed.key.key() {
        return Err(Kind::AttestedKey.into());
    }
    let description = described(&chain).ok_or(Kind::KeyDescription)?;
    if description.challenge != signed.client_hash
        || description.software.all_applications
        || description.hardware.all_applications
        || !description.made_to_sign()
    {
        return Err(Kind::KeyDescription.into());
    }
    if trust.keystore == Keystore::Hardware && !description.in_hardware() {
        return Err(Kind::Software.into());
    }
    signed_by(verifier, algorithm, own.key(), &signed.message(), signature).await?;
    // Every certificate of the chain is held to the list, the key's own
    // among them: Google revokes a batch's key as readily as an
    // authority's.
    if let Some(list) = trust.status_list
        && chain.iter().any(|certificate| list.revokes(certificate))
    {
        return Err(Kind::Revoked.into());
    }
    rooted(verifier, trust, &chain, false).await
}

/// The description the key's own certificate carries, the first of `chain`,
/// where no certificate above it carries one.
///
/// A phone may keep a key that certifies other keys (`ATTEST_KEY`), and one
/// taken in from outside is known outside too: whoever holds it writes what
/// they like below it. Android's "Verify hardware-backed key pairs with key
/// attestation" therefore trusts the description nearest to the root alone,
/// and a chain whose own certificate does not carry that one says nothing
/// of its own key.
pub(crate) fn described(chain: &[Certificate]) -> Option<Description<'_>> {
    let (own, above) = chain.split_first()?;
    let nearest = above
        .iter()
        .all(|certificate| certificate.extension(KEY_DESCRIPTION).is_none());
    let extension = own.extension(KEY_DESCRIPTION).filter(|_| nearest)?;
    Description::read(extension.value())
}

/// What `chain`, which is out of date, vouches for under Google's rule for
/// the keys put into phones in the factory: nothing, unless it reaches one
/// of `roots` whose subject is [`FACTORY_ROOT`].
///
/// The root's own certificate may end the chain, as an earlier issue of it
/// that is past its end: it is the root, by its name and its key, which the
/// caller chose, so it is left off. What is below it then either holds
/// ([`Attestation::Certified`]), or is the factory's and past its end
/// ([`Attestation::CertifiedExpired`]), which is asked only where a status
/// list was handed over, `listed`, and named none of it.
pub(super) async fn past_its_end<V: Verifier + ?Sized>(
    verifier: &V,
    (roots, now): (&[Certificate], Timestamp),
    chain: &[Certificate],
    listed: bool,
) -> Option<Attestation> {
    let roots: Vec<Certificate> = roots
        .iter()
        .filter(|root| is_factory_root(root))
        .cloned()
        .collect();
    let (last, below) = chain.split_last()?;
    let itself = roots
        .iter()
        .any(|root| root.subject().der() == last.subject().der() && root.key() == last.key());
    let chain = if itself { below } else { chain };
    let check = Check::new(&roots, now).ignoring_the_keys_dates();
    if check.verify(&verifier, chain).await.is_ok() {
        return Some(Attestation::Certified);
    }
    if !listed || !from_a_factory(chain) {
        return None;
    }
    let check = check.ignoring_expiry();
    let held = check.verify(&verifier, chain).await.is_ok();
    held.then_some(Attestation::CertifiedExpired)
}

/// Whether the subject of `root` is the serial number [`FACTORY_ROOT`] and
/// nothing else.
fn is_factory_root(root: &Certificate) -> bool {
    let attributes = root.subject().attributes();
    attributes.len() == 1 && root.subject().text(SERIAL_NUMBER) == Some(FACTORY_ROOT)
}

/// Whether `chain`, which ends under the root, is of a key put into the
/// phone in the factory: the certificate under the root names a serial
/// number in its subject, as Google's library asks, and none is of a key
/// provisioned remotely, whose certificates are short-lived on purpose.
fn from_a_factory(chain: &[Certificate]) -> bool {
    let named = chain
        .last()
        .is_some_and(|under| under.subject().text(SERIAL_NUMBER).is_some());
    named
        && chain
            .iter()
            .all(|certificate| certificate.extension(PROVISIONING_INFO).is_none())
}

/// What a key's description says, as far as it is read here.
pub(crate) struct Description<'a> {
    /// Where the attestation was made.
    attested: u8,
    /// Where the key is kept.
    kept: u8,
    /// The challenge the key was certified for.
    pub(crate) challenge: &'a [u8],
    /// What the operating system enforces.
    software: Authorizations<'a>,
    /// What the keystore's secure hardware enforces.
    hardware: Authorizations<'a>,
}

impl<'a> Description<'a> {
    /// The description an extension's `value` holds: a `KeyDescription` of
    /// its two versions and security levels, the challenge, the key's
    /// unique id, and its two lists of authorizations, in that order.
    /// Fields a later version adds after them are passed over.
    pub(crate) fn read(value: &'a [u8]) -> Option<Self> {
        let mut fields = Reader::new(der::whole(value, Tag::SEQUENCE)?);
        fields.element(Tag::INTEGER)?;
        let attested = level(fields.element(Tag::ENUMERATED)?)?;
        fields.element(Tag::INTEGER)?;
        let kept = level(fields.element(Tag::ENUMERATED)?)?;
        let challenge = fields.element(Tag::OCTET_STRING)?;
        fields.element(Tag::OCTET_STRING)?;
        let software = Authorizations::read(fields.element(Tag::SEQUENCE)?)?;
        let hardware = Authorizations::read(fields.element(Tag::SEQUENCE)?)?;
        Some(Self {
            attested,
            kept,
            challenge,
            software,
            hardware,
        })
    }

    /// Whether the key was made by the keystore to sign, as both lists
    /// together say: each that names the key's origin or purpose names
    /// those of a generated key that signs, and one of them names each.
    fn made_to_sign(&self) -> bool {
        let lists = [&self.software, &self.hardware];
        let purposes = lists.iter().filter_map(|list| list.purpose.as_ref());
        self.generated()
            && purposes.clone().count() > 0
            && purposes.clone().all(|purpose| signs(purpose))
    }

    /// Whether the keystore made the key rather than took it in from
    /// outside, as both lists together say: each that names the key's
    /// origin names a generated key's, and one of them names it.
    pub(crate) fn generated(&self) -> bool {
        let lists = [&self.software, &self.hardware];
        let origins = lists.iter().filter_map(|list| list.origin);
        origins.clone().count() > 0 && origins.clone().all(|origin| origin == GENERATED)
    }

    /// Whether either list lets any app use the key.
    pub(crate) const fn for_all_applications(&self) -> bool {
        self.software.all_applications || self.hardware.all_applications
    }

    /// The lower of where the attestation was made and where the key is
    /// kept: 0 for software, 1 for the trusted environment and 2 for a
    /// secure chip.
    pub(crate) fn level(&self) -> u8 {
        self.attested.min(self.kept)
    }

    /// Where the attestation was made and where the key is kept, each
    /// numbered as [`Description::level`] answers.
    pub(crate) const fn levels(&self) -> [u8; 2] {
        [self.attested, self.kept]
    }

    /// The content of the key's origin, as the operating system and as the
    /// secure hardware write it, in that order.
    pub(crate) const fn origins(&self) -> [Option<&'a [u8]>; 2] {
        [self.software.origin, self.hardware.origin]
    }

    /// Whether the secure hardware itself says the keystore made the key.
    pub(crate) fn generated_in_hardware(&self) -> bool {
        self.hardware.origin == Some(GENERATED)
    }

    /// Whether the secure hardware itself says the phone booted as its
    /// maker built it: its bootloader locked, and verified boot checked
    /// every stage to the key built into the phone. On a phone that does
    /// not, the operating system is not the one the hardware vouches for,
    /// and what it writes in its own list, the app among it, can say
    /// anything. What the operating system says of its own boot is not
    /// asked, for that reason.
    pub(crate) fn booted_verified(&self) -> bool {
        self.hardware
            .root_of_trust
            .is_some_and(|root| root.locked && root.state == VERIFIED)
    }

    /// The content of each field naming the app the key was made for, the
    /// operating system's and the hardware's, in that order: an
    /// `OCTET STRING` holding the app's `AttestationApplicationId`.
    pub(crate) fn applications(&self) -> Vec<&'a [u8]> {
        [
            &self.software.applications[..],
            &self.hardware.applications[..],
        ]
        .concat()
    }

    /// Whether the key is kept and was attested in the phone's secure
    /// hardware, which made it to sign.
    fn in_hardware(&self) -> bool {
        self.attested != SOFTWARE
            && self.kept != SOFTWARE
            && self.generated_in_hardware()
            && self
                .hardware
                .purpose
                .as_ref()
                .is_some_and(|purpose| signs(purpose))
    }
}

/// Whether a key's purposes are to sign, and only that.
fn signs(purposes: &[&[u8]]) -> bool {
    purposes == [SIGN]
}

/// A security level, as its one byte: software, the trusted environment or
/// a secure chip.
fn level(content: &[u8]) -> Option<u8> {
    match content {
        [level @ 0..=2] => Some(*level),
        _ => None,
    }
}

/// What a list of authorizations says, as far as it is read here: the
/// key's purposes, its origin, whether any app may use it, the phone's
/// root of trust, and the app it was made for, each time it is written,
/// which a reader of that app holds to once.
#[derive(Default)]
struct Authorizations<'a> {
    purpose: Option<Vec<&'a [u8]>>,
    origin: Option<&'a [u8]>,
    all_applications: bool,
    root_of_trust: Option<RootOfTrust>,
    applications: Vec<&'a [u8]>,
}

/// What a phone's root of trust says of its boot, as far as it is read
/// here: whether its bootloader is locked, and its verified boot state.
#[derive(Clone, Copy)]
struct RootOfTrust {
    locked: bool,
    state: u8,
}

impl RootOfTrust {
    /// The root of trust a field's content holds: a `SEQUENCE` of the key
    /// verified boot checks with, an `OCTET STRING`; whether the bootloader
    /// is locked, a `BOOLEAN`; and the verified boot state, an `ENUMERATED`
    /// of one byte. The hash of the boot a later version adds after them is
    /// passed over. A keystore may write true as any byte but zero, as BER
    /// does, and it is read so, since refusing it would refuse a phone
    /// over how its keystore spells a flag the hardware signs.
    fn read(content: &[u8]) -> Option<Self> {
        let mut fields = Reader::new(der::whole(content, Tag::SEQUENCE)?);
        fields.element(Tag::OCTET_STRING)?;
        let locked = match fields.element(Tag::BOOLEAN)? {
            [flag] => *flag != 0,
            _ => return None,
        };
        let state = match fields.element(Tag::ENUMERATED)? {
            [state] => *state,
            _ => return None,
        };
        Some(Self { locked, state })
    }
}

impl<'a> Authorizations<'a> {
    /// The authorizations an `AuthorizationList`'s content holds, each a
    /// field tagged by its number and written inside that tag. A field read
    /// here that is written twice, or not as it is read, refuses the list.
    fn read(content: &'a [u8]) -> Option<Self> {
        let mut list = Reader::new(content);
        let mut read = Self::default();
        let mut seen = Vec::new();
        while !list.is_empty() {
            let field = list.any()?;
            let tag = field.tag();
            if tag.class() != Class::Context || !tag.constructed() {
                return None;
            }
            if ONCE.contains(&tag.number()) {
                if seen.contains(&tag.number()) {
                    return None;
                }
                seen.push(tag.number());
            }
            match tag.number() {
                PURPOSE => read.purpose = Some(integers(field.content())?),
                ALL_APPLICATIONS => {
                    der::whole(field.content(), Tag::NULL)?;
                    read.all_applications = true;
                }
                ORIGIN => {
                    read.origin = Some(der::whole(field.content(), Tag::INTEGER)?);
                }
                ROOT_OF_TRUST => read.root_of_trust = Some(RootOfTrust::read(field.content())?),
                APPLICATION => read.applications.push(field.content()),
                _ => {}
            }
        }
        Some(read)
    }
}

/// The contents of the integers of the `SET OF INTEGER` that is the whole
/// of `der`.
fn integers(der: &[u8]) -> Option<Vec<&[u8]>> {
    let mut set = Reader::new(der::whole(der, Tag::SET)?);
    let mut integers = Vec::new();
    while !set.is_empty() {
        integers.push(set.element(Tag::INTEGER)?);
    }
    Some(integers)
}

#[cfg(test)]
mod tests;
