//! The authenticator models a relying party takes: what the FIDO Metadata
//! Service says of each, or what the relying party says itself.
//!
//! A root given for a format vouches for every model any of them made: a
//! chain to it says who made an authenticator, and not that it is the
//! model its AAGUID names. A [`Model`] holds that model's own roots, so an
//! attestation is checked to the roots of the model it names and to no
//! other's, and what was reported of the model, so one that was revoked or
//! compromised is refused.
//!
//! A model is found by the AAGUID the authenticator data names, or, for a
//! security key of the FIDO U2F protocol, which has none, by the
//! identifier of its attestation certificate's key: the SHA-1 of that key
//! as section 4.2.1.2 of RFC 5280 takes it, which the FIDO Metadata
//! Statement names such a model by. Where two models of the list are named
//! alike, both must stand, and a chain may reach a root of either.
//!
//! The FIDO Metadata Statement (version 3.1, `attestationRootCertificates`)
//! lets a model list an authority, or the attestation certificate itself,
//! compared byte for byte. So a certificate listed is an anchor wherever
//! it stands in a chain: what is above it is not read, and one that says it
//! is no authority vouches for itself alone.
//!
//! A root a model lists is held to its dates, as every root of a chain is
//! (`x509::Check`), so a model whose roots have all expired vouches for
//! nothing until a list names newer ones.
//!
//! What was reported of a model is a history (section 3.1.3,
//! `StatusReport`), each report in force from the day it took effect, and
//! a model is judged by the reports in force at the moment it is asked of:
//!
//! - A report of a day after it is not in force yet. One that names no
//!   day, or a day that is not written as ISO 8601 writes one, is in force
//!   for as long as it is listed.
//! - A report that the model's keys or its user verification were
//!   compromised (`USER_VERIFICATION_BYPASS`, `ATTESTATION_KEY_COMPROMISE`,
//!   `USER_KEY_REMOTE_COMPROMISE`, `USER_KEY_PHYSICAL_COMPROMISE`) is
//!   cleared by a FIDO certification in force of a later day, which says
//!   the model was certified again once it was mended, as section 3.1.4
//!   has it. One of no day is cleared by nothing, and a certification of no
//!   day clears nothing: neither says which came first.
//! - `REVOKED`, and every other status, holds once it is in force.
//!
//! An update that mends a model reaches the authenticators whose owners
//! installed it, and an attestation does not say which those are, so
//! `UPDATE_AVAILABLE` alone clears nothing.
//!
//! Two things a relying party may choose to loosen, neither of them ever by
//! itself: a list past the day its next is due ([`Overdue`]), and a model
//! judged by its latest report and no earlier one ([`Judging`]). Each says
//! what is no longer known once it is chosen.

use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::Date;
use lunarlight_crypto::x509::Certificate;
use lunarlight_encoding::{decode_hex_lower, encode_base64, encode_hex};
use lunarlight_http::idempotency::uuid_text;
use serde_json::{Map, Value, json};

use crate::encoding::from_uuid;
use crate::error::{Error, Kind};
use crate::party::{MOST_CONFIGURATION_BYTES, root};

/// The most models a list holds: several times those FIDO publishes.
pub const MOST_MODELS: usize = 4096;

/// The most roots one model lists: the most any model FIDO publishes
/// lists is 45, a phone's of many makers.
pub const MOST_MODEL_ROOTS: usize = 64;

/// The most identifiers of attestation keys one model is named by.
pub const MOST_MODEL_KEYS: usize = 64;

/// What FIDO reports of a model (`AuthenticatorStatus`, FIDO Metadata
/// Service version 3.1, section 3.1.4), each by the name it writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ModelStatus {
    /// It is not certified.
    NotFidoCertified,
    /// Its vendor filled in the certification's checklist, and nobody
    /// checked it.
    SelfAssertionSubmitted,
    /// It passed the functional certification that level 1 replaced.
    FidoCertified,
    /// It is certified at level 1.
    FidoCertifiedL1,
    /// It is certified at level 1+.
    FidoCertifiedL1Plus,
    /// It is certified at level 2.
    FidoCertifiedL2,
    /// It is certified at level 2+.
    FidoCertifiedL2Plus,
    /// It is certified at level 3.
    FidoCertifiedL3,
    /// It is certified at level 3+.
    FidoCertifiedL3Plus,
    /// It is certified under FIPS 140 at overall level 1.
    Fips140CertifiedL1,
    /// It is certified under FIPS 140 at overall level 2.
    Fips140CertifiedL2,
    /// It is certified under FIPS 140 at overall level 3.
    Fips140CertifiedL3,
    /// It is certified under FIPS 140 at overall level 4.
    Fips140CertifiedL4,
    /// An update of its software or firmware can be had.
    UpdateAvailable,
    /// Malware can use it without the user being verified.
    UserVerificationBypass,
    /// The key that signs its attestations is known to be compromised, so
    /// what it attests may be anyone's.
    AttestationKeyCompromise,
    /// The keys it holds can be taken out of it from afar.
    UserKeyRemoteCompromise,
    /// The keys it holds can be taken out of it by who has it in hand.
    UserKeyPhysicalCompromise,
    /// FIDO withdrew it: it must not be trusted.
    Revoked,
}

impl ModelStatus {
    /// Every status, those that say how a model was certified first and
    /// those that speak against it last.
    pub const ALL: [Self; 19] = [
        Self::NotFidoCertified,
        Self::SelfAssertionSubmitted,
        Self::FidoCertified,
        Self::FidoCertifiedL1,
        Self::FidoCertifiedL1Plus,
        Self::FidoCertifiedL2,
        Self::FidoCertifiedL2Plus,
        Self::FidoCertifiedL3,
        Self::FidoCertifiedL3Plus,
        Self::Fips140CertifiedL1,
        Self::Fips140CertifiedL2,
        Self::Fips140CertifiedL3,
        Self::Fips140CertifiedL4,
        Self::UpdateAvailable,
        Self::UserVerificationBypass,
        Self::AttestationKeyCompromise,
        Self::UserKeyRemoteCompromise,
        Self::UserKeyPhysicalCompromise,
        Self::Revoked,
    ];

    /// Its name, as FIDO writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NotFidoCertified => "NOT_FIDO_CERTIFIED",
            Self::SelfAssertionSubmitted => "SELF_ASSERTION_SUBMITTED",
            Self::FidoCertified => "FIDO_CERTIFIED",
            Self::FidoCertifiedL1 => "FIDO_CERTIFIED_L1",
            Self::FidoCertifiedL1Plus => "FIDO_CERTIFIED_L1plus",
            Self::FidoCertifiedL2 => "FIDO_CERTIFIED_L2",
            Self::FidoCertifiedL2Plus => "FIDO_CERTIFIED_L2plus",
            Self::FidoCertifiedL3 => "FIDO_CERTIFIED_L3",
            Self::FidoCertifiedL3Plus => "FIDO_CERTIFIED_L3plus",
            Self::Fips140CertifiedL1 => "FIPS140_CERTIFIED_L1",
            Self::Fips140CertifiedL2 => "FIPS140_CERTIFIED_L2",
            Self::Fips140CertifiedL3 => "FIPS140_CERTIFIED_L3",
            Self::Fips140CertifiedL4 => "FIPS140_CERTIFIED_L4",
            Self::UpdateAvailable => "UPDATE_AVAILABLE",
            Self::UserVerificationBypass => "USER_VERIFICATION_BYPASS",
            Self::AttestationKeyCompromise => "ATTESTATION_KEY_COMPROMISE",
            Self::UserKeyRemoteCompromise => "USER_KEY_REMOTE_COMPROMISE",
            Self::UserKeyPhysicalCompromise => "USER_KEY_PHYSICAL_COMPROMISE",
            Self::Revoked => "REVOKED",
        }
    }
}

lunarlight_named::named!(ModelStatus);

/// How an authenticator is attached to what asks it, as its vendor hints
/// (`attachmentHint` of the FIDO Metadata Statement, whose values the FIDO
/// Registry of Predefined Values lists in its section 3.4).
///
/// It is a hint about the model, for a page to show the right picture by,
/// and not about the authenticator at hand: nothing is refused for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Attachment {
    /// It is built into the device, for good.
    Internal,
    /// It is a thing of its own.
    External,
    /// It is attached by a wire, such as USB.
    Wired,
    /// It is reached without a wire.
    Wireless,
    /// It is reached by NFC.
    Nfc,
    /// It is reached by Bluetooth.
    Bluetooth,
    /// It is reached over a network.
    Network,
    /// It is an external one that is ready for use.
    Ready,
    /// It is reached by Wi-Fi Direct.
    WifiDirect,
}

impl Attachment {
    /// Every hint, in the order the registry lists them.
    pub const ALL: [Self; 9] = [
        Self::Internal,
        Self::External,
        Self::Wired,
        Self::Wireless,
        Self::Nfc,
        Self::Bluetooth,
        Self::Network,
        Self::Ready,
        Self::WifiDirect,
    ];

    /// Its name, as FIDO writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Internal => "internal",
            Self::External => "external",
            Self::Wired => "wired",
            Self::Wireless => "wireless",
            Self::Nfc => "nfc",
            Self::Bluetooth => "bluetooth",
            Self::Network => "network",
            Self::Ready => "ready",
            Self::WifiDirect => "wifi_direct",
        }
    }
}

lunarlight_named::named!(Attachment);

/// Whether a list still vouches for a model once the day its next issue was
/// due is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Overdue {
    /// It vouches for nothing.
    #[default]
    Refused,
    /// It vouches as it did, for a relying party that is handed its
    /// metadata by hand, and not on time.
    ///
    /// What is no longer known is what FIDO reported since: a model whose
    /// keys leaked after the list was issued is taken, for as long as
    /// nobody brings a newer list, and whoever keeps the newer one from
    /// arriving keeps it so. [`Models::stands_at`] still answers by the
    /// day, for the relying party to warn by.
    Allowed,
}

impl Overdue {
    /// Both rules.
    pub const ALL: [Self; 2] = [Self::Refused, Self::Allowed];

    /// Its name, as a list is kept with it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Allowed => "allowed",
        }
    }
}

lunarlight_named::named!(Overdue);

/// Which of the reports in force a model is refused by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Judging {
    /// Every one that nothing later clears, as [`Model::statuses_at`] has
    /// it.
    #[default]
    History,
    /// Those of the latest day alone, and those of no day, as
    /// [`Model::latest_at`] has it: the FIDO Metadata Service has the
    /// latest report reflect the current status (version 3.1, section
    /// 3.1.3).
    ///
    /// What is no longer known is whether an earlier report was ever
    /// mended. A model compromised in March and reported in April to have
    /// an update is taken, the authenticators nobody updated among them,
    /// and so is one `REVOKED` and reported otherwise since.
    Latest,
}

impl Judging {
    /// Both rules.
    pub const ALL: [Self; 2] = [Self::History, Self::Latest];

    /// Its name, as a list is kept with it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::History => "history",
            Self::Latest => "latest",
        }
    }
}

lunarlight_named::named!(Judging);

impl ModelStatus {
    /// Whether it says the model is FIDO certified, at a level or before
    /// levels were: what a model is certified as again once it is mended.
    const fn certifies(self) -> bool {
        matches!(
            self,
            Self::FidoCertified
                | Self::FidoCertifiedL1
                | Self::FidoCertifiedL1Plus
                | Self::FidoCertifiedL2
                | Self::FidoCertifiedL2Plus
                | Self::FidoCertifiedL3
                | Self::FidoCertifiedL3Plus
        )
    }

    /// Whether it says the model was compromised in a way a later
    /// certification clears.
    const fn mendable(self) -> bool {
        matches!(
            self,
            Self::UserVerificationBypass
                | Self::AttestationKeyCompromise
                | Self::UserKeyRemoteCompromise
                | Self::UserKeyPhysicalCompromise
        )
    }

    /// Its place in [`ModelStatus::ALL`].
    fn place(self) -> usize {
        Self::ALL
            .iter()
            .position(|status| *status == self)
            .unwrap_or_default()
    }
}

/// One report of what a model is (section 3.1.3, `StatusReport`): its
/// status, and the day it took effect, where it names one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Report {
    pub(crate) status: ModelStatus,
    pub(crate) effective: Option<String>,
}

impl Report {
    /// What was reported.
    #[must_use]
    pub const fn status(&self) -> ModelStatus {
        self.status
    }

    /// The day it took effect, as `2027-01-01`, where it names one.
    #[must_use]
    pub fn effective(&self) -> Option<&str> {
        self.effective.as_deref()
    }

    /// Whether it is in force on the day `today`: it names none, or one no
    /// later.
    fn in_force(&self, today: &str) -> bool {
        self.effective.as_deref().is_none_or(|day| day <= today)
    }

    /// Where it stands among reports kept: by its day, one of no day first,
    /// then by the place of its status in [`ModelStatus::ALL`].
    fn order(&self) -> (Option<&str>, usize) {
        (self.effective.as_deref(), self.status.place())
    }
}

/// `reports` in the one order they are kept in, as [`Report::order`] has
/// it, each once.
pub(crate) fn in_order(mut reports: Vec<Report>) -> Vec<Report> {
    reports.sort_by(|one, other| one.order().cmp(&other.order()));
    reports.dedup();
    reports
}

/// The statuses a model is refused for unless the relying party says
/// otherwise: each FIDO has a relying party assume a raised risk for, and
/// `REVOKED`, for which a model is refused whatever the relying party says.
pub const REFUSED_STATUSES: [ModelStatus; 5] = [
    ModelStatus::UserVerificationBypass,
    ModelStatus::AttestationKeyCompromise,
    ModelStatus::UserKeyRemoteCompromise,
    ModelStatus::UserKeyPhysicalCompromise,
    ModelStatus::Revoked,
];

/// What an attestation names its authenticator's model by.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Named<'a> {
    /// The AAGUID of the authenticator data.
    Aaguid(&'a [u8; 16]),
    /// The identifier of the attestation certificate's key.
    Key(&'a [u8]),
}

/// One model of authenticator: what names it, the roots its attestations
/// are checked to, and what was reported of it.
#[derive(Clone, PartialEq, Eq)]
pub struct Model {
    pub(crate) aaguid: Option<[u8; 16]>,
    pub(crate) keys: Vec<[u8; 20]>,
    pub(crate) roots: Vec<Arc<Certificate>>,
    pub(crate) reports: Vec<Report>,
    pub(crate) description: Option<String>,
    pub(crate) attachments: Vec<Attachment>,
}

impl Model {
    /// The model of `aaguid`, whose attestations are checked to `roots`,
    /// with nothing reported of it: for a model the relying party vouches
    /// for itself, as one FIDO's metadata does not list.
    #[must_use]
    pub fn of_aaguid(aaguid: [u8; 16], roots: &[Certificate]) -> Self {
        Self::made(Some(aaguid), Vec::new(), roots)
    }

    /// The model of a security key of the FIDO U2F protocol, named by the
    /// identifiers of its attestation certificates' keys, each the SHA-1 of
    /// a key's point, whose attestations are checked to `roots`.
    #[must_use]
    pub fn of_keys(keys: &[[u8; 20]], roots: &[Certificate]) -> Self {
        Self::made(None, keys.to_vec(), roots)
    }

    /// A model of these names and roots.
    fn made(aaguid: Option<[u8; 16]>, keys: Vec<[u8; 20]>, roots: &[Certificate]) -> Self {
        Self {
            aaguid,
            keys,
            roots: roots.iter().cloned().map(Arc::new).collect(),
            reports: Vec::new(),
            description: None,
            attachments: Vec::new(),
        }
    }

    /// Its AAGUID, where it has one.
    #[must_use]
    pub const fn aaguid(&self) -> Option<&[u8; 16]> {
        self.aaguid.as_ref()
    }

    /// The identifiers of its attestation certificates' keys, where it is
    /// named by them.
    #[must_use]
    pub fn keys(&self) -> &[[u8; 20]] {
        &self.keys
    }

    /// The certificates its attestations are checked to.
    pub fn roots(&self) -> impl Iterator<Item = &Certificate> {
        self.roots.iter().map(AsRef::as_ref)
    }

    /// What was reported of it, by day, one of no day first, each once. A
    /// status not read here is not among them.
    #[must_use]
    pub fn reports(&self) -> &[Report] {
        &self.reports
    }

    /// What it is at `now`, as the module says: the statuses of the reports
    /// in force on that day in UTC and not cleared, each once, in the order
    /// of [`ModelStatus::ALL`].
    #[must_use]
    pub fn statuses_at(&self, now: Timestamp) -> Vec<ModelStatus> {
        let today = day_of(now);
        let holds = |report: &Report| report.in_force(&today) && !self.cleared(report, &today);
        self.reported(holds)
    }

    /// What its latest report says it is at `now`, as [`Judging::Latest`]
    /// judges it: the statuses of the reports of the latest day in force,
    /// in UTC, and of those of no day, which say nothing of when they came,
    /// each once, in the order of [`ModelStatus::ALL`]. What an earlier
    /// report says is not among them, whatever it was.
    #[must_use]
    pub fn latest_at(&self, now: Timestamp) -> Vec<ModelStatus> {
        let today = day_of(now);
        let in_force = self.reports.iter().filter(|report| report.in_force(&today));
        let latest = in_force.filter_map(Report::effective).max();
        self.reported(|report| report.effective().is_none_or(|day| Some(day) == latest))
    }

    /// The statuses of the reports `holds` answers `true` for, each once,
    /// in the order of [`ModelStatus::ALL`].
    fn reported(&self, holds: impl Fn(&Report) -> bool) -> Vec<ModelStatus> {
        once_each(|status| {
            self.reports
                .iter()
                .any(|report| report.status == status && holds(report))
        })
    }

    /// Whether `report` is a compromise that a certification in force on
    /// `today`, of a later day, clears.
    fn cleared(&self, report: &Report, today: &str) -> bool {
        let Some(reported) = report.effective.as_deref() else {
            return false;
        };
        report.status.mendable()
            && self.reports.iter().any(|later| {
                later.status.certifies()
                    && later.in_force(today)
                    && later.effective.as_deref().is_some_and(|day| day > reported)
            })
    }

    /// What its vendor calls it, in English, where it says.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// How its vendor hints it is attached, each once, in the order of
    /// [`Attachment::ALL`], and none where it does not say. A hint not read
    /// here is not among them.
    #[must_use]
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// Whether `named` names it.
    fn is(&self, named: Named<'_>) -> bool {
        match named {
            Named::Aaguid(aaguid) => self.aaguid.as_ref() == Some(aaguid),
            Named::Key(key) => self.keys.iter().any(|held| held[..] == *key),
        }
    }

    /// The model as [`Models::to_json`] writes it, each root by its place
    /// in `roots`, which one not there yet is added to.
    fn written<'a>(&'a self, roots: &mut Vec<&'a Certificate>) -> Value {
        let mut places = Vec::with_capacity(self.roots.len());
        for root in self.roots() {
            let place = roots.iter().position(|held| *held == root);
            places.push(place.unwrap_or(roots.len()));
            if place.is_none() {
                roots.push(root);
            }
        }
        json!({
            "aaguid": self.aaguid.as_ref().map(uuid_text),
            "attachments": self.attachments.iter().map(|hint| hint.name()).collect::<Vec<_>>(),
            "description": self.description,
            "keys": self.keys.iter().map(|key| encode_hex(key)).collect::<Vec<_>>(),
            "reports": self.reports.iter().map(|report| json!({
                "effective": report.effective,
                "status": report.status.name(),
            })).collect::<Vec<_>>(),
            "roots": places,
        })
    }

    /// The model `value` writes, its roots among `roots`.
    fn of(value: &Value, roots: &[Arc<Certificate>]) -> Option<Self> {
        let members = exactly(value, &MODEL_MEMBERS)?;
        let aaguid = match members.get("aaguid")? {
            Value::Null => None,
            written => Some(from_uuid(written.as_str()?)?),
        };
        let mut attachments = Vec::new();
        for name in members.get("attachments")?.as_array()? {
            attachments.push(Attachment::named(name.as_str()?)?);
        }
        let description = match members.get("description")? {
            Value::Null => None,
            written => Some(written.as_str()?.to_owned()),
        };
        let places = members.get("roots")?.as_array()?;
        if places.len() > MOST_MODEL_ROOTS {
            return None;
        }
        let mut listed = Vec::with_capacity(places.len());
        for place in places {
            let place = usize::try_from(place.as_u64()?).ok()?;
            listed.push(Arc::clone(roots.get(place)?));
        }
        Some(Self {
            aaguid,
            keys: key_identifiers(members.get("keys")?)?,
            roots: listed,
            reports: reports(members.get("reports")?)?,
            description,
            attachments: hints(&attachments),
        })
    }
}

/// Shows what names it, what was reported of it, and how many roots it has.
impl fmt::Debug for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Model")
            .field("aaguid", &self.aaguid.as_ref().map(uuid_text))
            .field("keys", &self.keys.len())
            .field("roots", &self.roots.len())
            .field("reports", &self.reports)
            .field("description", &self.description)
            .field("attachments", &self.attachments)
            .finish()
    }
}

/// The models a relying party takes, and what it refuses one for.
///
/// It is read from FIDO's metadata by
/// [`MetadataService`](crate::MetadataService), made by hand, or both; it is
/// kept as JSON, the same in every language; and it is handed to a relying
/// party with [`Builder::models`](crate::Builder::models). A list FIDO
/// published is good until the day it said its next would be there, and
/// vouches for nothing after it, unless [`Models::overdue`] allows that.
#[derive(Clone, PartialEq, Eq)]
pub struct Models {
    pub(crate) held: Vec<Model>,
    pub(crate) refused: Vec<ModelStatus>,
    pub(crate) number: Option<u32>,
    pub(crate) next_update: Option<String>,
    pub(crate) overdue: Overdue,
    pub(crate) judging: Judging,
}

impl Default for Models {
    fn default() -> Self {
        Self::new()
    }
}

impl Models {
    /// A list of no models, which refuses one for any of
    /// [`REFUSED_STATUSES`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            held: Vec::new(),
            refused: REFUSED_STATUSES.to_vec(),
            number: None,
            next_update: None,
            overdue: Overdue::Refused,
            judging: Judging::History,
        }
    }

    /// The same list, `model` in it too.
    #[must_use]
    pub fn and(mut self, model: Model) -> Self {
        self.held.push(model);
        self
    }

    /// The same list, holding only the models `fit` answers `true` for, as
    /// those of a few AAGUIDs, or those certified at a level the relying
    /// party asks for.
    #[must_use]
    pub fn only(mut self, fit: impl Fn(&Model) -> bool) -> Self {
        self.held.retain(fit);
        self
    }

    /// The same list, refusing a model for `statuses`, in place of
    /// [`REFUSED_STATUSES`], and for `REVOKED` whatever they are.
    #[must_use]
    pub fn refusing(mut self, statuses: &[ModelStatus]) -> Self {
        self.refused =
            once_each(|status| status == ModelStatus::Revoked || statuses.contains(&status));
        self
    }

    /// The same list, `overdue` deciding whether it vouches for a model once
    /// the day its next issue was due is over, which it does not by default.
    /// The choice is kept with the list.
    #[must_use]
    pub const fn overdue(mut self, overdue: Overdue) -> Self {
        self.overdue = overdue;
        self
    }

    /// The same list, a model refused for the reports `judging` names, the
    /// whole history by default. The choice is kept with the list.
    #[must_use]
    pub const fn judging(mut self, judging: Judging) -> Self {
        self.judging = judging;
        self
    }

    /// Its models.
    #[must_use]
    pub fn models(&self) -> &[Model] {
        &self.held
    }

    /// The statuses a model is refused for, in the order of
    /// [`ModelStatus::ALL`].
    #[must_use]
    pub fn refused(&self) -> &[ModelStatus] {
        &self.refused
    }

    /// The serial number of the metadata it was read from, where it was,
    /// which the next one read must not be below.
    #[must_use]
    pub const fn number(&self) -> Option<u32> {
        self.number
    }

    /// The day its next issue is there at the latest, as `2027-01-01`,
    /// where it was read from metadata.
    #[must_use]
    pub fn next_update(&self) -> Option<&str> {
        self.next_update.as_deref()
    }

    /// Whether it still stands at `now`: the day of its next issue, where it
    /// names one, is not over in UTC. It answers by the day alone, whatever
    /// [`Models::overdue`] allows.
    #[must_use]
    pub fn stands_at(&self, now: Timestamp) -> bool {
        self.next_update
            .as_deref()
            .is_none_or(|day| until(day, now))
    }

    /// Whether `model` is refused at `now` for what was reported of it and
    /// is in force then, by the reports [`Models::judging`] has it judged by.
    #[must_use]
    pub fn refuses(&self, model: &Model, now: Timestamp) -> bool {
        let statuses = match self.judging {
            Judging::History => model.statuses_at(now),
            Judging::Latest => model.latest_at(now),
        };
        statuses.iter().any(|status| self.refused.contains(status))
    }

    /// The roots an attestation that names its model by `named` is checked
    /// to at `now`: those of every model of that name, none of which may be
    /// refused.
    pub(crate) fn roots_for(
        &self,
        named: Named<'_>,
        now: Timestamp,
    ) -> Result<Vec<Certificate>, Error> {
        if self.overdue == Overdue::Refused && !self.stands_at(now) {
            return Err(Kind::ModelsExpired.into());
        }
        let of_that_name: Vec<&Model> = self.held.iter().filter(|model| model.is(named)).collect();
        if of_that_name.is_empty() {
            return Err(Kind::Model.into());
        }
        if of_that_name.iter().any(|model| self.refuses(model, now)) {
            return Err(Kind::ModelStatus.into());
        }
        Ok(of_that_name
            .into_iter()
            .flat_map(Model::roots)
            .cloned()
            .collect())
    }

    /// The list as JSON, for the caller to keep: an object of its members
    /// by name, in the order of their names, each root written once and
    /// named by its place.
    ///
    /// All that FIDO publishes is some half a megabyte, of the
    /// [`MOST_CONFIGURATION_BYTES`] a list and a configuration are read
    /// from; [`Models::only`] makes it as small as the models taken.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut roots = Vec::new();
        let models: Vec<Value> = self
            .held
            .iter()
            .map(|model| model.written(&mut roots))
            .collect();
        json!({
            "judging": self.judging.name(),
            "models": models,
            "next_update": self.next_update,
            "number": self.number,
            "overdue": self.overdue.name(),
            "refused": names(&self.refused),
            "roots": roots
                .iter()
                .map(|root| encode_base64(root.der()))
                .collect::<Vec<_>>(),
        })
        .to_string()
    }

    /// The list [`Models::to_json`] wrote.
    ///
    /// # Errors
    ///
    /// [`Kind::Models`] where the JSON is longer than
    /// [`MOST_CONFIGURATION_BYTES`], or is not an object of the members it
    /// writes, each of its type; names a status, a hint, a choice, a day or a
    /// root that is none; or holds more than [`MOST_MODELS`] models, or a model of more
    /// than [`MOST_MODEL_ROOTS`] roots or [`MOST_MODEL_KEYS`] keys. A
    /// model's reports are kept in their one order, each once, however they
    /// are written.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        if json.len() > MOST_CONFIGURATION_BYTES {
            return Err(Kind::Models.into());
        }
        let value: Value = crate::encoding::json(json).ok_or(Kind::Models)?;
        Self::of(&value)
    }

    /// The list `value` is, as [`Models::from_json`] reads it.
    pub(crate) fn of(value: &Value) -> Result<Self, Error> {
        Self::read(value).ok_or_else(|| Error::new(Kind::Models))
    }

    /// The list `value` is, where it is one.
    fn read(value: &Value) -> Option<Self> {
        let members = exactly(value, &MEMBERS)?;
        let mut roots = Vec::new();
        for written in members.get("roots")?.as_array()? {
            roots.push(Arc::new(root(written.as_str()?).ok()?));
        }
        let listed = members.get("models")?.as_array()?;
        if listed.len() > MOST_MODELS {
            return None;
        }
        let mut models = Vec::with_capacity(listed.len());
        for model in listed {
            models.push(Model::of(model, &roots)?);
        }
        let number = match members.get("number")? {
            Value::Null => None,
            written => Some(u32::try_from(written.as_u64()?).ok()?),
        };
        let next_update = match members.get("next_update")? {
            Value::Null => None,
            written => Some(day(written.as_str()?)?),
        };
        let refused = statuses(members.get("refused")?)?;
        let overdue = Overdue::named(members.get("overdue")?.as_str()?)?;
        let judging = Judging::named(members.get("judging")?.as_str()?)?;
        let read = Self {
            held: models,
            refused: Vec::new(),
            number,
            next_update,
            overdue,
            judging,
        };
        Some(read.refusing(&refused))
    }
}

/// Shows how many models it holds and what it was read from: a list of
/// hundreds of models says nothing to a reader of a log.
impl fmt::Debug for Models {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Models")
            .field("models", &self.held.len())
            .field("refused", &self.refused)
            .field("number", &self.number)
            .field("next_update", &self.next_update)
            .field("overdue", &self.overdue)
            .field("judging", &self.judging)
            .finish()
    }
}

/// The members a list is written as.
const MEMBERS: [&str; 7] = [
    "judging",
    "models",
    "next_update",
    "number",
    "overdue",
    "refused",
    "roots",
];

/// The members a model is written as.
const MODEL_MEMBERS: [&str; 6] = [
    "aaguid",
    "attachments",
    "description",
    "keys",
    "reports",
    "roots",
];

/// The members a report is written as.
const REPORT_MEMBERS: [&str; 2] = ["effective", "status"];

/// The members of the object `value` is, where they are `names` and no
/// other.
fn exactly<'a>(value: &'a Value, names: &[&str]) -> Option<&'a Map<String, Value>> {
    value
        .as_object()
        .filter(|members| members.keys().all(|name| names.contains(&name.as_str())))
}

/// `statuses` as JSON writes them, by their names.
fn names(statuses: &[ModelStatus]) -> Value {
    let names = statuses.iter().map(|status| Value::from(status.name()));
    names.collect()
}

/// The statuses `fit` answers `true` for, each once, in the order of
/// [`ModelStatus::ALL`].
fn once_each(fit: impl Fn(ModelStatus) -> bool) -> Vec<ModelStatus> {
    ModelStatus::ALL
        .into_iter()
        .filter(|status| fit(*status))
        .collect()
}

/// `listed`, each once, in the order of [`Attachment::ALL`].
pub(crate) fn hints(listed: &[Attachment]) -> Vec<Attachment> {
    Attachment::ALL
        .into_iter()
        .filter(|hint| listed.contains(hint))
        .collect()
}

/// The reports a list writes, each an object of its status and its day or
/// `null`, in their one order.
fn reports(value: &Value) -> Option<Vec<Report>> {
    let mut read = Vec::new();
    for report in value.as_array()? {
        let members = exactly(report, &REPORT_MEMBERS)?;
        let effective = match members.get("effective")? {
            Value::Null => None,
            written => Some(day(written.as_str()?)?),
        };
        let status = ModelStatus::named(members.get("status")?.as_str()?)?;
        read.push(Report { status, effective });
    }
    Some(in_order(read))
}

/// The statuses a list of names names, each one read here.
fn statuses(value: &Value) -> Option<Vec<ModelStatus>> {
    let mut read = Vec::new();
    for name in value.as_array()? {
        read.push(ModelStatus::named(name.as_str()?)?);
    }
    Some(once_each(|status| read.contains(&status)))
}

/// The key identifiers a list writes, [`MOST_MODEL_KEYS`] at most, each 20
/// bytes in lower-case hexadecimal, as the FIDO Metadata Statement has it.
pub(crate) fn key_identifiers(value: &Value) -> Option<Vec<[u8; 20]>> {
    let listed = value.as_array()?;
    if listed.len() > MOST_MODEL_KEYS {
        return None;
    }
    listed
        .iter()
        .map(|written| decode_hex_lower(written.as_str()?)?.try_into().ok())
        .collect()
}

/// `text`, where it is a day as ISO 8601 writes one: `2027-01-01`.
pub(crate) fn day(text: &str) -> Option<String> {
    let read: Date = text.parse().ok()?;
    // The parser takes other spellings of a day, and years of other than four
    // digits, neither of which compares as this one does.
    (text.len() == 10 && read.to_string() == text).then(|| text.to_owned())
}

/// Whether `now` is no later than the day `day`, in UTC.
fn until(day: &str, now: Timestamp) -> bool {
    day_of(now).as_str() <= day
}

/// The day `now` is in, in UTC, as `2027-01-01`.
///
/// A moment is written as its day, a `T` and its time, and days of one length
/// are in order as texts are.
fn day_of(now: Timestamp) -> String {
    let written = now.to_string();
    written.split('T').next().unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests;
