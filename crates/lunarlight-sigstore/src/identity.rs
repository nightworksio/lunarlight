//! Who signed: the identity Fulcio wrote into the signing certificate, and
//! the one a caller expects.

use std::fmt;

use lunarlight_crypto::der::{self, Tag};
use lunarlight_crypto::x509::{AlternativeName, Certificate};
use lunarlight_glob::{Glob, Options};

use crate::error::{Error, Kind};

/// The extension Fulcio writes the issuer of an identity in, as a
/// `UTF8String`.
const ISSUER: &str = "1.3.6.1.4.1.57264.1.8";

/// The extension it wrote the issuer in before, as bare text.
const ISSUER_AS_TEXT: &str = "1.3.6.1.4.1.57264.1.1";

/// The type of the `otherName` a username is written as.
const USERNAME: &str = "1.3.6.1.4.1.57264.1.7";

/// What Fulcio says of an identity beside its name, from the token its
/// issuer signed: what was built, from what, and by whom, where the
/// identity is a build's. Each is an extension of the signing certificate,
/// `1.3.6.1.4.1.57264.1.9` to `.24` (Fulcio's `oid-info.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Claim {
    /// The build instructions that signed, as a URI with their ref.
    BuildSignerUri,
    /// The digest of those instructions.
    BuildSignerDigest,
    /// Whether the build ran on the platform's own machines.
    RunnerEnvironment,
    /// The repository that was built.
    SourceRepositoryUri,
    /// The digest of the commit that was built.
    SourceRepositoryDigest,
    /// The ref that was built.
    SourceRepositoryRef,
    /// The repository's identifier, which its name's next owner lacks.
    SourceRepositoryIdentifier,
    /// The repository's owner.
    SourceRepositoryOwnerUri,
    /// The owner's identifier.
    SourceRepositoryOwnerIdentifier,
    /// The top-level build instructions, as a URI with their ref.
    BuildConfigUri,
    /// The digest of the top-level build instructions.
    BuildConfigDigest,
    /// What started the build.
    BuildTrigger,
    /// The run of the build.
    RunInvocationUri,
    /// Whether the repository could be read by everybody then.
    SourceRepositoryVisibility,
    /// The environment the build deployed to.
    DeploymentEnvironment,
    /// The subject of the token.
    TokenSubject,
}

impl Claim {
    /// Every claim, in the order of their extensions.
    pub const ALL: [Self; 16] = [
        Self::BuildSignerUri,
        Self::BuildSignerDigest,
        Self::RunnerEnvironment,
        Self::SourceRepositoryUri,
        Self::SourceRepositoryDigest,
        Self::SourceRepositoryRef,
        Self::SourceRepositoryIdentifier,
        Self::SourceRepositoryOwnerUri,
        Self::SourceRepositoryOwnerIdentifier,
        Self::BuildConfigUri,
        Self::BuildConfigDigest,
        Self::BuildTrigger,
        Self::RunInvocationUri,
        Self::SourceRepositoryVisibility,
        Self::DeploymentEnvironment,
        Self::TokenSubject,
    ];

    /// The extension it is written in.
    #[must_use]
    pub const fn oid(self) -> &'static str {
        match self {
            Self::BuildSignerUri => "1.3.6.1.4.1.57264.1.9",
            Self::BuildSignerDigest => "1.3.6.1.4.1.57264.1.10",
            Self::RunnerEnvironment => "1.3.6.1.4.1.57264.1.11",
            Self::SourceRepositoryUri => "1.3.6.1.4.1.57264.1.12",
            Self::SourceRepositoryDigest => "1.3.6.1.4.1.57264.1.13",
            Self::SourceRepositoryRef => "1.3.6.1.4.1.57264.1.14",
            Self::SourceRepositoryIdentifier => "1.3.6.1.4.1.57264.1.15",
            Self::SourceRepositoryOwnerUri => "1.3.6.1.4.1.57264.1.16",
            Self::SourceRepositoryOwnerIdentifier => "1.3.6.1.4.1.57264.1.17",
            Self::BuildConfigUri => "1.3.6.1.4.1.57264.1.18",
            Self::BuildConfigDigest => "1.3.6.1.4.1.57264.1.19",
            Self::BuildTrigger => "1.3.6.1.4.1.57264.1.20",
            Self::RunInvocationUri => "1.3.6.1.4.1.57264.1.21",
            Self::SourceRepositoryVisibility => "1.3.6.1.4.1.57264.1.22",
            Self::DeploymentEnvironment => "1.3.6.1.4.1.57264.1.23",
            Self::TokenSubject => "1.3.6.1.4.1.57264.1.24",
        }
    }
}

/// Which kind of name the subject of an [`Identity`] is, as the certificate
/// writes it.
///
/// A name alone does not tell: a username may be spelt as an address is, and
/// is nobody's mailbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SubjectKind {
    /// An address of mail, a person's or a service's (`rfc822Name`).
    Address,
    /// The URI of a workload, such as a workflow with its ref
    /// (`uniformResourceIdentifier`).
    Uri,
    /// A username beside the domain that gives it, as `name!domain`, in the
    /// `otherName` Fulcio has for one.
    Username,
}

impl SubjectKind {
    /// Every kind a subject is of.
    pub const ALL: [Self; 3] = [Self::Address, Self::Uri, Self::Username];

    /// Its name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Address => "address",
            Self::Uri => "uri",
            Self::Username => "username",
        }
    }
}

/// The identity a signing certificate is for: its issuer, its name, and
/// what else Fulcio says of it.
///
/// It is public, as the certificate that names it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    issuer: String,
    subject: String,
    kind: SubjectKind,
    claims: Vec<(Claim, String)>,
}

impl Identity {
    /// The identity `certificate` names: an issuer, and exactly one name, an
    /// address, a URI or a username.
    pub(crate) fn of(certificate: &Certificate) -> Option<Self> {
        // The older extension speaks only where the newer is not there: one
        // that is there and cannot be read names nobody.
        let issuer = if let Some(held) = certificate.extension(ISSUER) {
            written(held.value())?
        } else {
            let held = certificate.extension(ISSUER_AS_TEXT)?;
            String::from_utf8(held.value().to_vec()).ok()?
        };
        let mut names = certificate.alternative_names().ok()?.into_iter();
        let (Some(name), None) = (names.next(), names.next()) else {
            return None;
        };
        let (kind, subject) = match name {
            AlternativeName::Email(name) => (SubjectKind::Address, name),
            AlternativeName::Uri(name) => (SubjectKind::Uri, name),
            AlternativeName::Other { oid, value } if oid == USERNAME => {
                (SubjectKind::Username, written(&value)?)
            }
            _ => return None,
        };
        let claims = Claim::ALL
            .into_iter()
            .filter_map(|claim| Some((claim, text(certificate, claim.oid())?)))
            .collect();
        Some(Self {
            issuer,
            subject,
            kind,
            claims,
        })
    }

    /// Who vouched for the identity: the URL of an `OpenID` provider.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// The identity: an address, the URI of a workload, such as a workflow
    /// with its ref, or a username, as [`subject_kind`](Self::subject_kind)
    /// says.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// Which kind of name the [`subject`](Self::subject) is.
    #[must_use]
    pub const fn subject_kind(&self) -> SubjectKind {
        self.kind
    }

    /// What Fulcio says of it by `claim`, where it says it.
    #[must_use]
    pub fn claim(&self, claim: Claim) -> Option<&str> {
        self.claims
            .iter()
            .find(|(held, _)| *held == claim)
            .map(|(_, text)| text.as_str())
    }
}

/// The text the extension `oid` of `certificate` holds as a `UTF8String`.
fn text(certificate: &Certificate, oid: &str) -> Option<String> {
    written(certificate.extension(oid)?.value())
}

/// The text the DER `value` holds as a `UTF8String`.
fn written(value: &[u8]) -> Option<String> {
    let content = der::whole(value, Tag::UTF8_STRING)?;
    String::from_utf8(content.to_vec()).ok()
}

/// What a text is held to: word for word, or by a pattern.
#[derive(Clone, PartialEq, Eq)]
pub struct Rule(Held);

/// How a rule holds a text.
#[derive(Clone, PartialEq, Eq)]
enum Held {
    Exactly(String),
    Like(Glob),
}

impl Rule {
    /// The rule that takes `text` alone, case included.
    #[must_use]
    pub fn exactly(text: impl Into<String>) -> Self {
        Self(Held::Exactly(text.into()))
    }

    /// The rule that takes what the glob `pattern` matches: `*` is any run
    /// of characters but `/`, and `?` any one but it, so a pattern names
    /// each part of a URI and none takes more than one.
    ///
    /// `https://github.com/acme/*/.github/workflows/release.yml@refs/tags/*`
    /// takes that workflow of any repository of `acme`'s, run on any tag
    /// without a `/`. Whoever can choose a part a `*` stands for chooses
    /// what is trusted, so leave none where a stranger can: an owner, or
    /// the ref of a workflow anybody may propose a change to.
    ///
    /// # Errors
    ///
    /// [`Kind::Rule`] where the pattern is longer than a glob is read, or
    /// spells nothing of what it takes but slashes: a rule that holds nobody
    /// to anything is none.
    pub fn like(pattern: &str) -> Result<Self, Error> {
        if pattern.chars().all(|one| matches!(one, '*' | '?' | '/')) {
            return Err(Kind::Rule.into());
        }
        let glob =
            Glob::with(pattern, Options::new().deep(false)).map_err(|_| Error::new(Kind::Rule))?;
        Ok(Self(Held::Like(glob)))
    }

    /// Whether it takes `text`.
    #[must_use]
    pub fn takes(&self, text: &str) -> bool {
        match &self.0 {
            Held::Exactly(exact) => exact == text,
            Held::Like(glob) => glob.matches(text),
        }
    }
}

/// Shows the text or the pattern it holds to.
impl fmt::Debug for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Held::Exactly(text) => f.debug_tuple("Exactly").field(text).finish(),
            Held::Like(glob) => f.debug_tuple("Like").field(&glob.as_str()).finish(),
        }
    }
}

/// The identity a signature is taken from.
///
/// Anybody can have Sigstore vouch for who they are, so a signature that is
/// merely valid says only that somebody signed. What a caller trusts is
/// this: who vouched, and for whom. Neither has a default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    issuer: Rule,
    subject: Rule,
    claims: Vec<(Claim, Rule)>,
}

impl Expected {
    /// An identity `issuer` takes the issuer of, and `subject` the name of.
    #[must_use]
    pub const fn new(issuer: Rule, subject: Rule) -> Self {
        Self {
            issuer,
            subject,
            claims: Vec::new(),
        }
    }

    /// The same identity, of which Fulcio says by `claim` what `rule`
    /// takes. One of which it says nothing by it is refused.
    #[must_use]
    pub fn claiming(mut self, claim: Claim, rule: Rule) -> Self {
        self.claims.push((claim, rule));
        self
    }

    /// That `identity` is the one expected.
    pub(crate) fn hold(&self, identity: &Identity) -> Result<(), Kind> {
        if !self.issuer.takes(identity.issuer()) {
            return Err(Kind::Issuer);
        }
        if !self.subject.takes(identity.subject()) {
            return Err(Kind::Subject);
        }
        let claimed = self
            .claims
            .iter()
            .all(|(claim, rule)| identity.claim(*claim).is_some_and(|text| rule.takes(text)));
        if claimed { Ok(()) } else { Err(Kind::Claim) }
    }
}

#[cfg(test)]
mod tests;
