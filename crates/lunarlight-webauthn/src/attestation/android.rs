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

use lunarlight_crypto::Verifier;
use lunarlight_crypto::der::{self, Class, Reader, Tag};

use super::{Signed, Statement, Trust, certificates, rooted, signed_by, signing_algorithm};
use crate::error::{Error, Kind};
use crate::party::Keystore;
use crate::record::Attestation;

/// The extension the key's description is written in.
const KEY_DESCRIPTION: &str = "1.3.6.1.4.1.11129.2.1.17";

/// The authorizations read here, by their numbers.
const PURPOSE: u32 = 1;
const ALL_APPLICATIONS: u32 = 600;
const ORIGIN: u32 = 702;

/// The purpose of a key that signs (`KM_PURPOSE_SIGN`).
const SIGN: &[u8] = &[2];

/// The origin of a key the keystore made itself (`KM_ORIGIN_GENERATED`).
const GENERATED: &[u8] = &[0];

/// The security level of software, below the trusted environment (1) and
/// a secure chip (2).
const SOFTWARE: u8 = 0;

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
    let description = own
        .extension(KEY_DESCRIPTION)
        .and_then(|extension| Description::read(extension.value()))
        .ok_or(Kind::KeyDescription)?;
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

/// What a key's description says, as far as it is read here.
struct Description<'a> {
    /// Where the attestation was made.
    attested: u8,
    /// Where the key is kept.
    kept: u8,
    /// The challenge the key was certified for.
    challenge: &'a [u8],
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
    fn read(value: &'a [u8]) -> Option<Self> {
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
        let origins = lists.iter().filter_map(|list| list.origin);
        let purposes = lists.iter().filter_map(|list| list.purpose.as_ref());
        origins.clone().count() > 0
            && origins.clone().all(|origin| origin == GENERATED)
            && purposes.clone().count() > 0
            && purposes.clone().all(|purpose| signs(purpose))
    }

    /// Whether the key is kept and was attested in the phone's secure
    /// hardware, which made it to sign.
    fn in_hardware(&self) -> bool {
        self.attested != SOFTWARE
            && self.kept != SOFTWARE
            && self.hardware.origin == Some(GENERATED)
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
/// key's purposes, its origin, and whether any app may use it.
#[derive(Default)]
struct Authorizations<'a> {
    purpose: Option<Vec<&'a [u8]>>,
    origin: Option<&'a [u8]>,
    all_applications: bool,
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
            if [PURPOSE, ALL_APPLICATIONS, ORIGIN].contains(&tag.number()) {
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
