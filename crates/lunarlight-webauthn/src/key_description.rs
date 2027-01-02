//! What an Android phone says of a key its keystore keeps, read out of the
//! key's certificate by itself, for a server that checks a chain its own
//! way: one that never learns the challenge its app drew, which
//! [`AndroidAttest::attest`](crate::AndroidAttest::attest) asks for.
//!
//! # A description alone proves nothing
//!
//! Anybody can write a certificate that says anything, so what is read here
//! is a claim until each of these has been checked, all of which
//! [`AndroidAttest::attest`](crate::AndroidAttest::attest) checks itself:
//!
//! 1. The chain the description is read from reaches one of Google's roots
//!    ([`ANDROID_ATTESTATION_ROOTS`](crate::ANDROID_ATTESTATION_ROOTS)) at
//!    the moment it is asked of: `x509::Check`, the dates of the key's own
//!    certificate set aside, as the phone wrote them.
//! 2. No certificate of the chain is on Google's status list
//!    ([`StatusList::revokes`](crate::StatusList::revokes)): the keys of
//!    phones leak, and a leaked key signs any description.
//! 3. The key whose certificate it is signed something for this exchange.
//!    A chain is no secret, and whoever saw one can send it again. That is
//!    what the challenge is for; a server that does not know it has to have
//!    the key sign one of its own.
//! 4. [`booted_verified`](KeyDescription::booted_verified) says so, before
//!    anything the operating system wrote is believed: the packages and the
//!    signers are its word, and on an unlocked phone it says what its owner
//!    likes.
//! 5. The levels, the origin, the packages and the signers are those the
//!    server takes.
//!
//! One check is made here, since it takes the whole chain and is easily
//! forgotten: the description is the only one in the chain, as Android
//! trusts the one nearest to the root alone.
//!
//! ```
//! use jiff::Timestamp;
//! use lunarlight_crypto::Verifier;
//! use lunarlight_crypto::x509::{Certificate, Check};
//! use lunarlight_webauthn::{KeyDescription, KeyOrigin, SecurityLevel, StatusList};
//!
//! /// What the phone says of the key of `chain`, where the phone is to be
//! /// believed, for a key that has signed this server's own challenge.
//! async fn described(
//!     verifier: &impl Verifier,
//!     chain: &[Certificate],
//!     roots: &[Certificate],
//!     revoked: &StatusList,
//!     now: Timestamp,
//! ) -> Option<KeyDescription> {
//!     let check = Check::new(roots, now).ignoring_the_keys_dates();
//!     check.verify(verifier, chain).await.ok()?;
//!     if chain.iter().any(|certificate| revoked.revokes(certificate)) {
//!         return None;
//!     }
//!     let described = KeyDescription::unverified(chain).ok()?;
//!     let genuine = described.booted_verified()
//!         && described.security_level() >= SecurityLevel::TrustedEnvironment
//!         && described.hardware_origin() == Some(KeyOrigin::Generated);
//!     genuine.then_some(described)
//! }
//! ```

use lunarlight_crypto::x509::Certificate;

use crate::android_attest::{Application, SecurityLevel};
use crate::attestation::described;
use crate::error::{Error, Kind};

/// Where a key comes from, as a keystore numbers it (`KeyOrigin` of
/// Android's `KeyMint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum KeyOrigin {
    /// The keystore made it, and it was never outside.
    Generated,
    /// The keystore derived it from another key.
    Derived,
    /// It was taken in from outside, in the clear.
    Imported,
    /// The keystore did not keep where it is from.
    Unknown,
    /// It was taken in from outside, wrapped for the secure hardware.
    SecurelyImported,
}

impl KeyOrigin {
    /// Every origin, in the order Android numbers them.
    pub const ALL: [Self; 5] = [
        Self::Generated,
        Self::Derived,
        Self::Imported,
        Self::Unknown,
        Self::SecurelyImported,
    ];

    /// Its name, one in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Generated => "generated",
            Self::Derived => "derived",
            Self::Imported => "imported",
            Self::Unknown => "unknown",
            Self::SecurelyImported => "securely_imported",
        }
    }

    /// The origin the content of an `INTEGER` numbers, where there is one
    /// of that number.
    fn numbered(content: &[u8]) -> Option<Self> {
        match content {
            [number] => Self::ALL.get(usize::from(*number)).copied(),
            _ => None,
        }
    }
}

lunarlight_named::named!(KeyOrigin);

/// A package a key was made for, as the operating system names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidPackage {
    name: String,
    version: i64,
}

impl AndroidPackage {
    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its version code when the key was made.
    #[must_use]
    pub const fn version(&self) -> i64 {
        self.version
    }
}

/// What a key's certificate says of it: a claim, and no proof, until the
/// module's checks have been made of the chain it stands in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyDescription {
    challenge: Vec<u8>,
    attestation_level: SecurityLevel,
    key_level: SecurityLevel,
    hardware_origin: Option<KeyOrigin>,
    software_origin: Option<KeyOrigin>,
    all_applications: bool,
    booted_verified: bool,
    packages: Vec<AndroidPackage>,
    signers: Vec<[u8; 32]>,
}

impl KeyDescription {
    /// What the first certificate of `chain`, the key's own, says of its
    /// key. No signature, date, root or status list is asked of, as the
    /// module says: a description nobody vouches for is read like any
    /// other.
    ///
    /// # Errors
    ///
    /// [`Kind::KeyDescription`] where the key's own certificate carries no
    /// description, or one above it carries one too; where it is not
    /// written as Android writes one; and where it names an origin there is
    /// none of, the app twice, a package by what is no text, or a signer by
    /// what is no SHA-256.
    pub fn unverified(chain: &[Certificate]) -> Result<Self, Error> {
        let description = described(chain).ok_or(Kind::KeyDescription)?;
        let application = Application::named_by(&description)?.unwrap_or_default();
        let [attestation_level, key_level] = description.levels().map(SecurityLevel::numbered);
        let [software_origin, hardware_origin] = description.origins();
        let mut packages = Vec::with_capacity(application.packages.len());
        for (name, version) in application.packages {
            let name = std::str::from_utf8(name).map_err(|_| Error::new(Kind::KeyDescription))?;
            packages.push(AndroidPackage {
                name: name.to_owned(),
                version,
            });
        }
        let mut signers = Vec::with_capacity(application.digests.len());
        for digest in application.digests {
            let signer = <[u8; 32]>::try_from(digest);
            signers.push(signer.map_err(|_| Error::new(Kind::KeyDescription))?);
        }
        Ok(Self {
            challenge: description.challenge.to_vec(),
            attestation_level,
            key_level,
            hardware_origin: origin(hardware_origin)?,
            software_origin: origin(software_origin)?,
            all_applications: description.for_all_applications(),
            booted_verified: description.booted_verified(),
            packages,
            signers,
        })
    }

    /// The challenge the key was made with, whoever drew it: one the server
    /// did not draw says nothing of when the key was made.
    #[must_use]
    pub fn challenge(&self) -> &[u8] {
        &self.challenge
    }

    /// Where the attestation was made.
    #[must_use]
    pub const fn attestation_level(&self) -> SecurityLevel {
        self.attestation_level
    }

    /// Where the key is kept.
    #[must_use]
    pub const fn key_level(&self) -> SecurityLevel {
        self.key_level
    }

    /// The lower of where the attestation was made and where the key is
    /// kept, which is how far the description is to be believed.
    #[must_use]
    pub fn security_level(&self) -> SecurityLevel {
        self.attestation_level.min(self.key_level)
    }

    /// Where the key comes from, as the secure hardware says, where it
    /// does.
    #[must_use]
    pub const fn hardware_origin(&self) -> Option<KeyOrigin> {
        self.hardware_origin
    }

    /// Where the key comes from, as the operating system says, where it
    /// does.
    #[must_use]
    pub const fn software_origin(&self) -> Option<KeyOrigin> {
        self.software_origin
    }

    /// Whether any app on the phone may use the key, as either of the two
    /// says.
    #[must_use]
    pub const fn for_all_applications(&self) -> bool {
        self.all_applications
    }

    /// Whether the secure hardware says the phone's bootloader is locked
    /// and verified boot checked every stage to the key built into it. On a
    /// phone that did not, the operating system is its owner's, or an
    /// attacker's, and so are the packages and the signers it names.
    #[must_use]
    pub const fn booted_verified(&self) -> bool {
        self.booted_verified
    }

    /// The packages the key was made for, those that share its app's user,
    /// in the order they are written: the operating system's word. None
    /// where it names none.
    #[must_use]
    pub fn packages(&self) -> &[AndroidPackage] {
        &self.packages
    }

    /// The SHA-256 of each certificate those packages are signed with, in
    /// the order they are written: the operating system's word.
    #[must_use]
    pub fn signers(&self) -> &[[u8; 32]] {
        &self.signers
    }
}

/// The origin `written` numbers, where a list writes one:
/// [`Kind::KeyDescription`] where it numbers none there is.
fn origin(written: Option<&[u8]>) -> Result<Option<KeyOrigin>, Error> {
    match written.map(KeyOrigin::numbered) {
        None => Ok(None),
        Some(None) => Err(Kind::KeyDescription.into()),
        Some(known) => Ok(known),
    }
}

#[cfg(test)]
mod tests;
