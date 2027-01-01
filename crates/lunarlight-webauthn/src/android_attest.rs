//! Android's key attestation outside Web Authentication: a key an app made
//! in an Android phone's keystore, which a chain of certificates rooted in
//! Google's vouches is kept where it says and was made for the app it
//! names, checked as App Attest checks an Apple app's key.
//!
//! The chain is the one `KeyStore.getCertificateChain()` answers, the
//! key's own certificate first. Its first certificate carries the key's
//! description (extension `1.3.6.1.4.1.11129.2.1.17`), read as
//! `android-key` reads it, whose schema Android gives in "Key and ID
//! attestation"
//! (<https://source.android.com/docs/security/features/keystore/attestation>).
//! It is checked as "Verify hardware-backed key pairs with key attestation"
//! (<https://developer.android.com/privacy-and-security/security-key-attestation>)
//! asks, in this order:
//!
//! 1. the description is read, and is the only one in the chain, as one
//!    nearer to the root would be of a key that may have written this one;
//!    it names the challenge the server drew, lets no other app use the
//!    key, and says the keystore made the key rather than took it in from
//!    outside;
//! 2. the key is kept, and its attestation made, at the security level
//!    the check takes or above, the trusted environment by default, and
//!    the secure hardware itself says it made the key;
//! 3. the secure hardware's root of trust, `rootOfTrust`, says the phone's
//!    bootloader is locked and its verified boot state is `Verified`;
//! 4. the app the description names, `attestationApplicationId`, is one
//!    the check takes: a package it lists, signed by no certificate but
//!    those it lists for that package;
//! 5. no certificate of the chain is one Google's status list names,
//!    where the caller hands one over, which it fetches from
//!    <https://android.googleapis.com/attestation/status>;
//! 6. and the chain reaches one of the roots at the moment given, Google's
//!    by default, the dates of the key's own certificate set aside, as the
//!    phone wrote them.
//!
//! The app is the operating system's word: Android's keystore service, not
//! the secure hardware, writes it into the list the operating system
//! enforces. The hardware signs it as it is handed over, so on a phone
//! whose bootloader is unlocked, or whose operating system is not the one
//! its maker signed, it can name any app. The root of trust is the
//! hardware's own word on that, which is why step 3 comes before the app
//! is believed. A check that takes keys kept in software takes the
//! operating system's word on everything, and does not ask the root of
//! trust; one told to trust an unlocked or unverified phone does not
//! either, and then an app's key proves less than the app it names.
//!
//! The challenge is the caller's to draw, and to answer once. What a
//! description says of the phone's patch levels is not read.

use jiff::Timestamp;
use lunarlight_crypto::der::{self, Reader, Tag};
use lunarlight_crypto::x509::{Certificate, ChainError, MOST_CHAIN};
use lunarlight_crypto::{PublicKey, Verifier, decode_base64url};
use serde_json::{Map, Value};

use crate::attestation::{Description, Trust, X5c, certificates, described, rooted};
use crate::error::{Error, Kind};
use crate::party::{Keystore, MOST_CONFIGURATION_BYTES, Unrooted, listed_once, root, texts};
use crate::status::StatusList;

/// Google's roots of Android's key attestation, as Google publishes them at
/// <https://android.googleapis.com/attestation/root>: its RSA root, which
/// holds until 15 March 2042, and its ECDSA root on P-384, Key Attestation
/// CA1, which holds until 15 July 2035. Each is DER in base64 with padding,
/// as a configuration writes a root. A chain may end in an earlier
/// certificate of the RSA root, of the same name and key, which reaches
/// this one.
pub const ANDROID_ATTESTATION_ROOTS: [&str; 2] = [
    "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",
];

/// The members of a configuration, in the order they are read in.
const MEMBERS: [&str; 5] = [
    "apps",
    "security_level",
    "trust_unlocked_or_unverified_devices",
    "roots",
    "status_list",
];

/// The members of an app in a configuration.
const APP_MEMBERS: [&str; 2] = ["package", "signatures"];

/// Where a key is kept and its attestation made, from the least to the
/// most guarded, as a key's description numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[non_exhaustive]
pub enum SecurityLevel {
    /// The operating system, in software.
    Software,
    /// The phone's trusted execution environment.
    #[default]
    TrustedEnvironment,
    /// A secure chip of its own, `StrongBox`.
    StrongBox,
}

impl SecurityLevel {
    /// Every level, from the least to the most guarded.
    pub const ALL: [Self; 3] = [Self::Software, Self::TrustedEnvironment, Self::StrongBox];

    /// Its name in a configuration.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Software => "software",
            Self::TrustedEnvironment => "trusted_environment",
            Self::StrongBox => "strong_box",
        }
    }

    /// The level a description numbers `level`, which it reads as 0 to 2.
    pub(crate) const fn numbered(level: u8) -> Self {
        match level {
            0 => Self::Software,
            1 => Self::TrustedEnvironment,
            _ => Self::StrongBox,
        }
    }
}

lunarlight_named::named!(SecurityLevel);

/// An app a check takes: its package name, and the SHA-256 of each
/// certificate it may be signed with, the one it is signed with and any it
/// rotated from or to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidApp {
    package: String,
    signatures: Vec<[u8; 32]>,
}

impl AndroidApp {
    /// The app of `package`, signed with the certificates whose SHA-256 is
    /// one of `signatures`.
    #[must_use]
    pub fn new(package: &str, signatures: &[[u8; 32]]) -> Self {
        Self {
            package: package.to_owned(),
            signatures: signatures.to_vec(),
        }
    }

    /// Its package name.
    #[must_use]
    pub fn package(&self) -> &str {
        &self.package
    }

    /// The SHA-256 of each certificate it may be signed with.
    #[must_use]
    pub fn signatures(&self) -> &[[u8; 32]] {
        &self.signatures
    }

    /// Whether it is written as an app is: a package name of two parts or
    /// more between dots, each a letter then letters, digits and `_`, and
    /// one signature or more, each once.
    fn holds(&self) -> bool {
        let parts = self.package.split('.');
        parts.clone().count() >= 2
            && parts.clone().all(|part| {
                part.bytes()
                    .next()
                    .is_some_and(|first| first.is_ascii_alphabetic())
                    && part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            })
            && !self.signatures.is_empty()
            && listed_once(&self.signatures, |_| true)
    }
}

/// How Android's key attestations are checked: the apps taken, the least
/// security level taken, whether a phone that is unlocked or did not boot
/// verified is trusted, which it is not by default, the roots a chain must
/// reach, Google's by default, and Google's status list, where the caller
/// hands it over.
///
/// It is built once, by [`AndroidAttest::builder`] or
/// [`AndroidAttest::from_json`], and a configuration that could not hold
/// is refused then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidAttest {
    apps: Vec<AndroidApp>,
    security_level: SecurityLevel,
    trust_unlocked_or_unverified_devices: bool,
    roots: Vec<Certificate>,
    status_list: Option<StatusList>,
}

/// An Android key attestation check being configured, which
/// [`AndroidAttestBuilder::build`] checks.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct AndroidAttestBuilder {
    apps: Vec<AndroidApp>,
    security_level: SecurityLevel,
    trust_unlocked_or_unverified_devices: bool,
    roots: Option<Vec<Certificate>>,
    status_list: Option<StatusList>,
}

/// A key attested: the key, for the caller to keep under the user and the
/// phone, and what the attestation said of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidAttested {
    key: PublicKey,
    package: String,
    version: i64,
    security_level: SecurityLevel,
}

impl AndroidAttest {
    /// A check of `app`, with the defaults: the trusted environment or
    /// above, a phone locked and booted verified alone, Google's roots,
    /// [`ANDROID_ATTESTATION_ROOTS`], and no status list.
    pub fn builder(app: AndroidApp) -> AndroidAttestBuilder {
        AndroidAttestBuilder {
            apps: vec![app],
            security_level: SecurityLevel::TrustedEnvironment,
            trust_unlocked_or_unverified_devices: false,
            roots: None,
            status_list: None,
        }
    }

    /// The check a configuration's JSON describes: an object with `apps`,
    /// a list of objects of a `package` and its `signatures`, each the
    /// SHA-256 of a certificate in base64url, and, each where the default
    /// is not wanted, `security_level`, its name,
    /// `trust_unlocked_or_unverified_devices`, `true` or `false`, `roots`, a
    /// list of certificates in DER, each in base64 with its padding, and
    /// `status_list`, Google's status list as it serves it.
    ///
    /// # Errors
    ///
    /// [`Kind::Configuration`] where the JSON is longer than
    /// [`MOST_CONFIGURATION_BYTES`] or is not such an object, a member is
    /// not of its type or the security level is not one there is;
    /// [`Kind::AndroidApps`] where a signature is not 32 bytes in
    /// base64url; [`Kind::Roots`] where a root is not a certificate in
    /// base64; [`Kind::StatusList`] where the status list is not one; and
    /// whatever [`AndroidAttestBuilder::build`] refuses.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        if json.len() > MOST_CONFIGURATION_BYTES {
            return Err(Kind::Configuration.into());
        }
        let value: Value = crate::encoding::json(json).ok_or(Kind::Configuration)?;
        let members = value.as_object().ok_or(Kind::Configuration)?;
        if members.keys().any(|name| !MEMBERS.contains(&name.as_str())) {
            return Err(Kind::Configuration.into());
        }
        let listed = members
            .get("apps")
            .and_then(Value::as_array)
            .ok_or(Kind::Configuration)?;
        let mut apps = Vec::with_capacity(listed.len());
        for app in listed {
            apps.push(app_of(app.as_object().ok_or(Kind::Configuration)?)?);
        }
        let mut builder = AndroidAttestBuilder {
            apps,
            security_level: SecurityLevel::TrustedEnvironment,
            trust_unlocked_or_unverified_devices: false,
            roots: None,
            status_list: None,
        };
        if let Some(value) = members.get("security_level") {
            let name = value.as_str().ok_or(Kind::Configuration)?;
            builder =
                builder.security_level(SecurityLevel::named(name).ok_or(Kind::Configuration)?);
        }
        if let Some(value) = members.get("trust_unlocked_or_unverified_devices") {
            builder.trust_unlocked_or_unverified_devices =
                value.as_bool().ok_or(Kind::Configuration)?;
        }
        if let Some(value) = members.get("roots") {
            let mut roots = Vec::new();
            for written in texts(value)? {
                roots.push(root(written)?);
            }
            builder = builder.roots(&roots);
        }
        if let Some(value) = members.get("status_list") {
            builder = builder.status_list(StatusList::of(value)?);
        }
        builder.build()
    }

    /// The apps it takes.
    #[must_use]
    pub fn apps(&self) -> &[AndroidApp] {
        &self.apps
    }

    /// The least security level it takes.
    #[must_use]
    pub const fn security_level(&self) -> SecurityLevel {
        self.security_level
    }

    /// Whether it trusts a phone whose bootloader is unlocked or that did
    /// not boot verified.
    #[must_use]
    pub const fn trusts_unlocked_or_unverified_devices(&self) -> bool {
        self.trust_unlocked_or_unverified_devices
    }

    /// The roots a chain is checked to.
    #[must_use]
    pub fn roots(&self) -> &[Certificate] {
        &self.roots
    }

    /// Google's status list, where it was given one.
    #[must_use]
    pub const fn status_list(&self) -> Option<&StatusList> {
        self.status_list.as_ref()
    }

    /// Checks `chain`, the certificates' DER the keystore answered for a
    /// key made with `challenge`, the key's own first, at `now`, its
    /// signatures through `verifier`, and answers the key and what was
    /// said of it.
    ///
    /// It is refused by the first check it fails, in this order: the chain
    /// holds 1 to [`MOST_CHAIN`] certificates ([`Kind::Chain`]), each read
    /// ([`Kind::Certificate`]); the first alone carries a description, which
    /// names the app once at the most, names `challenge`, lets no other app
    /// use the key and says the keystore made it
    /// ([`Kind::KeyDescription`]); the key is kept at the security level
    /// taken or above ([`Kind::SecurityLevel`]); above software, unless the
    /// check trusts an unlocked or unverified phone, the secure hardware
    /// says the phone's bootloader is locked and it booted verified
    /// ([`Kind::RootOfTrust`]); the app is one taken
    /// ([`Kind::AndroidApp`]); no certificate is on the status list
    /// ([`Kind::Revoked`]); and the chain reaches a root ([`Kind::Chain`],
    /// [`Kind::NoRoot`]).
    ///
    /// # Errors
    ///
    /// The [`Kind`] of the first check that fails.
    pub async fn attest<V: Verifier + ?Sized, C: AsRef<[u8]>>(
        &self,
        verifier: &V,
        chain: &[C],
        challenge: &[u8],
        now: Timestamp,
    ) -> Result<AndroidAttested, Error> {
        let x5c = match chain {
            [] => return Err(Error::chain(ChainError::Empty)),
            _ if chain.len() > MOST_CHAIN => return Err(Error::chain(ChainError::TooLong)),
            [own, above @ ..] => X5c {
                own: own.as_ref(),
                above: above.iter().map(AsRef::as_ref).collect(),
            },
        };
        let (own, chain) = certificates(&x5c)?;
        let description = described(&chain).ok_or(Kind::KeyDescription)?;
        let application = Application::named_by(&description)?;
        if description.challenge != challenge
            || description.for_all_applications()
            || !description.generated()
        {
            return Err(Kind::KeyDescription.into());
        }
        let level = SecurityLevel::numbered(description.level());
        let guarded =
            self.security_level == SecurityLevel::Software || description.generated_in_hardware();
        if level < self.security_level || !guarded {
            return Err(Kind::SecurityLevel.into());
        }
        let vouched = self.security_level == SecurityLevel::Software
            || self.trust_unlocked_or_unverified_devices
            || description.booted_verified();
        if !vouched {
            return Err(Kind::RootOfTrust.into());
        }
        let (app, version) = application
            .and_then(|application| {
                self.apps
                    .iter()
                    .find_map(|app| application.version_of(app).map(|version| (app, version)))
            })
            .ok_or(Kind::AndroidApp)?;
        // Every certificate of the chain is held to the list, the key's own
        // among them: Google revokes a batch's key as readily as an
        // authority's.
        if let Some(list) = &self.status_list
            && chain.iter().any(|certificate| list.revokes(certificate))
        {
            return Err(Kind::Revoked.into());
        }
        let trust = Trust {
            roots: &self.roots,
            unrooted: Unrooted::Refused,
            keystore: Keystore::Hardware,
            status_list: None,
            models: None,
            now,
        };
        rooted(verifier, &trust, &chain, false).await?;
        Ok(AndroidAttested {
            key: own.key().clone(),
            package: app.package.clone(),
            version,
            security_level: level,
        })
    }
}

impl AndroidAttestBuilder {
    /// The same check, taking `app` too.
    pub fn app(mut self, app: AndroidApp) -> Self {
        self.apps.push(app);
        self
    }

    /// The same check, taking keys at `level` or above.
    pub const fn security_level(mut self, level: SecurityLevel) -> Self {
        self.security_level = level;
        self
    }

    /// The same check, taking a key from a phone whose bootloader is
    /// unlocked or that did not boot verified. Such a phone's operating
    /// system can name any app in a key's description, so a key from it
    /// does not show that the app is the one it names: take it only where
    /// a key of a genuine phone, whatever app holds it, is enough.
    pub const fn trust_unlocked_or_unverified_devices(mut self) -> Self {
        self.trust_unlocked_or_unverified_devices = true;
        self
    }

    /// The same check, its chains checked to `roots` in place of Google's.
    pub fn roots(mut self, roots: &[Certificate]) -> Self {
        self.roots = Some(roots.to_vec());
        self
    }

    /// The same check, refusing a chain `list` names a certificate of.
    pub fn status_list(mut self, list: StatusList) -> Self {
        self.status_list = Some(list);
        self
    }

    /// The check, where its configuration holds.
    ///
    /// # Errors
    ///
    /// The first of these that is wrong: [`Kind::AndroidApps`], no app is
    /// given, or one's package name is not one, it has no signature or one
    /// twice, or two apps are of one package; and [`Kind::Roots`], roots
    /// are given and are none, or one is given twice.
    pub fn build(self) -> Result<AndroidAttest, Error> {
        let packages: Vec<&str> = self.apps.iter().map(AndroidApp::package).collect();
        if self.apps.is_empty()
            || !self.apps.iter().all(AndroidApp::holds)
            || !listed_once(&packages, |_| true)
        {
            return Err(Kind::AndroidApps.into());
        }
        let roots = match self.roots {
            Some(roots) => roots,
            None => ANDROID_ATTESTATION_ROOTS
                .iter()
                .map(|written| root(written))
                .collect::<Result<_, _>>()?,
        };
        if roots.is_empty() || !listed_once(&roots, |_| true) {
            return Err(Kind::Roots.into());
        }
        Ok(AndroidAttest {
            apps: self.apps,
            security_level: self.security_level,
            trust_unlocked_or_unverified_devices: self.trust_unlocked_or_unverified_devices,
            roots,
            status_list: self.status_list,
        })
    }
}

impl AndroidAttested {
    /// The key, for the caller to keep, which checks what the app signs
    /// with it afterwards.
    #[must_use]
    pub const fn key(&self) -> &PublicKey {
        &self.key
    }

    /// The key, for the caller to keep.
    #[must_use]
    pub fn into_key(self) -> PublicKey {
        self.key
    }

    /// The package name of the app it was made for, one the check takes.
    #[must_use]
    pub fn package(&self) -> &str {
        &self.package
    }

    /// The version code of that app when the key was made.
    #[must_use]
    pub const fn version(&self) -> i64 {
        self.version
    }

    /// The lower of where the key is kept and where its attestation was
    /// made.
    #[must_use]
    pub const fn security_level(&self) -> SecurityLevel {
        self.security_level
    }
}

/// The app a configuration's object `members` describes: a `package`, a
/// text, and its `signatures`, a list of texts, each 32 bytes in base64url.
fn app_of(members: &Map<String, Value>) -> Result<AndroidApp, Error> {
    if members
        .keys()
        .any(|name| !APP_MEMBERS.contains(&name.as_str()))
    {
        return Err(Kind::Configuration.into());
    }
    let package = members
        .get("package")
        .and_then(Value::as_str)
        .ok_or(Kind::Configuration)?;
    let written = texts(members.get("signatures").ok_or(Kind::Configuration)?)?;
    let mut signatures = Vec::with_capacity(written.len());
    for signature in written {
        let bytes = decode_base64url(signature).ok_or(Kind::AndroidApps)?;
        signatures.push(<[u8; 32]>::try_from(bytes).map_err(|_| Error::new(Kind::AndroidApps))?);
    }
    Ok(AndroidApp::new(package, &signatures))
}

/// The app a key's description names, its `AttestationApplicationId`: the
/// packages that share the app's user, each with its version code, and the
/// SHA-256 of each certificate they are signed with.
#[derive(Default)]
pub(crate) struct Application<'a> {
    pub(crate) packages: Vec<(&'a [u8], i64)>,
    pub(crate) digests: Vec<&'a [u8]>,
}

impl<'a> Application<'a> {
    /// The app `description` names, where it names one.
    ///
    /// # Errors
    ///
    /// [`Kind::KeyDescription`] where it names one twice, or not as an app
    /// is written.
    pub(crate) fn named_by(description: &Description<'a>) -> Result<Option<Self>, Error> {
        match description.applications()[..] {
            [] => Ok(None),
            [named] => match Self::read(named) {
                Some(application) => Ok(Some(application)),
                None => Err(Kind::KeyDescription.into()),
            },
            _ => Err(Kind::KeyDescription.into()),
        }
    }

    /// The app `field`, a field's content, names: an `OCTET STRING` holding
    /// a `SEQUENCE` of a `SET` of packages, each a `SEQUENCE` of its name,
    /// an `OCTET STRING`, and its version, an `INTEGER`, and a `SET` of
    /// digests, each an `OCTET STRING`, and nothing else.
    fn read(field: &'a [u8]) -> Option<Self> {
        let id = der::whole(field, Tag::OCTET_STRING)?;
        let mut fields = Reader::new(der::whole(id, Tag::SEQUENCE)?);
        let mut infos = Reader::new(fields.element(Tag::SET)?);
        let mut signed = Reader::new(fields.element(Tag::SET)?);
        fields.end()?;
        let mut packages = Vec::new();
        while !infos.is_empty() {
            let mut info = Reader::new(infos.element(Tag::SEQUENCE)?);
            let name = info.element(Tag::OCTET_STRING)?;
            let version = version_code(info.element(Tag::INTEGER)?)?;
            info.end()?;
            packages.push((name, version));
        }
        let mut digests = Vec::new();
        while !signed.is_empty() {
            digests.push(signed.element(Tag::OCTET_STRING)?);
        }
        Some(Self { packages, digests })
    }

    /// The version code of `app`'s package, where it names that package
    /// and names one signature or more, each among `app`'s.
    fn version_of(&self, app: &AndroidApp) -> Option<i64> {
        let package = app.package.as_bytes();
        let (_, version) = self.packages.iter().find(|(name, _)| *name == package)?;
        let signed = !self.digests.is_empty()
            && self.digests.iter().all(|digest| {
                app.signatures
                    .iter()
                    .any(|signature| signature[..] == **digest)
            });
        signed.then_some(*version)
    }
}

/// The version code an `INTEGER`'s content writes, of 1 to 8 bytes, in
/// two's complement.
fn version_code(content: &[u8]) -> Option<i64> {
    let first = *content.first()?;
    let fill = if first & 0x80 == 0 { 0 } else { 0xff };
    let mut bytes = [fill; 8];
    let start = bytes.len().checked_sub(content.len())?;
    bytes.get_mut(start..)?.copy_from_slice(content);
    Some(i64::from_be_bytes(bytes))
}

#[cfg(test)]
mod tests;
