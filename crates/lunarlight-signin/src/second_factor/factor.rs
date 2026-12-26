//! A second factor as the store keeps it, and an enrolment that waits for
//! its first code.

use lunarlight_crypto::{decode_base64url, encode_base64url};
use lunarlight_json::New;

use super::KEPT;
use super::recovery::Recovery;
use crate::kept::Record;
use crate::refused::SignInRefusal;

/// The member that holds the secret, sealed.
const SEALED: &str = "sealed";

/// An account's second factor.
pub(super) struct Factor {
    /// The app's secret, sealed for the account.
    pub(super) sealed: Vec<u8>,
    /// The last step a code was taken at.
    pub(super) step: u64,
    /// How many codes of the app in a row were wrong.
    pub(super) wrong: u32,
    /// The recovery codes not used yet.
    pub(super) recovery: Recovery,
}

impl Factor {
    /// The factor `value` keeps.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where it keeps none: an account whose
    /// factor cannot be read is let in by nothing in its place.
    pub(super) fn kept(value: &[u8]) -> Result<Self, SignInRefusal> {
        Self::read(value).ok_or(SignInRefusal::Setting { what: KEPT })
    }

    /// The factor `value` keeps, where it keeps one.
    fn read(value: &[u8]) -> Option<Self> {
        let record = Record::read(std::str::from_utf8(value).ok()?)?;
        Some(Self {
            sealed: decode_base64url(record.text(SEALED)?)?,
            step: record.number("step")?.try_into().ok()?,
            wrong: record.number("wrong")?.try_into().ok()?,
            recovery: Recovery::read(record.text("recovery")?)?,
        })
    }

    /// It, as the store keeps it.
    pub(super) fn written(&self) -> String {
        let sealed = encode_base64url(&self.sealed);
        let (step, wrong) = (self.step.to_string(), self.wrong.to_string());
        let recovery = self.recovery.written();
        New::Object(vec![
            (SEALED, New::String(&sealed)),
            ("step", New::Number(&step)),
            ("wrong", New::Number(&wrong)),
            ("recovery", New::String(&recovery)),
        ])
        .compact()
    }
}

/// An app that was shown its secret and has given no code of it yet.
pub(super) struct Pending {
    /// The secret, sealed for the account.
    pub(super) sealed: Vec<u8>,
    /// The second it waits until, in seconds since 1970.
    pub(super) expires: i64,
}

impl Pending {
    /// The enrolment `value` keeps, where it keeps one.
    pub(super) fn read(value: &[u8]) -> Option<Self> {
        let record = Record::read(std::str::from_utf8(value).ok()?)?;
        Some(Self {
            sealed: decode_base64url(record.text(SEALED)?)?,
            expires: record.number("expires")?,
        })
    }

    /// It, as the store keeps it.
    pub(super) fn written(&self) -> String {
        let sealed = encode_base64url(&self.sealed);
        let expires = self.expires.to_string();
        New::Object(vec![
            (SEALED, New::String(&sealed)),
            ("expires", New::Number(&expires)),
        ])
        .compact()
    }
}
