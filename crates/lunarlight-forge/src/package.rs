//! The packages a forge's registry holds: an owner's on GitHub and
//! Forgejo, which name the repository each is linked to, and a project's or
//! a group's on GitLab.

use jiff::Timestamp;
use serde::Deserialize;

use crate::answer::{at_any, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::list::{End, List, Page};
use crate::owner::{Owner, OwnerKind};
use crate::repository::{Repository, queried, segment};

/// A package, or one version of it, as any of the forges lists it.
///
/// GitHub lists an owner's packages, and each package's versions apart;
/// GitLab and Forgejo list each version as a package of its own, with its
/// version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    id: u64,
    name: String,
    kind: String,
    version: Option<String>,
    tags: Vec<String>,
    repository: Option<String>,
    url: Option<String>,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
}

impl Package {
    /// Its id, or its version's, on the forge.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its type, as the forge names it: `container`, `npm`, `maven` and
    /// the like.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Its version, where it is one: GitHub's version's name, which is a
    /// digest for a container's, and GitLab's and Forgejo's `version`.
    /// Nothing for a package GitHub lists, whose versions are listed apart.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// The tags of a container's version, on GitHub.
    #[must_use]
    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// The full path of the repository it is linked to, where the forge
    /// names one: GitHub's and Forgejo's, and the project of a package a
    /// GitLab group lists.
    #[must_use]
    pub fn repository(&self) -> Option<&str> {
        self.repository.as_deref()
    }

    /// Its web page as the forge names it: a URL on GitHub and Forgejo, and
    /// on GitLab its path on the instance's web host, which is all GitLab
    /// names.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// When it, or its version, was published.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it last changed, on GitHub.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }
}

/// A repository, as a package names the one it is linked to.
#[derive(Deserialize)]
struct Linked {
    full_name: String,
}

/// A package, as GitHub lists an owner's.
#[derive(Deserialize)]
struct HubPackage {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    package_type: String,
    html_url: Option<String>,
    repository: Option<Linked>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

/// What GitHub says a version holds.
#[derive(Deserialize)]
struct HubMetadata {
    package_type: Option<String>,
    container: Option<HubContainer>,
}

/// A container's version, as GitHub describes its tags.
#[derive(Deserialize)]
struct HubContainer {
    #[serde(default)]
    tags: Vec<String>,
}

/// A package's version, as GitHub lists them.
#[derive(Deserialize)]
struct HubVersion {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    html_url: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
    metadata: Option<HubMetadata>,
}

/// The links GitLab gives a package.
#[derive(Deserialize)]
struct LabLinks {
    web_path: Option<String>,
}

/// A package's version, as GitLab lists a project's or a group's.
#[derive(Deserialize)]
struct LabPackage {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    version: Option<String>,
    package_type: String,
    project_path: Option<String>,
    created_at: Option<String>,
    #[serde(rename = "_links")]
    links: Option<LabLinks>,
}

/// A package's version, as Forgejo lists an owner's.
#[derive(Deserialize)]
struct JoPackage {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    version: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    html_url: Option<String>,
    repository: Option<Linked>,
    created_at: Option<String>,
}

/// The packages one page of `forge`'s lists, and how many.
fn page(forge: Forge, body: &[u8]) -> Result<(Vec<Package>, usize), Error> {
    let read: Vec<Package> = match forge {
        Forge::GitHub => json::<Vec<HubPackage>>(body)?
            .into_iter()
            .map(|package| {
                Ok(Package {
                    id: package.id,
                    name: package.name,
                    kind: package.package_type,
                    version: None,
                    tags: Vec::new(),
                    repository: package.repository.map(|linked| linked.full_name),
                    url: package.html_url,
                    created: at_any(package.created_at.as_deref())?,
                    updated: at_any(package.updated_at.as_deref())?,
                })
            })
            .collect::<Result<_, Error>>()?,
        Forge::GitLab => json::<Vec<LabPackage>>(body)?
            .into_iter()
            .map(|package| {
                Ok(Package {
                    id: package.id,
                    name: package.name,
                    kind: package.package_type,
                    version: package.version,
                    tags: Vec::new(),
                    repository: package.project_path,
                    url: package.links.and_then(|links| links.web_path),
                    created: at_any(package.created_at.as_deref())?,
                    updated: None,
                })
            })
            .collect::<Result<_, Error>>()?,
        Forge::Forgejo => json::<Vec<JoPackage>>(body)?
            .into_iter()
            .map(|package| {
                Ok(Package {
                    id: package.id,
                    name: package.name,
                    kind: package.kind,
                    version: package.version,
                    tags: Vec::new(),
                    repository: package.repository.map(|linked| linked.full_name),
                    url: package.html_url,
                    created: at_any(package.created_at.as_deref())?,
                    updated: None,
                })
            })
            .collect::<Result<_, Error>>()?,
    };
    let listed = read.len();
    Ok((read, listed))
}

/// The versions one page of GitHub's lists of the package `of` names, its
/// type and its name parted by the first `/`.
fn versions(_forge: Forge, of: &str, body: &[u8]) -> Result<Page<Package>, Error> {
    let (kind, name) = of.split_once('/').unwrap_or((of, ""));
    let items: Vec<Package> = json::<Vec<HubVersion>>(body)?
        .into_iter()
        .map(|version| {
            let metadata = version.metadata;
            let tags = metadata
                .as_ref()
                .and_then(|metadata| metadata.container.as_ref())
                .map(|container| container.tags.clone())
                .unwrap_or_default();
            Ok(Package {
                id: version.id,
                name: name.to_owned(),
                kind: metadata
                    .and_then(|metadata| metadata.package_type)
                    .unwrap_or_else(|| kind.to_owned()),
                version: Some(version.name),
                tags,
                repository: None,
                url: version.html_url,
                created: at_any(version.created_at.as_deref())?,
                updated: at_any(version.updated_at.as_deref())?,
            })
        })
        .collect::<Result<_, Error>>()?;
    let listed = items.len();
    Ok(Page {
        items,
        listed,
        end: End::Paged,
    })
}

/// `kind`, a package's type, as a value of a query, where it names one.
///
/// # Errors
///
/// [`Kind::BadName`] where it is empty or longer than is read.
fn typed(kind: Option<&str>, name: &str) -> Result<String, Error> {
    Ok(match kind {
        Some(kind) => format!("&{name}={}", queried(kind)?),
        None => String::new(),
    })
}

impl Owner {
    /// The flow that lists its packages of the type `kind`, or of every
    /// type where it names none: GitHub's an organization's or a user's
    /// packages, each with no version; Forgejo's each version of an
    /// owner's packages, the newest first; and GitLab's each version of a
    /// group's packages, the newest first.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where GitHub is asked for every type, as it
    /// lists one type at a time, and where a GitLab user's are asked for,
    /// as GitLab keeps packages in projects and groups alone; and
    /// [`Kind::BadName`] where `kind` is empty or longer than is read.
    pub fn packages(&self, kind: Option<&str>) -> Result<List<Package>, Error> {
        let forge = self.forge();
        let size = self.page_size();
        let first = match (forge, self.kind()) {
            (Forge::GitHub, _) if kind.is_none() => return Err(Error::new(Kind::Unsupported)),
            (Forge::GitHub, _) => format!(
                "{}/packages?per_page={size}{}",
                self.url(),
                typed(kind, "package_type")?
            ),
            (Forge::GitLab, OwnerKind::User) => return Err(Error::new(Kind::Unsupported)),
            (Forge::GitLab, _) => format!(
                "{}/packages?order_by=created_at&sort=desc&per_page={size}{}",
                self.url(),
                typed(kind, "package_type")?
            ),
            (Forge::Forgejo, _) => format!(
                "{}/packages/{}?limit={size}{}",
                self.api().base(),
                segment(self.login())?,
                typed(kind, "type")?
            ),
        };
        Ok(List::of(self.api(), first, page))
    }

    /// The flow that lists the versions of its GitHub package `name` of
    /// the type `kind`, the newest first, each with its container's tags.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, whose listing of
    /// packages lists each version already, and [`Kind::BadName`] where
    /// `kind` or `name` is empty, `.` or `..`, or longer than is read, or
    /// `kind` holds a `/`.
    pub fn package_versions(&self, kind: &str, name: &str) -> Result<List<Package>, Error> {
        if self.forge() != Forge::GitHub {
            return Err(Error::new(Kind::Unsupported));
        }
        if kind.contains('/') {
            return Err(Error::new(Kind::BadName));
        }
        let first = format!(
            "{}/packages/{}/{}/versions?per_page={}",
            self.url(),
            segment(kind)?,
            segment(name)?,
            self.page_size()
        );
        let of = format!("{kind}/{name}");
        Ok(List::of_below(self.api(), first, versions, &of))
    }
}

impl Repository {
    /// The flow that lists each version of a GitLab project's packages of
    /// the type `kind`, or of every type where it names none, the newest
    /// first.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, where a package is its
    /// owner's, which [`Owner::packages`] lists, and [`Kind::BadName`]
    /// where `kind` is empty or longer than is read.
    pub fn packages(&self, kind: Option<&str>) -> Result<List<Package>, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let size = self.api().read_within().page_on(Forge::GitLab);
        let tail = format!(
            "/packages?order_by=created_at&sort=desc&per_page={size}{}",
            typed(kind, "package_type")?
        );
        Ok(List::new(self, &tail, page))
    }
}

#[cfg(test)]
mod tests;
