//! A registration and an authentication checked, each in the order of Web
//! Authentication's sections 7.1 and 7.2.

use jiff::Timestamp;
use lunarlight_cbor::{Document, Limits};
use lunarlight_crypto::{Algorithm, Digest, PublicKey, Verifier};

use crate::attestation::{AttestationObject, Signed, Trust, checked, holds};
use crate::auth_data::AuthenticatorData;
use crate::ceremony::Ceremony;
use crate::client_data::{CREATE, GET};
use crate::error::{Error, Kind};
use crate::party::{Backup, Counter, Format, RelyingParty, Requirement};
use crate::record::{Attestation, CredentialRecord, MOST_ID_BYTES};
use crate::response::{AuthenticationResponse, RegistrationResponse};

/// A passkey registered: its record, for the caller to keep under the
/// user, and what the ceremony said beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    record: CredentialRecord,
    user_verified: bool,
    extensions: Option<Vec<u8>>,
}

impl Registered {
    /// The passkey's record.
    #[must_use]
    pub const fn record(&self) -> &CredentialRecord {
        &self.record
    }

    /// The record, for the caller to keep.
    #[must_use]
    pub fn into_record(self) -> CredentialRecord {
        self.record
    }

    /// Whether the authenticator verified the user.
    #[must_use]
    pub const fn user_verified(&self) -> bool {
        self.user_verified
    }

    /// What the attestation vouched for.
    #[must_use]
    pub const fn attestation(&self) -> Attestation {
        self.record.attestation
    }

    /// The extensions the authenticator answered with, a CBOR map, where it
    /// answered any. None was asked for, and one that was not is passed
    /// over, as Web Authentication has a relying party do.
    #[must_use]
    pub fn extensions(&self) -> Option<&[u8]> {
        self.extensions.as_deref()
    }
}

/// A person signed in with a passkey: its record as it is now, for the
/// caller to keep in place of the one it gave, and what the ceremony said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authenticated {
    record: CredentialRecord,
    user_verified: bool,
    counter_regressed: bool,
    extensions: Option<Vec<u8>>,
}

impl Authenticated {
    /// The passkey's record, its counter, its backup state and whether it
    /// ever verified the user brought up to date.
    #[must_use]
    pub const fn record(&self) -> &CredentialRecord {
        &self.record
    }

    /// The record, for the caller to keep.
    #[must_use]
    pub fn into_record(self) -> CredentialRecord {
        self.record
    }

    /// Whether the authenticator verified the user.
    #[must_use]
    pub const fn user_verified(&self) -> bool {
        self.user_verified
    }

    /// Whether the signature counter did not go up, which a relying party
    /// that does not refuse it is told of, as a sign that the passkey was
    /// copied.
    #[must_use]
    pub const fn counter_regressed(&self) -> bool {
        self.counter_regressed
    }

    /// The extensions the authenticator answered with, a CBOR map, where it
    /// answered any.
    #[must_use]
    pub fn extensions(&self) -> Option<&[u8]> {
        self.extensions.as_deref()
    }
}

impl RelyingParty {
    /// Checks a browser's answer to the registration `ceremony` began, at
    /// `now`, its signatures through `verifier`, and answers the passkey's
    /// record.
    ///
    /// It is refused by the first check it fails, in this order: the
    /// ceremony is a registration ([`Kind::Ceremony`]) whose challenge
    /// still stands ([`Kind::Expired`]); the client data, as
    /// [`Kind::ClientData`] to [`Kind::TopOrigin`] say; the attestation
    /// object and the authenticator data are read; the data is for this
    /// relying party's id, saw the user present, verified the user where
    /// that is required, and says nothing of a backup it cannot have or
    /// the relying party refuses; the passkey's id is at most
    /// [`MOST_ID_BYTES`] and the one the response names; its algorithm is
    /// taken and its key read; and the attestation is in a format read
    /// here, allowed, and holds, as [`Kind::AttestationStatement`] to
    /// [`Kind::NoRoot`] say, its chain checked to the roots the relying
    /// party gives for its format at `now`.
    ///
    /// # Errors
    ///
    /// The [`Kind`] of the first check that fails.
    pub async fn register<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        ceremony: &Ceremony,
        response: &RegistrationResponse,
        now: Timestamp,
    ) -> Result<Registered, Error> {
        let user = ceremony.user().ok_or(Kind::Ceremony)?;
        ceremony.stands(self.lifetime, now)?;
        self.check_client_data(&response.client_data, CREATE, ceremony.challenge())?;
        let object = AttestationObject::read(&response.attestation_object)?;
        let data = AuthenticatorData::read(&object.auth_data)?;
        let attested = *data.attested().ok_or(Kind::AuthenticatorData)?;
        self.check_flags(&data, None)?;
        if attested.id().len() > MOST_ID_BYTES || attested.id() != response.id {
            return Err(Kind::Id.into());
        }
        let algorithm = named_algorithm(attested.key());
        if let Some(number) = algorithm
            && !Algorithm::from_cose(number).is_some_and(|algorithm| self.takes(algorithm))
        {
            return Err(Kind::Algorithm.into());
        }
        let key = PublicKey::from_cose(attested.key()).map_err(Error::key)?;
        if !key.key().takes() {
            return Err(Kind::PublicKey.into());
        }
        let format = Format::named(&object.format).ok_or(Kind::UnsupportedFormat)?;
        if !self.formats.contains(&format) {
            return Err(Kind::FormatNotAllowed.into());
        }
        let client_hash = Digest::of(&response.client_data);
        let signed = Signed {
            auth_data: &object.auth_data,
            client_hash: client_hash.as_bytes(),
            rp_id_hash: data.rp_id_hash(),
            id: attested.id(),
            aaguid: attested.aaguid(),
            key: &key,
            // A key read names its algorithm, so this is never the 0 that
            // stands in for none.
            algorithm: algorithm.unwrap_or_default(),
        };
        let trust = Trust {
            roots: self.roots(format),
            unrooted: self.unrooted,
            keystore: self.keystore,
            now,
        };
        let attestation = checked(verifier, format, &object.statement, &signed, &trust).await?;
        Ok(Registered {
            record: CredentialRecord {
                id: attested.id().to_vec(),
                user: user.to_vec(),
                key: attested.key().to_vec(),
                algorithm: signed.algorithm,
                sign_count: data.sign_count(),
                uv_initialized: data.user_verified(),
                backup_eligible: data.backup_eligible(),
                backup_state: data.backup_state(),
                transports: response.transports.clone(),
                aaguid: *attested.aaguid(),
                format,
                attestation,
                discoverable: response.discoverable,
            },
            user_verified: data.user_verified(),
            extensions: data.extensions().map(<[u8]>::to_vec),
        })
    }

    /// Checks a browser's answer to the authentication `ceremony` began, at
    /// `now`, with the passkey of `record`, its signature through
    /// `verifier`, and answers the record brought up to date.
    ///
    /// It is refused by the first check it fails, in this order: the
    /// ceremony is an authentication ([`Kind::Ceremony`]) whose challenge
    /// still stands ([`Kind::Expired`]); the passkey is one it allowed and
    /// the record's ([`Kind::NotAllowed`]); the user handle is given where
    /// no passkey was named, and is the record's where it is given
    /// ([`Kind::UserHandle`]); the client data, as [`Kind::ClientData`] to
    /// [`Kind::TopOrigin`] say; the authenticator data is read, attests no
    /// passkey, is for this relying party's id, saw the user present,
    /// verified the user where that is required, and says of a backup what
    /// the passkey can have; the signature holds; and the counter went up,
    /// where one counts and the relying party refuses one that did not.
    ///
    /// # Errors
    ///
    /// The [`Kind`] of the first check that fails.
    pub async fn authenticate<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        ceremony: &Ceremony,
        response: &AuthenticationResponse,
        record: &CredentialRecord,
        now: Timestamp,
    ) -> Result<Authenticated, Error> {
        let allowed = ceremony.allowed().ok_or(Kind::Ceremony)?;
        ceremony.stands(self.lifetime, now)?;
        if response.id != record.id || !(allowed.is_empty() || allowed.contains(&response.id)) {
            return Err(Kind::NotAllowed.into());
        }
        match &response.user_handle {
            Some(handle) if *handle != record.user => return Err(Kind::UserHandle.into()),
            None if allowed.is_empty() => return Err(Kind::UserHandle.into()),
            _ => {}
        }
        self.check_client_data(&response.client_data, GET, ceremony.challenge())?;
        let data = AuthenticatorData::read(&response.authenticator_data)?;
        if data.attested().is_some() {
            return Err(Kind::AuthenticatorData.into());
        }
        self.check_flags(&data, Some(record))?;
        let key = record.public_key()?;
        let message = signed_over(&response.authenticator_data, &response.client_data);
        if !holds(
            verifier,
            key.algorithm(),
            key.key(),
            &message,
            &response.signature,
        )
        .await?
        {
            return Err(Kind::Signature.into());
        }
        // An authenticator that counts nothing writes 0 each time, and both
        // 0 is no sign of anything.
        let counted = data.sign_count() != 0 || record.sign_count != 0;
        let regressed = counted && data.sign_count() <= record.sign_count;
        if regressed && self.counter == Counter::Increasing {
            return Err(Kind::Counter.into());
        }
        let mut updated = record.clone();
        updated.sign_count = data.sign_count().max(record.sign_count);
        updated.backup_state = data.backup_state();
        updated.uv_initialized = record.uv_initialized || data.user_verified();
        Ok(Authenticated {
            record: updated,
            user_verified: data.user_verified(),
            counter_regressed: regressed,
            extensions: data.extensions().map(<[u8]>::to_vec),
        })
    }

    /// Checks the authenticator data's relying party and flags: of a
    /// registration where `record` is none, and of an assertion by the
    /// passkey of `record` where it is one.
    fn check_flags(
        &self,
        data: &AuthenticatorData<'_>,
        record: Option<&CredentialRecord>,
    ) -> Result<(), Error> {
        if data.rp_id_hash() != Digest::of(self.id.as_bytes()).as_bytes() {
            return Err(Kind::RpIdHash.into());
        }
        if !data.user_present() {
            return Err(Kind::UserPresent.into());
        }
        if self.user_verification == Requirement::Required && !data.user_verified() {
            return Err(Kind::UserVerified.into());
        }
        if data.backup_state() && !data.backup_eligible() {
            return Err(Kind::BackupState.into());
        }
        let eligible = match record {
            None => !data.backup_eligible() || self.backup == Backup::Allowed,
            Some(record) => data.backup_eligible() == record.backup_eligible,
        };
        if !eligible {
            return Err(Kind::BackupEligible.into());
        }
        Ok(())
    }
}

/// The COSE number a key's `alg` names, where the key is a CBOR map that
/// names one as an integer: read before the key itself, so that a key of
/// an algorithm the relying party does not take is refused for that.
fn named_algorithm(key: &[u8]) -> Option<i64> {
    let document = Document::read(key, Limits::new().depth(2).items(64)).ok()?;
    document.root().map()?.integer(3)?.integer()?.to_i64()
}

/// What a passkey signs: the authenticator data, then the SHA-256 of the
/// client data.
fn signed_over(auth_data: &[u8], client_data: &[u8]) -> Vec<u8> {
    [auth_data, Digest::of(client_data).as_bytes()].concat()
}

#[cfg(test)]
mod tests;
