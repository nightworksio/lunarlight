//! What an owner's repositories, their references and packages came to: a
//! branch or a tag made, a package published, a repository made or changed,
//! and an app's installation given other repositories. GitHub and Forgejo
//! send these; GitLab's push says a reference was made, and it sends none of
//! the rest to a project.

use serde::Deserialize;

use crate::answer::json;
use crate::api::Forge;
use crate::app::{HubInstallation, Installation};
use crate::branch::HEADS;
use crate::error::{Error, Kind};
use crate::info::{HubInfo, RepositoryInfo};

/// What a tag is named under, as a reference.
const TAGS: &str = "refs/tags/";

/// What GitHub and Forgejo call a branch made.
const BRANCH: &str = "branch";

/// What GitHub and Forgejo call a tag made.
const TAG: &str = "tag";

/// A branch or a tag made, as GitHub's and Forgejo's `create` says it. It
/// names no commit, which the push of the same reference does. GitHub sends
/// none where more than three tags are made at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateEvent {
    source: RepositoryInfo,
    name: String,
    said: String,
}

impl CreateEvent {
    /// The full path of the repository it was made in.
    #[must_use]
    pub fn repository(&self) -> &str {
        self.source.path()
    }

    /// The repository it was made in, as the delivery describes it.
    #[must_use]
    pub const fn source(&self) -> &RepositoryInfo {
        &self.source
    }

    /// The branch's name, where a branch was made.
    #[must_use]
    pub fn branch(&self) -> Option<&str> {
        (self.said == BRANCH).then_some(self.name.as_str())
    }

    /// The tag's name, where a tag was made.
    #[must_use]
    pub fn tag(&self) -> Option<&str> {
        (self.said == TAG).then_some(self.name.as_str())
    }

    /// The forge's own word for what was made: `branch` or `tag`.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }
}

/// A package's version published, changed or deleted, as GitHub's `package`
/// and `registry_package`, alike but for the name they hold it under, and
/// Forgejo's `package` say it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageEvent {
    source: Option<RepositoryInfo>,
    said: String,
    name: String,
    kind: String,
    version: Option<String>,
    url: Option<String>,
}

impl PackageEvent {
    /// The repository the package is linked to, as the delivery describes
    /// it, where it is linked to one: a package is its owner's, and an
    /// owner's webhook says those of no repository too.
    #[must_use]
    pub const fn source(&self) -> Option<&RepositoryInfo> {
        self.source.as_ref()
    }

    /// The forge's own word for what it did: GitHub's `published` and
    /// `updated`, Forgejo's `created` and `deleted`.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// The package's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its type, as the forge names it: `container`, `npm` and the like.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// The version it is of, where the forge says: a digest for a
    /// container's on GitHub.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// Its web page, where the forge names one.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
}

/// A repository made, deleted, renamed, moved, archived or shown to others,
/// as GitHub's and Forgejo's `repository` says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryEvent {
    source: RepositoryInfo,
    said: String,
}

impl RepositoryEvent {
    /// The full path of the repository, as it is after the event.
    #[must_use]
    pub fn repository(&self) -> &str {
        self.source.path()
    }

    /// The repository, as the delivery describes it after the event.
    #[must_use]
    pub const fn source(&self) -> &RepositoryInfo {
        &self.source
    }

    /// The forge's own word for what was done to it: `created`, `deleted`,
    /// and on GitHub `archived`, `renamed`, `transferred`, `privatized` and
    /// the like.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }
}

/// An app's installation given repositories or losing them, as GitHub's
/// `installation_repositories` says it, which every app is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallationRepositoriesEvent {
    installation: Installation,
    said: String,
    added: Vec<RepositoryInfo>,
    removed: Vec<RepositoryInfo>,
}

impl InstallationRepositoriesEvent {
    /// The installation, with the account or the enterprise it is on.
    #[must_use]
    pub const fn installation(&self) -> &Installation {
        &self.installation
    }

    /// GitHub's own word for what was done: `added` or `removed`.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// The repositories it was given.
    #[must_use]
    pub fn added(&self) -> &[RepositoryInfo] {
        &self.added
    }

    /// The repositories it lost. GitHub names none where an installation on
    /// all of an owner's repositories is held to some, so a caller that
    /// keeps a list of them reads it again.
    #[must_use]
    pub fn removed(&self) -> &[RepositoryInfo] {
        &self.removed
    }
}

/// A reference made, as GitHub, Forgejo and Gitea send it.
#[derive(Deserialize)]
struct HubCreate {
    #[serde(rename = "ref")]
    reference: String,
    ref_type: String,
    repository: HubInfo,
}

/// The `create` event `forge` sent as `body`. GitHub writes the name of what
/// was made, and Forgejo its reference in full.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not one.
pub(super) fn create(forge: Forge, body: &[u8]) -> Result<CreateEvent, Error> {
    let event: HubCreate = json(body)?;
    let under = if event.ref_type == TAG { TAGS } else { HEADS };
    let name = event
        .reference
        .strip_prefix(under)
        .unwrap_or(&event.reference)
        .to_owned();
    Ok(CreateEvent {
        source: event.repository.read(forge),
        name,
        said: event.ref_type,
    })
}

/// The version of a package, as GitHub names it in a delivery.
#[derive(Deserialize)]
struct HubVersion {
    version: Option<String>,
}

/// A package, as GitHub names it in a delivery.
#[derive(Deserialize)]
struct HubPackage {
    name: String,
    package_type: String,
    package_version: Option<HubVersion>,
    html_url: Option<String>,
}

/// A package event, as GitHub sends it, the package under the name of the
/// event: `package` or `registry_package`.
#[derive(Deserialize)]
struct HubPackaged {
    action: String,
    package: Option<HubPackage>,
    registry_package: Option<HubPackage>,
    repository: Option<HubInfo>,
}

/// A package's version, as Forgejo and Gitea name it in a delivery, with
/// the repository it is linked to.
#[derive(Deserialize)]
struct JoPackage {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    version: Option<String>,
    html_url: Option<String>,
    repository: Option<HubInfo>,
}

/// A package event, as Forgejo and Gitea send it.
#[derive(Deserialize)]
struct JoPackaged {
    action: String,
    package: JoPackage,
}

/// The package event `forge` sent as `body`.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not one.
pub(super) fn package(forge: Forge, body: &[u8]) -> Result<PackageEvent, Error> {
    if forge == Forge::Forgejo {
        let event: JoPackaged = json(body)?;
        return Ok(PackageEvent {
            source: event.package.repository.map(|linked| linked.read(forge)),
            said: event.action,
            name: event.package.name,
            kind: event.package.kind,
            version: event.package.version,
            url: event.package.html_url,
        });
    }
    let event: HubPackaged = json(body)?;
    let package = event
        .package
        .or(event.registry_package)
        .ok_or_else(|| Error::new(Kind::Malformed))?;
    Ok(PackageEvent {
        source: event.repository.map(|linked| linked.read(forge)),
        said: event.action,
        name: package.name,
        kind: package.package_type,
        version: package.package_version.and_then(|version| version.version),
        url: package.html_url,
    })
}

/// A repository event, as GitHub, Forgejo and Gitea send it.
#[derive(Deserialize)]
struct HubChanged {
    action: String,
    repository: HubInfo,
}

/// The repository event `forge` sent as `body`.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not one.
pub(super) fn repository(forge: Forge, body: &[u8]) -> Result<RepositoryEvent, Error> {
    let event: HubChanged = json(body)?;
    Ok(RepositoryEvent {
        source: event.repository.read(forge),
        said: event.action,
    })
}

/// An installation's repositories changed, as GitHub sends it.
#[derive(Deserialize)]
struct HubInstalled {
    action: String,
    installation: HubInstallation,
    repositories_added: Option<Vec<HubInfo>>,
    repositories_removed: Option<Vec<HubInfo>>,
}

/// The installation's change of repositories GitHub sent as `body`.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not one.
pub(super) fn installed(body: &[u8]) -> Result<InstallationRepositoriesEvent, Error> {
    let event: HubInstalled = json(body)?;
    let read = |named: Option<Vec<HubInfo>>| {
        named
            .unwrap_or_default()
            .into_iter()
            .map(|repository| repository.read(Forge::GitHub))
            .collect()
    };
    Ok(InstallationRepositoriesEvent {
        installation: event.installation.read()?,
        said: event.action,
        added: read(event.repositories_added),
        removed: read(event.repositories_removed),
    })
}

#[cfg(test)]
mod tests;
