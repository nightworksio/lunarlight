//! The relying party: who asks for passkeys, on which pages, and what it
//! takes from them.

use lunarlight_crypto::x509::Certificate;
use lunarlight_crypto::{Algorithm, KeyKind};
use lunarlight_encoding::decode_base64;
use serde_json::{Map, Value};

use crate::error::{Error, Kind};
use crate::models::Models;
use crate::origin::{is_domain, is_origin};
use crate::status::StatusList;

/// The fewest seconds a challenge stands for: a person needs that long to
/// touch a key or look at a phone.
pub const FEWEST_LIFETIME: u32 = 30;

/// The most seconds a challenge stands for: Web Authentication recommends
/// five to ten minutes where the user is verified, and a challenge that
/// stands longer is one more for whoever copied it to try.
pub const MOST_LIFETIME: u32 = 600;

/// The seconds a challenge stands for unless the relying party says
/// otherwise.
pub const LIFETIME: u32 = 300;

/// The most bytes of a relying party's or a user's name: an authenticator
/// keeps 64 and cuts the rest, so this bounds only what is written.
pub const MOST_NAME_BYTES: usize = 1024;

/// The most bytes a configuration's JSON is read from, and Google's status
/// list: room for the hundreds of roots a relying party that takes every
/// certified model's attestation is given, beside a status list of some
/// two hundred kilobytes.
pub const MOST_CONFIGURATION_BYTES: usize = 1024 * 1024;

/// The algorithms a relying party takes unless it says otherwise, in the
/// order an authenticator is asked to prefer them: Ed25519, ECDSA on P-256
/// and on P-384, RSA, and ML-DSA, each by its COSE number.
pub const ALGORITHMS: [i64; 8] = [-8, -7, -35, -257, -37, -48, -49, -50];

/// How much an authenticator is asked for something: whether it verifies
/// the user, with a PIN, a fingerprint or a face, beside seeing that
/// someone is there; or whether it keeps the passkey where it can find it
/// with no id named, so that a person signs in without typing a name first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Requirement {
    /// It must, and a response where it did not is refused.
    Required,
    /// It should where it can, and a response where it did not is taken.
    Preferred,
    /// It need not, and a response where it did not is taken.
    Discouraged,
}

impl Requirement {
    /// Every requirement, in the order the options name them.
    pub const ALL: [Self; 3] = [Self::Required, Self::Preferred, Self::Discouraged];

    /// The word the options write it as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::Preferred => "preferred",
            Self::Discouraged => "discouraged",
        }
    }
}

/// What a signature counter that did not go up means.
///
/// An authenticator that counts its signatures counts up, so a count that
/// did not go up is a sign that the passkey was copied and the copy used.
/// A passkey that is synced counts nothing, and writes 0 each time, which
/// is no sign of anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Counter {
    /// The assertion is refused.
    #[default]
    Increasing,
    /// The assertion is taken, and says so, for the caller to look into.
    Unchecked,
}

impl Counter {
    /// Every rule.
    pub const ALL: [Self; 2] = [Self::Increasing, Self::Unchecked];

    /// Its name in a configuration.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Increasing => "increasing",
            Self::Unchecked => "unchecked",
        }
    }
}

/// Whether a passkey that can be backed up, as a synced one is, is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Backup {
    /// It is, as a passkey is meant to be.
    #[default]
    Allowed,
    /// It is not: only a passkey bound to one device is registered.
    Refused,
}

impl Backup {
    /// Every rule.
    pub const ALL: [Self; 2] = [Self::Allowed, Self::Refused];

    /// Its name in a configuration.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Allowed => "allowed",
            Self::Refused => "refused",
        }
    }
}

/// An attestation format: how an authenticator says what it is.
///
/// Each but `none` and `compound` vouches for the passkey by a chain of
/// certificates to a root the relying party gives for that format, and
/// `packed` may also be signed by the passkey itself. `compound` carries
/// statements of the other formats, each checked as its own format is.
/// `android-safetynet` is not read: Google does not issue it, and it is
/// refused as a format not read here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// No attestation: the authenticator says nothing of itself, or the
    /// browser took what it said away.
    None,
    /// The authenticator signs with the passkey itself, which says only
    /// that it holds the key, or with a key a certificate vouches for.
    Packed,
    /// A Trusted Platform Module, such as a Windows computer's, signs a
    /// description of the key it holds.
    Tpm,
    /// An Android phone's secure hardware certifies the key, and the
    /// certificate describes it.
    AndroidKey,
    /// A security key of the FIDO U2F protocol signs what it registers.
    FidoU2f,
    /// Apple certifies the key, with a certificate that names the
    /// ceremony.
    Apple,
    /// Two or more statements of the other formats, each of which must
    /// hold, and each of a format the relying party allows.
    Compound,
}

impl Format {
    /// Every format read here.
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::Packed,
        Self::Tpm,
        Self::AndroidKey,
        Self::FidoU2f,
        Self::Apple,
        Self::Compound,
    ];

    /// Its name, as an attestation object's `fmt` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Packed => "packed",
            Self::Tpm => "tpm",
            Self::AndroidKey => "android-key",
            Self::FidoU2f => "fido-u2f",
            Self::Apple => "apple",
            Self::Compound => "compound",
        }
    }

    /// Whether it vouches by a chain of certificates alone, which a root
    /// must be given for.
    #[must_use]
    pub const fn chained(self) -> bool {
        !matches!(self, Self::None | Self::Packed | Self::Compound)
    }

    /// Whether a chain of certificates is ever read in it, so that a root
    /// can be given for it: in `compound` each statement's chain is
    /// checked to the roots of that statement's own format.
    const fn reads_chains(self) -> bool {
        !matches!(self, Self::None | Self::Compound)
    }
}

/// Whether an attestation whose chain reaches none of the relying party's
/// roots is taken.
///
/// A chain that reaches none still says the authenticator holds a key a
/// certificate was made for, and its certificates are checked as a chain;
/// it says nothing a root vouches for, so the record says it is
/// uncertified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Unrooted {
    /// It is refused.
    #[default]
    Refused,
    /// It is taken, and the record says it is uncertified.
    Allowed,
}

impl Unrooted {
    /// Every rule.
    pub const ALL: [Self; 2] = [Self::Refused, Self::Allowed];

    /// Its name in a configuration.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Allowed => "allowed",
        }
    }
}

/// Whether a ceremony run in a frame of another origin is taken where the
/// browser does not name the page the frame is in.
///
/// A browser names it in the client data's `topOrigin`, which is checked
/// against the relying party's top origins. One that does not write
/// `topOrigin`, as browsers before Web Authentication level 3 do not,
/// says only that the ceremony ran in a frame, and a ceremony from it may
/// have been framed by any page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum UnnamedTop {
    /// It is refused, as [`Kind::TopOrigin`].
    #[default]
    Refused,
    /// It is taken, for a relying party that takes a framed ceremony from
    /// such a browser and accepts that the page it was framed in is not
    /// known.
    Allowed,
}

impl UnnamedTop {
    /// Every rule.
    pub const ALL: [Self; 2] = [Self::Refused, Self::Allowed];

    /// Its name in a configuration.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Allowed => "allowed",
        }
    }
}

/// Where an Android key may be kept for its attestation to be taken.
///
/// A key the phone's secure hardware keeps cannot be copied out of it; a
/// key the operating system keeps in software can, by whoever controls
/// the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Keystore {
    /// Only in the phone's secure hardware: its trusted environment or a
    /// secure chip of its own.
    #[default]
    Hardware,
    /// In software too.
    Software,
}

impl Keystore {
    /// Every rule.
    pub const ALL: [Self; 2] = [Self::Hardware, Self::Software];

    /// Its name in a configuration.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hardware => "hardware",
            Self::Software => "software",
        }
    }
}

lunarlight_named::named!(Requirement);
lunarlight_named::named!(Counter);
lunarlight_named::named!(Backup);
lunarlight_named::named!(Format);
lunarlight_named::named!(Unrooted);
lunarlight_named::named!(UnnamedTop);
lunarlight_named::named!(Keystore);

/// A relying party: its id, the origins its pages and apps are at, and
/// what it takes from a passkey.
///
/// It is built once, by [`RelyingParty::builder`] or
/// [`RelyingParty::from_json`], and a configuration that could not hold is
/// refused then, not when the first person registers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelyingParty {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) origins: Vec<String>,
    pub(crate) top_origins: Vec<String>,
    pub(crate) unnamed_top: UnnamedTop,
    pub(crate) user_verification: Requirement,
    pub(crate) discoverable: Requirement,
    pub(crate) algorithms: Vec<i64>,
    pub(crate) formats: Vec<Format>,
    pub(crate) roots: Vec<(Format, Vec<Certificate>)>,
    pub(crate) status_list: Option<StatusList>,
    pub(crate) models: Option<Models>,
    pub(crate) unrooted: Unrooted,
    pub(crate) keystore: Keystore,
    pub(crate) counter: Counter,
    pub(crate) backup: Backup,
    pub(crate) lifetime: u32,
}

/// A relying party being configured, which [`Builder::build`] checks.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct Builder {
    party: RelyingParty,
}

impl RelyingParty {
    /// A relying party whose id is `id`, the domain its passkeys are for,
    /// and whose name a browser shows is `name`, with the defaults: the
    /// user verified, a passkey kept where it can be found, the
    /// [`ALGORITHMS`], `none` and `packed` self-attestation, no roots, no
    /// status list and any model, an attestation whose chain reaches none
    /// refused, an Android key only where its secure hardware keeps it, a
    /// counter that must go up where one counts, synced passkeys taken, and
    /// a challenge that stands for [`LIFETIME`] seconds. It has no origin
    /// yet, and takes a ceremony in a frame of another origin from no page.
    pub fn builder(id: &str, name: &str) -> Builder {
        Builder {
            party: Self {
                id: id.to_owned(),
                name: name.to_owned(),
                origins: Vec::new(),
                top_origins: Vec::new(),
                unnamed_top: UnnamedTop::default(),
                user_verification: Requirement::Required,
                discoverable: Requirement::Preferred,
                algorithms: ALGORITHMS.to_vec(),
                formats: vec![Format::None, Format::Packed],
                roots: Vec::new(),
                status_list: None,
                models: None,
                unrooted: Unrooted::default(),
                keystore: Keystore::default(),
                counter: Counter::default(),
                backup: Backup::default(),
                lifetime: LIFETIME,
            },
        }
    }

    /// The relying party a configuration's JSON describes: an object with
    /// `id`, `name` and `origins`, and, each where the default is not
    /// wanted, `top_origins`, `unnamed_top`, `user_verification`,
    /// `discoverable`,
    /// `algorithms` (COSE numbers), `formats`, `roots` (an object of each
    /// format's roots, a list of certificates in DER, each in base64 with
    /// its padding), `status_list` (Google's status list, the object it
    /// serves), `models` (the object [`Models::to_json`] writes),
    /// `unrooted`, `keystore`, `counter`, `backup` and `lifetime` (seconds).
    ///
    /// # Errors
    ///
    /// [`Kind::Configuration`] where the JSON is not such an object, and
    /// whatever [`Builder::build`] refuses.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        if json.len() > MOST_CONFIGURATION_BYTES {
            return Err(Kind::Configuration.into());
        }
        let value: Value = crate::encoding::json(json).ok_or(Kind::Configuration)?;
        let members = value.as_object().ok_or(Kind::Configuration)?;
        if members.keys().any(|name| !MEMBERS.contains(&name.as_str())) {
            return Err(Kind::Configuration.into());
        }
        let mut builder = Self::builder(
            text(members, "id")?.ok_or(Kind::Configuration)?,
            text(members, "name")?.ok_or(Kind::Configuration)?,
        );
        // In one order, whatever order they are written in, so that of two
        // members that are wrong the same one is named in every language.
        for name in MEMBERS {
            if let Some(value) = members.get(name) {
                builder = configured(builder, name, value)?;
            }
        }
        builder.build()
    }

    /// Its id, the domain its passkeys are for.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The origins of the pages and apps its ceremonies run on.
    #[must_use]
    pub fn origins(&self) -> &[String] {
        &self.origins
    }

    /// The COSE numbers of the algorithms it takes, in the order an
    /// authenticator is asked to prefer them.
    #[must_use]
    pub fn algorithms(&self) -> &[i64] {
        &self.algorithms
    }

    /// The roots a chain of `format` is checked to.
    #[must_use]
    pub fn roots(&self, format: Format) -> &[Certificate] {
        self.roots
            .iter()
            .find(|(given, _)| *given == format)
            .map_or(&[], |(_, roots)| roots)
    }

    /// Google's status list, which an Android key's chain is checked
    /// against, where it is given one.
    #[must_use]
    pub const fn status_list(&self) -> Option<&StatusList> {
        self.status_list.as_ref()
    }

    /// The models it takes, where it takes only an authenticator of one.
    #[must_use]
    pub const fn models(&self) -> Option<&Models> {
        self.models.as_ref()
    }

    /// Whether a format it takes can vouch by a chain, so that the options
    /// ask the browser to hand the authenticator's attestation over as it
    /// was made.
    pub(crate) fn wants_chains(&self) -> bool {
        self.models.is_some()
            || self.formats.iter().any(|format| {
                format.chained()
                    || (*format == Format::Packed
                        && (!self.roots(*format).is_empty() || self.unrooted == Unrooted::Allowed))
            })
    }

    /// Whether it takes a passkey whose key is for `algorithm`.
    pub(crate) fn takes(&self, algorithm: Algorithm) -> bool {
        self.algorithms
            .iter()
            .any(|number| Algorithm::from_cose(*number) == Some(algorithm))
    }
}

/// The members of a configuration, in the order they are read in.
const MEMBERS: [&str; 17] = [
    "id",
    "name",
    "origins",
    "top_origins",
    "unnamed_top",
    "user_verification",
    "discoverable",
    "algorithms",
    "formats",
    "roots",
    "status_list",
    "models",
    "unrooted",
    "keystore",
    "counter",
    "backup",
    "lifetime",
];

/// `builder`, with the member `name` of a configuration set to `value`.
fn configured(builder: Builder, name: &str, value: &Value) -> Result<Builder, Error> {
    let word = || value.as_str().ok_or(Kind::Configuration);
    Ok(match name {
        "id" | "name" => builder,
        "origins" => texts(value)?.into_iter().fold(builder, Builder::origin),
        "top_origins" => texts(value)?.into_iter().fold(builder, Builder::top_origin),
        "unnamed_top" => {
            builder.unnamed_top(UnnamedTop::named(word()?).ok_or(Kind::Configuration)?)
        }
        "user_verification" => {
            builder.user_verification(Requirement::named(word()?).ok_or(Kind::Configuration)?)
        }
        "discoverable" => {
            builder.discoverable(Requirement::named(word()?).ok_or(Kind::Configuration)?)
        }
        "algorithms" => builder.algorithms(
            &value
                .as_array()
                .ok_or(Kind::Configuration)?
                .iter()
                .map(|number| number.as_i64().ok_or(Kind::Configuration))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        "formats" => {
            let names = texts(value)?;
            let mut formats = Vec::with_capacity(names.len());
            for name in names {
                formats.push(Format::named(name).ok_or(Kind::Formats)?);
            }
            builder.formats(&formats)
        }
        "roots" => roots(builder, value)?,
        "status_list" => {
            value.as_object().ok_or(Kind::Configuration)?;
            builder.status_list(StatusList::of(value)?)
        }
        "models" => {
            value.as_object().ok_or(Kind::Configuration)?;
            builder.models(Models::of(value)?)
        }
        "unrooted" => builder.unrooted(Unrooted::named(word()?).ok_or(Kind::Configuration)?),
        "keystore" => builder.keystore(Keystore::named(word()?).ok_or(Kind::Configuration)?),
        "counter" => builder.counter(Counter::named(word()?).ok_or(Kind::Configuration)?),
        "backup" => builder.backup(Backup::named(word()?).ok_or(Kind::Configuration)?),
        // A lifetime past what a `u32` holds is past the most there is,
        // and refused as that.
        _ => builder.lifetime(
            u32::try_from(value.as_u64().ok_or(Kind::Configuration)?).unwrap_or(u32::MAX),
        ),
    })
}

/// `builder`, with the roots a configuration's `roots` gives: an object of
/// lists, each named by a format, its certificates in DER in base64 with
/// padding. The formats are read in the order [`Format::ALL`] names them,
/// whatever order they are written in, so that of two roots that are
/// wrong the same one is named in every language.
fn roots(mut builder: Builder, value: &Value) -> Result<Builder, Error> {
    let members = value.as_object().ok_or(Kind::Configuration)?;
    if members.keys().any(|name| Format::named(name).is_none()) {
        return Err(Kind::Roots.into());
    }
    for format in Format::ALL {
        let Some(listed) = members.get(format.name()) else {
            continue;
        };
        let mut read = Vec::new();
        for written in texts(listed)? {
            read.push(root(written)?);
        }
        builder = builder.roots(format, &read);
    }
    Ok(builder)
}

/// The root `written` writes, a certificate in DER in base64 with its
/// padding, as every configuration writes one.
pub(crate) fn root(written: &str) -> Result<Certificate, Error> {
    let der = decode_base64(written).ok_or(Error::new(Kind::Roots))?;
    Certificate::read(&der).map_err(|_| Error::new(Kind::Roots))
}

/// The text of the member `name`, where it has one.
fn text<'a>(members: &'a Map<String, Value>, name: &str) -> Result<Option<&'a str>, Error> {
    members
        .get(name)
        .map(|value| {
            value
                .as_str()
                .ok_or_else(|| Error::new(Kind::Configuration))
        })
        .transpose()
}

/// The texts of a list.
pub(crate) fn texts(value: &Value) -> Result<Vec<&str>, Error> {
    value
        .as_array()
        .ok_or(Kind::Configuration)?
        .iter()
        .map(|item| item.as_str().ok_or_else(|| Error::new(Kind::Configuration)))
        .collect()
}

impl Builder {
    /// The same relying party, its ceremonies also running at `origin`:
    /// `https://` and a host with a port where it is not 443, `http://`
    /// and `localhost` or a name under it while it is developed, or
    /// `android:apk-key-hash:` and the SHA-256 of an Android app's signing
    /// certificate in base64url. It is compared with what the browser or
    /// the app writes byte for byte.
    pub fn origin(mut self, origin: &str) -> Self {
        self.party.origins.push(origin.to_owned());
        self
    }

    /// The same relying party, taking a ceremony run in a frame of another
    /// origin, on a page at `origin`. With none, which is the default, a
    /// ceremony in such a frame is refused. The browser names the page, and
    /// one that does not is refused unless [`Builder::unnamed_top`] says
    /// otherwise.
    pub fn top_origin(mut self, origin: &str) -> Self {
        self.party.top_origins.push(origin.to_owned());
        self
    }

    /// The same relying party, treating a ceremony in a frame of another
    /// origin whose browser does not name the page it is on as
    /// `unnamed_top` says.
    pub const fn unnamed_top(mut self, unnamed_top: UnnamedTop) -> Self {
        self.party.unnamed_top = unnamed_top;
        self
    }

    /// The same relying party, asking for the user to be verified as
    /// `verification` says.
    pub const fn user_verification(mut self, verification: Requirement) -> Self {
        self.party.user_verification = verification;
        self
    }

    /// The same relying party, asking for a passkey that can be found with
    /// no id named as `discoverable` says.
    pub const fn discoverable(mut self, discoverable: Requirement) -> Self {
        self.party.discoverable = discoverable;
        self
    }

    /// The same relying party, taking the algorithms of these COSE numbers,
    /// in this order of preference.
    pub fn algorithms(mut self, numbers: &[i64]) -> Self {
        numbers.clone_into(&mut self.party.algorithms);
        self
    }

    /// The same relying party, taking attestation in these formats.
    pub fn formats(mut self, formats: &[Format]) -> Self {
        formats.clone_into(&mut self.party.formats);
        self
    }

    /// The same relying party, checking a chain of `format` to `roots`, in
    /// place of any it was given for that format. A chain is checked to the
    /// roots of its own format alone.
    pub fn roots(mut self, format: Format, roots: &[Certificate]) -> Self {
        self.party.roots.retain(|(given, _)| *given != format);
        if !roots.is_empty() {
            self.party.roots.push((format, roots.to_vec()));
        }
        self
    }

    /// The same relying party, checking an Android key's chain against
    /// Google's status list `list`, in place of any it was given: a chain
    /// one of whose certificates it names is refused.
    pub fn status_list(mut self, list: StatusList) -> Self {
        self.party.status_list = Some(list);
        self
    }

    /// The same relying party, taking only an authenticator of one of
    /// `models` that is not refused, in place of any it was given: each
    /// attestation is checked to the roots of the model it names, and one
    /// that names none, or that nothing but the passkey itself vouches for,
    /// is refused.
    ///
    /// They stand in place of the roots of each format, so none is given
    /// beside them, and the formats taken are those that vouch by a chain:
    /// [`Format::None`] says nothing of a model.
    pub fn models(mut self, models: Models) -> Self {
        self.party.models = Some(models);
        self
    }

    /// The same relying party, treating an attestation whose chain reaches
    /// none of its roots as `unrooted` says.
    pub const fn unrooted(mut self, unrooted: Unrooted) -> Self {
        self.party.unrooted = unrooted;
        self
    }

    /// The same relying party, taking an Android key where `keystore` says
    /// it may be kept.
    pub const fn keystore(mut self, keystore: Keystore) -> Self {
        self.party.keystore = keystore;
        self
    }

    /// The same relying party, treating a counter that did not go up as
    /// `counter` says.
    pub const fn counter(mut self, counter: Counter) -> Self {
        self.party.counter = counter;
        self
    }

    /// The same relying party, treating a passkey that can be backed up as
    /// `backup` says.
    pub const fn backup(mut self, backup: Backup) -> Self {
        self.party.backup = backup;
        self
    }

    /// The same relying party, its challenges standing for `seconds`.
    pub const fn lifetime(mut self, seconds: u32) -> Self {
        self.party.lifetime = seconds;
        self
    }

    /// The relying party, where its configuration holds.
    ///
    /// # Errors
    ///
    /// The first of these that is wrong: [`Kind::RpId`], the id is not a
    /// domain in lower case; [`Kind::User`], the name is empty or longer
    /// than [`MOST_NAME_BYTES`]; [`Kind::Origins`], [`Kind::TopOrigins`],
    /// [`Kind::Algorithms`], [`Kind::Formats`], [`Kind::Roots`],
    /// [`Kind::StatusList`] and [`Kind::Models`], as each says; and
    /// [`Kind::Lifetime`].
    pub fn build(self) -> Result<RelyingParty, Error> {
        let party = self.party;
        if !is_domain(&party.id) {
            return Err(Kind::RpId.into());
        }
        if party.name.is_empty() || party.name.len() > MOST_NAME_BYTES {
            return Err(Kind::User.into());
        }
        if party.origins.is_empty()
            || !listed_once(&party.origins, |origin| is_origin(origin, true))
        {
            return Err(Kind::Origins.into());
        }
        if !listed_once(&party.top_origins, |origin| is_origin(origin, false)) {
            return Err(Kind::TopOrigins.into());
        }
        if party.algorithms.is_empty()
            || !listed_once(&party.algorithms, |number| signs_passkeys(*number))
        {
            return Err(Kind::Algorithms.into());
        }
        // `compound` holds statements of the other formats, so with no
        // other format it takes nothing.
        let alone = party
            .formats
            .iter()
            .all(|format| *format == Format::Compound);
        if alone || !listed_once(&party.formats, |_| true) {
            return Err(Kind::Formats.into());
        }
        // A root given where no chain is read, or for a format that is not
        // taken, is a mistake the caller would not see otherwise; and a
        // format that vouches by a chain alone, with no root to check it
        // to, takes nothing unless the caller takes what reaches none.
        let misplaced = party.roots.iter().any(|(format, roots)| {
            !format.reads_chains()
                || !party.formats.contains(format)
                || !listed_once(roots, |_| true)
        });
        let rootless = party.formats.iter().any(|format| {
            format.chained()
                && party.roots(*format).is_empty()
                && party.unrooted == Unrooted::Refused
                && party.models.is_none()
        });
        if misplaced || rootless {
            return Err(Kind::Roots.into());
        }
        // A status list is read for Android keys alone, so one given where
        // none is taken is a mistake, as a misplaced root is.
        if party.status_list.is_some() && !party.formats.contains(&Format::AndroidKey) {
            return Err(Kind::StatusList.into());
        }
        // Models hold their own roots, and take only what is vouched for by
        // them. What says otherwise beside them would be passed over, or let
        // in what they refuse, so it is a mistake too.
        let astray = party.models.as_ref().is_some_and(|models| {
            models.models().is_empty()
                || !party.roots.is_empty()
                || party.formats.contains(&Format::None)
                || party.unrooted == Unrooted::Allowed
        });
        if astray {
            return Err(Kind::Models.into());
        }
        if !(FEWEST_LIFETIME..=MOST_LIFETIME).contains(&party.lifetime) {
            return Err(Kind::Lifetime.into());
        }
        Ok(party)
    }
}

/// Whether every item of `items` is `fit` and none is given twice.
pub(crate) fn listed_once<T: PartialEq>(items: &[T], fit: impl Fn(&T) -> bool) -> bool {
    items
        .iter()
        .enumerate()
        .all(|(at, item)| fit(item) && !items.get(..at).unwrap_or_default().contains(item))
}

/// Whether the COSE number `number` names an algorithm a passkey signs
/// with: a public key's, and not RSA over SHA-1, which only a TPM's
/// attestation is still signed with.
fn signs_passkeys(number: i64) -> bool {
    Algorithm::from_cose(number).is_some_and(|algorithm| {
        algorithm.key() != KeyKind::Shared && algorithm != Algorithm::RsaPkcs1Sha1
    })
}

#[cfg(test)]
mod tests;
