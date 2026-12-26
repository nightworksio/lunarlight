//! A ceremony begun: the options a browser is handed, and what the relying
//! party keeps until the browser answers.
//!
//! Nothing is kept here. The relying party stores the [`Ceremony`] where it
//! keeps what belongs to the person's session, hands it back with the
//! browser's answer, and drops it after that answer, whether it was taken
//! or refused, so that one challenge is answered once. A ceremony kept
//! where the person can change it, such as in a cookie, is sealed first,
//! with `lunarlight-crypto`'s `Sealer`.

use std::fmt;

use jiff::Timestamp;
use lunarlight_crypto::{decode_base64url, encode_base64url};
use lunarlight_rand::Random;
use serde_json::{Value, json};

use crate::error::{Error, Kind};
use crate::party::{MOST_NAME_BYTES, RelyingParty};
use crate::record::{CredentialRecord, MOST_ID_BYTES, MOST_USER_BYTES};

/// The bytes of a challenge drawn here.
pub const CHALLENGE_LENGTH: usize = 32;

/// The fewest bytes of a challenge read back: Web Authentication asks for
/// at least 16 random ones.
pub const FEWEST_CHALLENGE_BYTES: usize = 16;

/// The most bytes of a challenge read back: Web Authentication's own
/// example of ES512 is issued a challenge of 128, and relying parties
/// have issued more.
pub const MOST_CHALLENGE_BYTES: usize = 256;

/// The most seconds a ceremony may have been issued ahead of the moment it
/// is checked at: the clocks of a relying party's servers differ by a few,
/// and a ceremony issued further ahead was issued by no clock it keeps, so
/// it would stand for longer than its lifetime.
pub const MOST_SKEW: u32 = 60;

/// The most passkeys a ceremony names: a person has a few, and a list of
/// more is a list nobody chose.
pub const MOST_LISTED: usize = 64;

/// The most bytes a ceremony's JSON is read from: [`MOST_LISTED`] ids of
/// [`MOST_ID_BYTES`] each, in base64url, with room to spare.
pub const MOST_CEREMONY_BYTES: usize = 128 * 1024;

/// What a passkey is registered for: the user's handle, which the passkey
/// keeps and an assertion hands back, and the names a browser shows.
///
/// The handle is the relying party's own, at most [`MOST_USER_BYTES`]
/// random bytes and never a name or an address, since an authenticator
/// shows it to nobody but keeps it unencrypted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct User<'a> {
    id: &'a [u8],
    name: &'a str,
    display_name: &'a str,
}

impl<'a> User<'a> {
    /// The user whose handle is `id`, whose account is named `name`, such
    /// as an address, and who is shown as `display_name`.
    #[must_use]
    pub const fn new(id: &'a [u8], name: &'a str, display_name: &'a str) -> Self {
        Self {
            id,
            name,
            display_name,
        }
    }

    /// The handle: for a caller that holds it to the one the account's other
    /// passkeys were registered under, which is each record's
    /// [`user`](CredentialRecord::user).
    #[must_use]
    pub const fn id(&self) -> &'a [u8] {
        self.id
    }
}

/// Which ceremony it is, and what it holds beside the challenge.
#[derive(Clone, PartialEq, Eq)]
enum Stage {
    /// A passkey is being registered for the user of this handle.
    Registration { user: Vec<u8> },
    /// A passkey is asked for: one of these ids, or any where there are
    /// none.
    Authentication { allowed: Vec<Vec<u8>> },
}

/// A ceremony that is waiting for the browser's answer: its challenge,
/// when it was issued, and the user it registers for or the passkeys it
/// allows.
///
/// It is written as JSON, the same in every language, by
/// [`to_json`](Self::to_json), for the caller to keep, and read back by
/// [`from_json`](Self::from_json). Its `Debug` shows when it was issued and
/// which ceremony it is, and not its challenge.
#[derive(Clone, PartialEq, Eq)]
pub struct Ceremony {
    challenge: Vec<u8>,
    issued: i64,
    stage: Stage,
}

impl fmt::Debug for Ceremony {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ceremony")
            .field("registration", &self.is_registration())
            .field("issued", &self.issued)
            .finish_non_exhaustive()
    }
}

impl Ceremony {
    /// Whether it registers a passkey, and not asks for one.
    #[must_use]
    pub const fn is_registration(&self) -> bool {
        matches!(self.stage, Stage::Registration { .. })
    }

    /// When its challenge was issued, in seconds since 1970.
    #[must_use]
    pub const fn issued(&self) -> i64 {
        self.issued
    }

    /// Its challenge.
    pub(crate) fn challenge(&self) -> &[u8] {
        &self.challenge
    }

    /// The handle of the user it registers a passkey for, where it does.
    pub(crate) fn user(&self) -> Option<&[u8]> {
        match &self.stage {
            Stage::Registration { user } => Some(user),
            Stage::Authentication { .. } => None,
        }
    }

    /// The passkeys it allows, where it asks for one; none where any is
    /// taken.
    pub(crate) fn allowed(&self) -> Option<&[Vec<u8>]> {
        match &self.stage {
            Stage::Registration { .. } => None,
            Stage::Authentication { allowed } => Some(allowed),
        }
    }

    /// Whether its challenge stands at `now`: up to `lifetime` seconds
    /// after it was issued, the last of them included, and from
    /// [`MOST_SKEW`] seconds before.
    pub(crate) fn stands(&self, lifetime: u32, now: Timestamp) -> Result<(), Error> {
        let now = now.as_second();
        let ahead = self.issued > now.saturating_add(i64::from(MOST_SKEW));
        if ahead || now > self.issued.saturating_add(i64::from(lifetime)) {
            return Err(Kind::Expired.into());
        }
        Ok(())
    }

    /// The ceremony as JSON: an object of its members by name, in the
    /// order of their names, its bytes in base64url.
    #[must_use]
    pub fn to_json(&self) -> String {
        let challenge = encode_base64url(&self.challenge);
        match &self.stage {
            Stage::Registration { user } => json!({
                "challenge": challenge,
                "issued": self.issued,
                "type": "registration",
                "user": encode_base64url(user),
            }),
            Stage::Authentication { allowed } => json!({
                "allowed": allowed.iter().map(|id| encode_base64url(id)).collect::<Vec<_>>(),
                "challenge": challenge,
                "issued": self.issued,
                "type": "authentication",
            }),
        }
        .to_string()
    }

    /// The ceremony [`to_json`](Self::to_json) wrote. A member it does not
    /// write is passed over.
    ///
    /// # Errors
    ///
    /// [`Kind::Ceremony`] where the JSON is longer than
    /// [`MOST_CEREMONY_BYTES`], lacks a member or holds one that is not of
    /// its type: `issued` is an integer, written with no fraction and no
    /// exponent, of a second a timestamp holds.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        Self::read(json).ok_or_else(|| Kind::Ceremony.into())
    }

    /// The ceremony `json` writes, where it is one.
    fn read(json: &[u8]) -> Option<Self> {
        if json.len() > MOST_CEREMONY_BYTES {
            return None;
        }
        let value: Value = serde_json::from_slice(json).ok()?;
        let members = value.as_object()?;
        let challenge = decode_base64url(members.get("challenge")?.as_str()?)?;
        let issued = members
            .get("issued")?
            .as_i64()
            .filter(|issued| Timestamp::from_second(*issued).is_ok())?;
        let bytes = |value: &Value| value.as_str().and_then(decode_base64url);
        let stage = match members.get("type")?.as_str()? {
            "registration" => Stage::Registration {
                user: bytes(members.get("user")?)
                    .filter(|user| (1..=MOST_USER_BYTES).contains(&user.len()))?,
            },
            "authentication" => {
                let listed = members.get("allowed")?.as_array()?;
                if listed.len() > MOST_LISTED {
                    return None;
                }
                Stage::Authentication {
                    allowed: listed
                        .iter()
                        .map(|id| bytes(id).filter(|id| (1..=MOST_ID_BYTES).contains(&id.len())))
                        .collect::<Option<_>>()?,
                }
            }
            _ => return None,
        };
        (FEWEST_CHALLENGE_BYTES..=MOST_CHALLENGE_BYTES)
            .contains(&challenge.len())
            .then_some(Self {
                challenge,
                issued,
                stage,
            })
    }
}

/// A ceremony begun: the options to hand the browser, and the ceremony to
/// keep until it answers.
///
/// Its `Debug` shows the ceremony alone, as the ceremony shows itself: the
/// options hold its challenge, and the user's names and handle.
#[derive(Clone, PartialEq, Eq)]
pub struct Begun {
    options: String,
    ceremony: Ceremony,
}

impl fmt::Debug for Begun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Begun")
            .field("ceremony", &self.ceremony)
            .finish_non_exhaustive()
    }
}

impl Begun {
    /// The options as JSON, as the browser's
    /// `PublicKeyCredential.parseCreationOptionsFromJSON()` or
    /// `parseRequestOptionsFromJSON()` reads them.
    #[must_use]
    pub fn options(&self) -> &str {
        &self.options
    }

    /// The ceremony to keep.
    #[must_use]
    pub const fn ceremony(&self) -> &Ceremony {
        &self.ceremony
    }

    /// The options and the ceremony.
    #[must_use]
    pub fn into_parts(self) -> (String, Ceremony) {
        (self.options, self.ceremony)
    }
}

impl RelyingParty {
    /// Begins registering a passkey for `user` at `now`: a challenge drawn
    /// from `random`, and the options that ask the browser for a passkey,
    /// one none of `excluded` is on the same authenticator as.
    ///
    /// # Errors
    ///
    /// [`Kind::User`] where the user's handle is not 1 to
    /// [`MOST_USER_BYTES`] bytes or a name is longer than
    /// [`MOST_NAME_BYTES`] (the display name may be empty),
    /// [`Kind::Listed`] where more than [`MOST_LISTED`] passkeys are
    /// excluded, and [`Kind::Random`] where the host gave no random bytes.
    pub fn begin_registration<R: Random + ?Sized>(
        &self,
        random: &R,
        now: Timestamp,
        user: &User<'_>,
        excluded: &[CredentialRecord],
    ) -> Result<Begun, Error> {
        if !(1..=MOST_USER_BYTES).contains(&user.id.len())
            || user.name.is_empty()
            || user.name.len() > MOST_NAME_BYTES
            || user.display_name.len() > MOST_NAME_BYTES
        {
            return Err(Kind::User.into());
        }
        let challenge = drawn(random, excluded.len())?;
        // Unless an attestation's chain is checked, the browser is asked
        // to hand none over, which spares the person the question whether
        // to tell the relying party what their authenticator is.
        let conveyance = if self.wants_chains() {
            "direct"
        } else {
            "none"
        };
        let options = json!({
            "attestation": conveyance,
            "authenticatorSelection": {
                "requireResidentKey": self.discoverable == crate::Requirement::Required,
                "residentKey": self.discoverable.name(),
                "userVerification": self.user_verification.name(),
            },
            "challenge": encode_base64url(&challenge),
            "excludeCredentials": descriptors(excluded),
            "extensions": { "credProps": true },
            "pubKeyCredParams": self
                .algorithms
                .iter()
                .map(|number| json!({ "alg": number, "type": "public-key" }))
                .collect::<Vec<_>>(),
            "rp": { "id": self.id, "name": self.name },
            "timeout": u64::from(self.lifetime).saturating_mul(1000),
            "user": {
                "displayName": user.display_name,
                "id": encode_base64url(user.id),
                "name": user.name,
            },
        });
        Ok(Begun {
            options: options.to_string(),
            ceremony: Ceremony {
                challenge,
                issued: now.as_second(),
                stage: Stage::Registration {
                    user: user.id.to_vec(),
                },
            },
        })
    }

    /// Begins asking for a passkey at `now`: a challenge drawn from
    /// `random`, and the options that ask the browser for one of
    /// `allowed`, or, where none is named, for any passkey of this relying
    /// party the person chooses, which names its user.
    ///
    /// # Errors
    ///
    /// [`Kind::Listed`] where more than [`MOST_LISTED`] passkeys are
    /// allowed, and [`Kind::Random`] where the host gave no random bytes.
    pub fn begin_authentication<R: Random + ?Sized>(
        &self,
        random: &R,
        now: Timestamp,
        allowed: &[CredentialRecord],
    ) -> Result<Begun, Error> {
        let challenge = drawn(random, allowed.len())?;
        let options = json!({
            "allowCredentials": descriptors(allowed),
            "challenge": encode_base64url(&challenge),
            "rpId": self.id,
            "timeout": u64::from(self.lifetime).saturating_mul(1000),
            "userVerification": self.user_verification.name(),
        });
        Ok(Begun {
            options: options.to_string(),
            ceremony: Ceremony {
                challenge,
                issued: now.as_second(),
                stage: Stage::Authentication {
                    allowed: allowed.iter().map(|record| record.id.clone()).collect(),
                },
            },
        })
    }
}

/// A challenge drawn from `random`, for a ceremony that names `listed`
/// passkeys.
fn drawn<R: Random + ?Sized>(random: &R, listed: usize) -> Result<Vec<u8>, Error> {
    if listed > MOST_LISTED {
        return Err(Kind::Listed.into());
    }
    random
        .bytes(CHALLENGE_LENGTH)
        .ok()
        .filter(|bytes| bytes.len() == CHALLENGE_LENGTH)
        .ok_or_else(|| Kind::Random.into())
}

/// The passkeys of `records` as the options name each: its id, and the
/// transports it can be reached over where the browser said.
fn descriptors(records: &[CredentialRecord]) -> Vec<Value> {
    records
        .iter()
        .map(|record| {
            let mut descriptor =
                json!({ "id": encode_base64url(&record.id), "type": "public-key" });
            if !record.transports.is_empty()
                && let Some(members) = descriptor.as_object_mut()
            {
                members.insert("transports".to_owned(), json!(record.transports));
            }
            descriptor
        })
        .collect()
}

#[cfg(test)]
mod tests;
