//! Passkeys on the server: a registration and an authentication, each
//! begun with a challenge drawn from random bytes the host hands, and
//! finished against the ceremony it began, every signature checked by the
//! pure implementation of `crypto`'s port, which answers at once.
//!
//! A relying party's configuration, a ceremony, a credential record and a
//! browser's response each cross as the JSON text the crate reads and
//! writes, held as a string, so what is kept is written byte for byte as
//! the crate writes it. `now` is a moment in milliseconds since 1970, as a
//! host's date gives it. A user's handle and an authenticator's extensions
//! cross as lists of bytes.
//!
//! ```text
//! begin_registration    { "configuration", "now", "user", "excluded" }, random
//! begin_authentication  { "configuration", "now", "allowed" }, random
//! finish_registration   { "configuration", "ceremony", "response", "now" }
//! finish_authentication { "configuration", "ceremony", "response", "record", "now" }
//! ```
//!
//! `user` is `{ "id", "name", "display_name" }`, the handle a list of
//! bytes; `excluded` and `allowed` are lists of records. A ceremony begun
//! answers `{ "options", "ceremony" }`, the options the browser is handed
//! as their JSON text. A registration answers `{ "record",
//! "user_verified", "extensions" }` and an authentication `{ "record",
//! "user_verified", "counter_regressed", "extensions" }`, the extensions a
//! list of bytes or `null`. [`configuration`], [`record`] and
//! [`ceremony`] read one of each, and the latter two answer it written
//! again.
//!
//! Each refusal is a [`Failure`] of the kind of `lunarlight_webauthn::Kind`,
//! in the order a ceremony is checked in, and a request that cannot be
//! read is one of kind `request`. The models a configuration names cross in
//! it. Apple's App Attest, Android's key attestation and the metadata models
//! are read from are not carried: a package checks them with its own code.

use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_webauthn::{
    AuthenticationResponse, Ceremony, CredentialRecord, Error, RegistrationResponse, RelyingParty,
    User,
};
use serde::{Deserialize, Serialize};

use crate::failure::{Failure, Kinded, at_once, read, written};
use crate::handed::Handed;

/// A user a passkey is registered for, as JSON writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Person {
    id: Vec<u8>,
    name: String,
    display_name: String,
}

/// A registration to begin.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registering {
    configuration: String,
    now: i64,
    user: Person,
    #[serde(default)]
    excluded: Vec<String>,
}

/// An authentication to begin.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Authenticating {
    configuration: String,
    now: i64,
    #[serde(default)]
    allowed: Vec<String>,
}

/// A registration's response to check against the ceremony it answers.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registration {
    configuration: String,
    ceremony: String,
    response: String,
    now: i64,
}

/// An authentication's response to check against the ceremony it answers,
/// with the record of the passkey it names.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Authentication {
    configuration: String,
    ceremony: String,
    response: String,
    record: String,
    now: i64,
}

/// A ceremony begun: the options the browser is handed, and the ceremony
/// the caller keeps until the browser answers.
#[derive(Serialize)]
struct Begun {
    options: String,
    ceremony: String,
}

/// A passkey registered.
#[derive(Serialize)]
struct Registered {
    record: String,
    user_verified: bool,
    extensions: Option<Vec<u8>>,
}

/// A person signed in with a passkey.
#[derive(Serialize)]
struct Authenticated {
    record: String,
    user_verified: bool,
    counter_regressed: bool,
    extensions: Option<Vec<u8>>,
}

impl Kinded for Error {
    fn kind(&self) -> &'static str {
        Error::kind(self)
    }
}

/// The moment `now` names, in milliseconds since 1970.
fn moment(now: i64) -> Result<Timestamp, Failure> {
    Timestamp::from_millisecond(now)
        .map_err(|_| Failure::new(Failure::REQUEST, "now is no moment a timestamp holds"))
}

/// The relying party the configuration's JSON text describes.
fn party(configuration: &str) -> Result<RelyingParty, Failure> {
    RelyingParty::from_json(configuration.as_bytes()).map_err(|error| Failure::of(&error))
}

/// The records `written` writes, each as its JSON text.
fn records(written: &[String]) -> Result<Vec<CredentialRecord>, Failure> {
    written
        .iter()
        .map(|record| {
            CredentialRecord::from_json(record.as_bytes()).map_err(|error| Failure::of(&error))
        })
        .collect()
}

/// `begun` as the host is handed it.
fn handed_out(begun: lunarlight_webauthn::Begun) -> String {
    let (options, ceremony) = begun.into_parts();
    written(&Begun {
        options,
        ceremony: ceremony.to_json(),
    })
}

/// Whether the configuration's JSON text describes a relying party that
/// can hold.
///
/// # Errors
///
/// A [`Failure`] of the kind of the first setting that cannot hold.
pub fn configuration(configuration: &str) -> Result<(), Failure> {
    party(configuration).map(|_| ())
}

/// The registration `request` describes begun, its challenge drawn from
/// `random`, as `{ "options", "ceremony" }`.
///
/// # Errors
///
/// A [`Failure`] of kind `configuration` or another of a setting, `user`,
/// `listed`, or `random` where `random` holds too few bytes; or of kind
/// `request` where `request` cannot be read.
pub fn begin_registration(request: &str, random: &[u8]) -> Result<String, Failure> {
    let asked: Registering = read(request)?;
    let party = party(&asked.configuration)?;
    let excluded = records(&asked.excluded)?;
    let user = User::new(&asked.user.id, &asked.user.name, &asked.user.display_name);
    let begun = party
        .begin_registration(&Handed::new(random), moment(asked.now)?, &user, &excluded)
        .map_err(|error| Failure::of(&error))?;
    Ok(handed_out(begun))
}

/// The authentication `request` describes begun, its challenge drawn from
/// `random`, as `{ "options", "ceremony" }`.
///
/// # Errors
///
/// A [`Failure`] as [`begin_registration`] has, but of `user`.
pub fn begin_authentication(request: &str, random: &[u8]) -> Result<String, Failure> {
    let asked: Authenticating = read(request)?;
    let party = party(&asked.configuration)?;
    let allowed = records(&asked.allowed)?;
    let begun = party
        .begin_authentication(&Handed::new(random), moment(asked.now)?, &allowed)
        .map_err(|error| Failure::of(&error))?;
    Ok(handed_out(begun))
}

/// The browser's response to the registration `request` names, checked
/// against its ceremony, as `{ "record", "user_verified", "extensions" }`.
///
/// # Errors
///
/// A [`Failure`] of the kind of the first check that fails, in the order
/// `RelyingParty::register` checks, or of kind `request`.
pub fn finish_registration(request: &str) -> Result<String, Failure> {
    let asked: Registration = read(request)?;
    let party = party(&asked.configuration)?;
    let ceremony =
        Ceremony::from_json(asked.ceremony.as_bytes()).map_err(|error| Failure::of(&error))?;
    let response = RegistrationResponse::from_json(asked.response.as_bytes())
        .map_err(|error| Failure::of(&error))?;
    let verifier = RustCrypto::verifying();
    let registered = at_once(
        party.register(&verifier, &ceremony, &response, moment(asked.now)?),
        |error| Failure::of(&error),
    )?;
    Ok(written(&Registered {
        record: registered.record().to_json(),
        user_verified: registered.user_verified(),
        extensions: registered.extensions().map(<[u8]>::to_vec),
    }))
}

/// The browser's response to the authentication `request` names, checked
/// against its ceremony with the passkey of its record, as `{ "record",
/// "user_verified", "counter_regressed", "extensions" }`, the record
/// brought up to date for the caller to keep in its place.
///
/// # Errors
///
/// A [`Failure`] of the kind of the first check that fails, in the order
/// `RelyingParty::authenticate` checks, or of kind `request`.
pub fn finish_authentication(request: &str) -> Result<String, Failure> {
    let asked: Authentication = read(request)?;
    let party = party(&asked.configuration)?;
    let ceremony =
        Ceremony::from_json(asked.ceremony.as_bytes()).map_err(|error| Failure::of(&error))?;
    let response = AuthenticationResponse::from_json(asked.response.as_bytes())
        .map_err(|error| Failure::of(&error))?;
    let record = CredentialRecord::from_json(asked.record.as_bytes())
        .map_err(|error| Failure::of(&error))?;
    let verifier = RustCrypto::verifying();
    let signed_in = at_once(
        party.authenticate(&verifier, &ceremony, &response, &record, moment(asked.now)?),
        |error| Failure::of(&error),
    )?;
    Ok(written(&Authenticated {
        record: signed_in.record().to_json(),
        user_verified: signed_in.user_verified(),
        counter_regressed: signed_in.counter_regressed(),
        extensions: signed_in.extensions().map(<[u8]>::to_vec),
    }))
}

/// The credential record `json` writes, read and written again as the
/// crate writes it.
///
/// # Errors
///
/// A [`Failure`] of kind `record` where it is not one.
pub fn record(json: &str) -> Result<String, Failure> {
    CredentialRecord::from_json(json.as_bytes())
        .map(|record| record.to_json())
        .map_err(|error| Failure::of(&error))
}

/// The ceremony `json` writes, read and written again as the crate writes
/// it.
///
/// # Errors
///
/// A [`Failure`] of kind `ceremony` where it is not one.
pub fn ceremony(json: &str) -> Result<String, Failure> {
    Ceremony::from_json(json.as_bytes())
        .map(|ceremony| ceremony.to_json())
        .map_err(|error| Failure::of(&error))
}

#[cfg(test)]
mod tests;
