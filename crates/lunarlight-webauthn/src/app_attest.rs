//! Apple's App Attest: a key an app made in the Secure Enclave of an
//! Apple device, which Apple vouches is a genuine instance of the app, and
//! the assertions the app signs with it afterwards.
//!
//! App Attest writes Web Authentication's shapes, an attestation object
//! and authenticator data, and checks them in its own order, which Apple
//! gives in "Validating apps that connect to your server"
//! (<https://developer.apple.com/documentation/devicecheck/validating-apps-that-connect-to-your-server>).
//! An attestation is checked in that order, after it is read whole:
//!
//! 1. the credential certificate and the authorities above it, `x5c`, are
//!    a chain to Apple's App Attestation Root CA at the moment of checking;
//! 2. to 4. the certificate's extension `1.2.840.113635.100.8.2` names the
//!    nonce, the SHA-256 of the authenticator data and of the client data's
//!    hash;
//! 5. the SHA-256 of the certificate's key, a P-256 point uncompressed, is
//!    the key id, and the one the app named where it named one;
//! 6. the authenticator data's RP ID hash is the SHA-256 of an App ID the
//!    check takes;
//! 7. its counter is 0;
//! 8. its AAGUID names an environment the check takes, `appattest` and
//!    seven zeros for production and `appattestdevelop` for development;
//! 9. and its credential id is the key id.
//!
//! Apple's own sample of an attestation, in its "Attestation object
//! validation guide"
//! (<https://developer.apple.com/documentation/devicecheck/attestation-object-validation-guide>),
//! is among the vectors.
//!
//! An assertion is checked as the same page says: the signature is the
//! key's, ECDSA on P-256 over SHA-256, of the nonce, the SHA-256 of the
//! authenticator data and the client data's hash; the RP ID hash is that
//! of the key's App ID, which the check still takes, in an environment it
//! still takes; and the counter went up from the one the key was last left
//! at.
//!
//! The client data's hash is the one the app handed to
//! `attestKey(_:clientDataHash:)` or `generateAssertion(_:clientDataHash:)`:
//! Apple has the app hash the server's challenge, or the request it signs,
//! with SHA-256, and its sample hands over the challenge itself, so the
//! caller, who knows which, hands the hash over as the app made it. That
//! the challenge was the one drawn, and is answered once, is the caller's
//! to keep, as Apple's step 6 of an assertion says.
//!
//! Since 2025 an attestation's and an assertion's authenticator data carry
//! two extensions after the attested data, without the flag that says
//! extensions follow: `apple_validation_category_01`, how the app was
//! distributed, four bytes of a number written little-endian, and
//! `apple_bundle_version_01`, the version of the app, a text. Each is
//! answered where it is written, for the caller to judge, as Apple leaves
//! which to take to the server. Older data carries neither.
//!
//! An App ID is a Team ID of ten capital letters and digits, a dot and the
//! app's bundle ID. An app for macOS is named by its code-signing
//! requirement in place of its bundle ID, and its key by an access policy
//! Apple asks the server to hold to a value of its own, so neither is read
//! here: no App ID a check takes is written as such a requirement.

use jiff::Timestamp;
use lunarlight_cbor::{Document, Item, Limits};
use lunarlight_crypto::x509::Certificate;
use lunarlight_crypto::{Algorithm, Curve, Digest, Material, Verifier};
use serde_json::Value;

use crate::attestation::{
    AttestationObject, NONCE, Trust, X5c, certificates, chain, holds, nonce, rooted,
};
use crate::auth_data::AuthenticatorData;
use crate::error::{Error, Kind};
use crate::party::{Keystore, MOST_CONFIGURATION_BYTES, Unrooted, listed_once, root, texts};

mod key;

pub use key::AppKey;

/// The most bytes of an App ID: a Team ID, a dot, and a bundle ID of at
/// most 244 bytes, room for any bundle ID an app is given.
pub const MOST_APP_ID_BYTES: usize = 255;

/// Apple App Attestation Root CA, the root every App Attest chain reaches,
/// as Apple publishes it at
/// <https://www.apple.com/certificateauthority/Apple_App_Attestation_Root_CA.pem>:
/// DER in base64 with padding, as a configuration writes a root. It holds
/// until 15 March 2045.
pub const APP_ATTESTATION_ROOT: &str = "MIICITCCAaegAwIBAgIQC/O+DvHN0uD7jG5yH2IXmDAKBggqhkjOPQQDAzBSMSYwJAYDVQQDDB1BcHBsZSBBcHAgQXR0ZXN0YXRpb24gUm9vdCBDQTETMBEGA1UECgwKQXBwbGUgSW5jLjETMBEGA1UECAwKQ2FsaWZvcm5pYTAeFw0yMDAzMTgxODMyNTNaFw00NTAzMTUwMDAwMDBaMFIxJjAkBgNVBAMMHUFwcGxlIEFwcCBBdHRlc3RhdGlvbiBSb290IENBMRMwEQYDVQQKDApBcHBsZSBJbmMuMRMwEQYDVQQIDApDYWxpZm9ybmlhMHYwEAYHKoZIzj0CAQYFK4EEACIDYgAERTHhmLW07ATaFQIEVwTtT4dyctdhNbJhFs/Ii2FdCgAHGbpphY3+d8qjuDngIN3WVhQUBHAoMeQ/cLiP1sOUtgjqK9auYen1mMEvRq9Sk3Jm5X8U62H+xTD3FE9TgS41o0IwQDAPBgNVHRMBAf8EBTADAQH/MB0GA1UdDgQWBBSskRBTM72+aEH/pwyp5frq5eWKoTAOBgNVHQ8BAf8EBAMCAQYwCgYIKoZIzj0EAwMDaAAwZQIwQgFGnByvsiVbpTKwSga0kP0e8EeDS4+sQmTvb7vn53O5+FRXgeLhpJ06ysC5PrOyAjEAp5U4xDgEgllF7En3VcE3iexZZtKeYnpqtijVoyFraWVIyd/dganmrduC1bmTBGwD";

/// The format an App Attest attestation object names.
const FORMAT: &str = "apple-appattest";

/// The extension naming how the app was distributed.
const CATEGORY: &str = "apple_validation_category_01";

/// The extension naming the app's version.
const APP_VERSION: &str = "apple_bundle_version_01";

/// The members of a configuration, in the order they are read in.
const MEMBERS: [&str; 3] = ["app_ids", "environments", "roots"];

/// Which of App Attest's two environments a key was made in, as the app's
/// entitlement chose: development while the app is built, production once
/// it is distributed. A key of one is never taken in the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Environment {
    /// An app distributed through the App Store, `TestFlight` or by an
    /// enterprise.
    #[default]
    Production,
    /// An app built and signed for development.
    Development,
}

impl Environment {
    /// Every environment.
    pub const ALL: [Self; 2] = [Self::Production, Self::Development];

    /// Its name in a configuration and in a key.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Production => "production",
            Self::Development => "development",
        }
    }

    /// The AAGUID the authenticator data names it by.
    const fn aaguid(self) -> &'static [u8; 16] {
        match self {
            Self::Production => b"appattest\0\0\0\0\0\0\0",
            Self::Development => b"appattestdevelop",
        }
    }
}

lunarlight_named::named!(Environment);

/// How App Attest's attestations and assertions are checked: the App IDs
/// of the apps taken, the environments taken, and the roots a chain must
/// reach, Apple's by default.
///
/// It is built once, by [`AppAttest::builder`] or [`AppAttest::from_json`],
/// and a configuration that could not hold is refused then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAttest {
    app_ids: Vec<String>,
    environments: Vec<Environment>,
    roots: Vec<Certificate>,
}

/// An App Attest check being configured, which
/// [`AppAttestBuilder::build`] checks.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct AppAttestBuilder {
    app_ids: Vec<String>,
    environments: Vec<Environment>,
    roots: Option<Vec<Certificate>>,
}

/// An app's key attested: the key, for the caller to keep under the user
/// and the device, and what the attestation said beside it.
#[derive(Clone, PartialEq, Eq)]
pub struct AppAttested {
    key: AppKey,
    receipt: Vec<u8>,
    launched: Launched,
}

/// An assertion taken: the key with its counter brought up to date, for
/// the caller to keep in place of the one it gave, and what the assertion
/// said beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAsserted {
    key: AppKey,
    launched: Launched,
}

/// What the extensions of App Attest's authenticator data say of the app,
/// where they say it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Launched {
    category: Option<u32>,
    version: Option<String>,
}

impl AppAttest {
    /// A check of the app of `app_id`, its Team ID, a dot and its bundle
    /// ID, with the defaults: production alone, and Apple's root,
    /// [`APP_ATTESTATION_ROOT`].
    pub fn builder(app_id: &str) -> AppAttestBuilder {
        AppAttestBuilder {
            app_ids: vec![app_id.to_owned()],
            environments: vec![Environment::Production],
            roots: None,
        }
    }

    /// The check a configuration's JSON describes: an object with
    /// `app_ids`, a list of App IDs, and, each where the default is not
    /// wanted, `environments`, a list of their names, and `roots`, a list
    /// of certificates in DER, each in base64 with its padding.
    ///
    /// # Errors
    ///
    /// [`Kind::Configuration`] where the JSON is longer than
    /// [`MOST_CONFIGURATION_BYTES`] or is not such an object, a member is
    /// not of its type or an environment is not one there is;
    /// [`Kind::Roots`] where a root is not a certificate in base64; and
    /// whatever [`AppAttestBuilder::build`] refuses.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        if json.len() > MOST_CONFIGURATION_BYTES {
            return Err(Kind::Configuration.into());
        }
        let value: Value =
            serde_json::from_slice(json).map_err(|_| Error::new(Kind::Configuration))?;
        let members = value.as_object().ok_or(Kind::Configuration)?;
        if members.keys().any(|name| !MEMBERS.contains(&name.as_str())) {
            return Err(Kind::Configuration.into());
        }
        let app_ids = texts(members.get("app_ids").ok_or(Kind::Configuration)?)?;
        let mut builder = AppAttestBuilder {
            app_ids: app_ids.into_iter().map(str::to_owned).collect(),
            environments: vec![Environment::Production],
            roots: None,
        };
        if let Some(value) = members.get("environments") {
            let mut environments = Vec::new();
            for name in texts(value)? {
                environments.push(Environment::named(name).ok_or(Kind::Configuration)?);
            }
            builder = builder.environments(&environments);
        }
        if let Some(value) = members.get("roots") {
            let mut roots = Vec::new();
            for written in texts(value)? {
                roots.push(root(written)?);
            }
            builder = builder.roots(&roots);
        }
        builder.build()
    }

    /// The App IDs of the apps it takes.
    #[must_use]
    pub fn app_ids(&self) -> &[String] {
        &self.app_ids
    }

    /// The environments it takes.
    #[must_use]
    pub fn environments(&self) -> &[Environment] {
        &self.environments
    }

    /// The roots a chain is checked to.
    #[must_use]
    pub fn roots(&self) -> &[Certificate] {
        &self.roots
    }

    /// Checks `attestation`, the attestation object an app's
    /// `attestKey(_:clientDataHash:)` made over `client_data_hash`, at
    /// `now`, its chain's signatures through `verifier`, and answers the
    /// key.
    ///
    /// `key_id` is the id the app named its key by, where it sent one
    /// beside the attestation. Apple's steps 5 and 9 hold the key Apple
    /// certified and the credential id to it. With none, the two are held
    /// to each other: the id is the SHA-256 of the certified key's point,
    /// which the certificate itself says, so an app that sent the
    /// attestation alone is told nothing it did not vouch for, and the
    /// caller keeps the id the answer names.
    ///
    /// It is read before it is checked: the attestation object
    /// ([`Kind::AttestationObject`]) of the format `apple-appattest`
    /// ([`Kind::UnsupportedFormat`]), its statement of `x5c`, 1 to
    /// [`MOST_CHAIN`](lunarlight_crypto::x509::MOST_CHAIN) certificates, and `receipt`, bytes, and nothing else
    /// ([`Kind::AttestationStatement`]), and its authenticator data, which
    /// attests a key ([`Kind::AuthenticatorData`]). It is then checked in
    /// Apple's order: the certificates are read ([`Kind::Certificate`]) and
    /// are a chain to the roots ([`Kind::Chain`], [`Kind::NoRoot`]); the
    /// certificate names the nonce ([`Kind::Nonce`]); its key is the key
    /// id's ([`Kind::KeyId`]); the data is of an App ID taken
    /// ([`Kind::RpIdHash`]); its counter is 0 ([`Kind::Counter`]); its
    /// environment is taken ([`Kind::Environment`]); and its credential
    /// id is the key id ([`Kind::KeyId`]).
    ///
    /// # Errors
    ///
    /// The [`Kind`] of the first check that fails. A verifier that would
    /// not check a certificate's signature leaves the chain unchecked, so
    /// it is refused as [`Kind::Chain`].
    pub async fn attest<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        key_id: Option<&[u8]>,
        attestation: &[u8],
        client_data_hash: &[u8],
        now: Timestamp,
    ) -> Result<AppAttested, Error> {
        let object = AttestationObject::read(attestation)?;
        if object.format != FORMAT {
            return Err(Kind::UnsupportedFormat.into());
        }
        let document = Document::read(&object.statement, Limits::new())
            .map_err(|_| Error::new(Kind::AttestationStatement))?;
        let (x5c, receipt) = statement(&document.root())?;
        let data = AuthenticatorData::read_unflagged(&object.auth_data)?;
        let attested = *data.attested().ok_or(Kind::AuthenticatorData)?;
        let launched = Launched::read(data.extensions())?;
        let (credential, chain) = certificates(&x5c)?;
        let trust = Trust {
            roots: &self.roots,
            unrooted: Unrooted::Refused,
            keystore: Keystore::Hardware,
            status_list: None,
            models: None,
            now,
        };
        rooted(verifier, &trust, &chain, true).await?;
        let expected = Digest::of([object.auth_data.as_slice(), client_data_hash].concat());
        let named = credential
            .extension(NONCE)
            .and_then(|extension| nonce(extension.value()));
        if named != Some(&expected.as_bytes()[..]) {
            return Err(Kind::Nonce.into());
        }
        let Material::Ec {
            curve: Curve::P256,
            point,
        } = credential.key().material()
        else {
            return Err(Kind::KeyId.into());
        };
        let id = Digest::of(point);
        if key_id.is_some_and(|named| *named != id.as_bytes()[..]) {
            return Err(Kind::KeyId.into());
        }
        let app_id = self
            .app_ids
            .iter()
            .find(|app_id| data.rp_id_hash() == Digest::of(app_id.as_bytes()).as_bytes())
            .ok_or(Kind::RpIdHash)?;
        if data.sign_count() != 0 {
            return Err(Kind::Counter.into());
        }
        let environment = self
            .environments
            .iter()
            .copied()
            .find(|environment| environment.aaguid() == attested.aaguid())
            .ok_or(Kind::Environment)?;
        if attested.id() != id.as_bytes() {
            return Err(Kind::KeyId.into());
        }
        Ok(AppAttested {
            key: AppKey::new(
                *id.as_bytes(),
                point,
                credential.key().clone(),
                app_id,
                environment,
            ),
            receipt: receipt.to_vec(),
            launched,
        })
    }

    /// Checks `assertion`, what an app's
    /// `generateAssertion(_:clientDataHash:)` made with `key` over
    /// `client_data_hash`, its signature through `verifier`, and answers
    /// the key with its counter brought up to date.
    ///
    /// It is refused by the first check it fails, in this order: the
    /// assertion is a CBOR map of `signature` and `authenticatorData`,
    /// each bytes, and nothing else ([`Kind::Assertion`]); the
    /// authenticator data attests no key ([`Kind::AuthenticatorData`]);
    /// the signature holds ([`Kind::Signature`]); the data is of the key's
    /// App ID, which this check takes ([`Kind::RpIdHash`]); the key's
    /// environment is taken ([`Kind::Environment`]); and the counter went
    /// up ([`Kind::Counter`]).
    ///
    /// # Errors
    ///
    /// The [`Kind`] of the first check that fails, and
    /// [`Kind::Unverifiable`] where the verifier would not check the
    /// signature.
    pub async fn assert<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        key: &AppKey,
        assertion: &[u8],
        client_data_hash: &[u8],
    ) -> Result<AppAsserted, Error> {
        let (signature, auth_data) = read_assertion(assertion)?;
        let data = AuthenticatorData::read_unflagged(&auth_data)?;
        if data.attested().is_some() {
            return Err(Kind::AuthenticatorData.into());
        }
        let launched = Launched::read(data.extensions())?;
        let nonce = Digest::of([auth_data.as_slice(), client_data_hash].concat());
        let algorithm = Algorithm::EcdsaP256Sha256;
        if !holds(
            verifier,
            algorithm,
            key.public_key(),
            nonce.as_bytes(),
            &signature,
        )
        .await?
        {
            return Err(Kind::Signature.into());
        }
        let taken = self.app_ids.iter().any(|app_id| app_id == key.app_id());
        if !taken || data.rp_id_hash() != Digest::of(key.app_id().as_bytes()).as_bytes() {
            return Err(Kind::RpIdHash.into());
        }
        if !self.environments.contains(&key.environment()) {
            return Err(Kind::Environment.into());
        }
        if data.sign_count() <= key.counter() {
            return Err(Kind::Counter.into());
        }
        Ok(AppAsserted {
            key: key.counted(data.sign_count()),
            launched,
        })
    }
}

impl AppAttestBuilder {
    /// The same check, taking the app of `app_id` too.
    pub fn app_id(mut self, app_id: &str) -> Self {
        self.app_ids.push(app_id.to_owned());
        self
    }

    /// The same check, taking keys of `environments` alone.
    pub fn environments(mut self, environments: &[Environment]) -> Self {
        environments.clone_into(&mut self.environments);
        self
    }

    /// The same check, its chains checked to `roots` in place of Apple's.
    pub fn roots(mut self, roots: &[Certificate]) -> Self {
        self.roots = Some(roots.to_vec());
        self
    }

    /// The check, where its configuration holds.
    ///
    /// # Errors
    ///
    /// The first of these that is wrong: [`Kind::AppId`], no App ID is
    /// given, or one is not a Team ID, a dot and a bundle ID or is given
    /// twice; [`Kind::Configuration`], no environment is given, or one is
    /// given twice; and [`Kind::Roots`], roots are given and are none, or
    /// one is given twice.
    pub fn build(self) -> Result<AppAttest, Error> {
        if self.app_ids.is_empty() || !listed_once(&self.app_ids, |app_id| is_app_id(app_id)) {
            return Err(Kind::AppId.into());
        }
        if self.environments.is_empty() || !listed_once(&self.environments, |_| true) {
            return Err(Kind::Configuration.into());
        }
        let roots = match self.roots {
            Some(roots) => roots,
            None => vec![root(APP_ATTESTATION_ROOT)?],
        };
        if roots.is_empty() || !listed_once(&roots, |_| true) {
            return Err(Kind::Roots.into());
        }
        Ok(AppAttest {
            app_ids: self.app_ids,
            environments: self.environments,
            roots,
        })
    }
}

impl AppAttested {
    /// The app's key, for the caller to keep.
    #[must_use]
    pub const fn key(&self) -> &AppKey {
        &self.key
    }

    /// The key, for the caller to keep.
    #[must_use]
    pub fn into_key(self) -> AppKey {
        self.key
    }

    /// The receipt Apple wrote beside the attestation, which the caller
    /// hands back to Apple to learn how many keys the device has attested,
    /// a sign of a device that serves many copies of the app.
    #[must_use]
    pub fn receipt(&self) -> &[u8] {
        &self.receipt
    }

    /// How the app was distributed, as Apple numbers it, where the
    /// authenticator data says: 4 through the App Store, 2 through
    /// `TestFlight`, 3 signed for development, and others.
    #[must_use]
    pub const fn validation_category(&self) -> Option<u32> {
        self.launched.category
    }

    /// The app's version, where the authenticator data says.
    #[must_use]
    pub fn bundle_version(&self) -> Option<&str> {
        self.launched.version.as_deref()
    }
}

/// Shows the key and how long the receipt is: a receipt is a few kilobytes
/// a reader of a log has no use for.
impl std::fmt::Debug for AppAttested {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppAttested")
            .field("key", &self.key)
            .field("receipt", &self.receipt.len())
            .field("launched", &self.launched)
            .finish()
    }
}

impl AppAsserted {
    /// The key, its counter brought up to date.
    #[must_use]
    pub const fn key(&self) -> &AppKey {
        &self.key
    }

    /// The key, for the caller to keep in place of the one it gave.
    #[must_use]
    pub fn into_key(self) -> AppKey {
        self.key
    }

    /// How the app was distributed, as Apple numbers it, where the
    /// authenticator data says.
    #[must_use]
    pub const fn validation_category(&self) -> Option<u32> {
        self.launched.category
    }

    /// The app's version, where the authenticator data says.
    #[must_use]
    pub fn bundle_version(&self) -> Option<&str> {
        self.launched.version.as_deref()
    }
}

impl Launched {
    /// What `extensions`, a CBOR map named by texts, say of the app, where
    /// any are written: the category four bytes, the version a text, and
    /// the others passed over.
    fn read(extensions: Option<&[u8]>) -> Result<Self, Error> {
        let mut launched = Self::default();
        let Some(extensions) = extensions else {
            return Ok(launched);
        };
        let document = Document::read(extensions, Limits::new())
            .map_err(|_| Error::new(Kind::AuthenticatorData))?;
        let members = document.root().map().ok_or(Kind::AuthenticatorData)?;
        for (name, value) in members {
            match name.text() {
                Some(CATEGORY) => {
                    let bytes = value.bytes().ok_or(Kind::AuthenticatorData)?;
                    let bytes = <[u8; 4]>::try_from(bytes)
                        .map_err(|_| Error::new(Kind::AuthenticatorData))?;
                    launched.category = Some(u32::from_le_bytes(bytes));
                }
                Some(APP_VERSION) => {
                    let version = value.text().ok_or(Kind::AuthenticatorData)?;
                    launched.version = Some(version.to_owned());
                }
                _ => {}
            }
        }
        Ok(launched)
    }
}

/// The certificates and the receipt an App Attest statement, `statement`,
/// holds: a map of `x5c`, 1 to [`MOST_CHAIN`](lunarlight_crypto::x509::MOST_CHAIN) certificates' bytes read as
/// every statement's are, the credential certificate first, and
/// `receipt`, bytes, each once and nothing else.
fn statement<'d>(statement: &Item<'d>) -> Result<(X5c<'d>, &'d [u8]), Error> {
    let members = statement.map().ok_or(Kind::AttestationStatement)?;
    let (mut x5c, mut receipt) = (None, None);
    for (name, value) in members {
        match name.text() {
            Some("x5c") => x5c = Some(chain(&value).ok_or(Kind::AttestationStatement)?),
            Some("receipt") => receipt = Some(value.bytes().ok_or(Kind::AttestationStatement)?),
            _ => return Err(Kind::AttestationStatement.into()),
        }
    }
    x5c.zip(receipt)
        .ok_or_else(|| Kind::AttestationStatement.into())
}

/// The signature and the authenticator data an assertion holds: a CBOR map
/// of `signature` and `authenticatorData`, each bytes, each once and
/// nothing else, and nothing after it.
fn read_assertion(assertion: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Error> {
    let document =
        Document::read(assertion, Limits::new()).map_err(|_| Error::new(Kind::Assertion))?;
    let members = document.root().map().ok_or(Kind::Assertion)?;
    let (mut signature, mut auth_data) = (None, None);
    for (name, value) in members {
        let bytes = value.bytes().map(<[u8]>::to_vec);
        match name.text() {
            Some("signature") => signature = bytes,
            Some("authenticatorData") => auth_data = bytes,
            _ => return Err(Kind::Assertion.into()),
        }
    }
    signature
        .zip(auth_data)
        .ok_or_else(|| Kind::Assertion.into())
}

/// Whether `app_id` is written as an App ID is: a Team ID of ten capital
/// letters and digits, a dot, and a bundle ID of parts of letters, digits
/// and hyphens between dots, at most [`MOST_APP_ID_BYTES`] in all.
fn is_app_id(app_id: &str) -> bool {
    let Some((team, bundle)) = app_id.split_once('.') else {
        return false;
    };
    app_id.len() <= MOST_APP_ID_BYTES
        && team.len() == 10
        && team
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        && bundle.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

#[cfg(test)]
mod tests;
