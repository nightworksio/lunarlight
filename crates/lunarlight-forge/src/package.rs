//! The packages a forge's registry holds: an owner's on GitHub and
//! Forgejo, which name the repository each is linked to, and a project's or
//! a group's on GitLab; listed, or read back by a poll.

use jiff::Timestamp;
use lunarlight_http::Stamped;
use serde::Deserialize;

use crate::answer::{Counted, at_any, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::info::{HubInfo, RepositoryInfo};
use crate::list::{List, Weighed};
use crate::owned::Visibility;
use crate::owner::{Owner, OwnerKind};
use crate::poll::{Pollable, sealed};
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
    linked: Option<RepositoryInfo>,
    repository_id: Option<u64>,
    visibility: Option<Visibility>,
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
        self.linked.as_ref().map(RepositoryInfo::path)
    }

    /// The repository it is linked to, as the forge describes it beside
    /// the package: GitHub's and Forgejo's with who may see it, its topics,
    /// its custom properties and the rest, each where the forge says, and
    /// the project of a package a GitLab group lists by its path and its id
    /// alone. A repository may be seen by fewer than the package's own
    /// [`visibility`](Self::visibility) says, so a caller that shows both
    /// holds them to the stricter.
    #[must_use]
    pub const fn linked(&self) -> Option<&RepositoryInfo> {
        self.linked.as_ref()
    }

    /// The id of the repository it is linked to, where the forge names
    /// one: GitHub's and Forgejo's, and on GitLab its project's, which
    /// stays the same where the repository is renamed or moved.
    #[must_use]
    pub const fn repository_id(&self) -> Option<u64> {
        self.repository_id
    }

    /// Who may see it, where the forge says: GitHub's package's own
    /// visibility, and on Forgejo its owner's, which a package takes, a
    /// `limited` owner's seen by anyone signed in, as internal. GitLab's is
    /// its project's, which it does not name.
    #[must_use]
    pub const fn visibility(&self) -> Option<Visibility> {
        self.visibility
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

/// The owner of a Forgejo package, as Forgejo names who may see it.
#[derive(Deserialize)]
struct JoOwner {
    visibility: Option<String>,
}

/// What Forgejo calls an owner seen by anyone signed in.
const LIMITED: &str = "limited";

/// A package, as GitHub lists an owner's.
#[derive(Deserialize)]
struct HubPackage {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    package_type: String,
    html_url: Option<String>,
    repository: Option<HubInfo>,
    visibility: Option<String>,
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
    project_id: Option<Counted>,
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
    repository: Option<HubInfo>,
    owner: Option<JoOwner>,
    created_at: Option<String>,
}

/// A package as a poll weighs it: by its id and when it was published,
/// which never changes, so one the poll before read is known by its id.
fn weighed(package: Package) -> Weighed<Package> {
    (
        Stamped::new(package.id.to_string(), package.created),
        Some(package),
    )
}

/// The packages one page of `forge`'s lists, each weighed as a poll does.
fn page(forge: Forge, body: &[u8]) -> Result<Vec<Weighed<Package>>, Error> {
    let read: Vec<Package> = match forge {
        Forge::GitHub => json::<Vec<HubPackage>>(body)?
            .into_iter()
            .map(|package| {
                let linked = package.repository.map(|linked| linked.read(forge));
                Ok(Package {
                    id: package.id,
                    name: package.name,
                    kind: package.package_type,
                    version: None,
                    tags: Vec::new(),
                    repository_id: linked.as_ref().and_then(RepositoryInfo::id),
                    linked,
                    visibility: package.visibility.as_deref().map(Visibility::named),
                    url: package.html_url,
                    created: at_any(package.created_at.as_deref())?,
                    updated: at_any(package.updated_at.as_deref())?,
                })
            })
            .collect::<Result<_, Error>>()?,
        Forge::GitLab => json::<Vec<LabPackage>>(body)?
            .into_iter()
            .map(|package| {
                let id = package.project_id.map(|Counted(id)| id);
                Ok(Package {
                    id: package.id,
                    name: package.name,
                    kind: package.package_type,
                    version: package.version,
                    tags: Vec::new(),
                    linked: package.project_path.map(|path| RepositoryInfo {
                        id,
                        ..RepositoryInfo::at(path)
                    }),
                    repository_id: id,
                    visibility: None,
                    url: package.links.and_then(|links| links.web_path),
                    created: at_any(package.created_at.as_deref())?,
                    updated: None,
                })
            })
            .collect::<Result<_, Error>>()?,
        Forge::Forgejo => json::<Vec<JoPackage>>(body)?
            .into_iter()
            .map(|package| {
                let visibility = package
                    .owner
                    .and_then(|owner| owner.visibility)
                    .map(|said| match said.as_str() {
                        LIMITED => Visibility::Internal,
                        said => Visibility::named(said),
                    });
                let linked = package.repository.map(|linked| linked.read(forge));
                Ok(Package {
                    id: package.id,
                    name: package.name,
                    kind: package.kind,
                    version: package.version,
                    tags: Vec::new(),
                    repository_id: linked.as_ref().and_then(RepositoryInfo::id),
                    linked,
                    visibility,
                    url: package.html_url,
                    created: at_any(package.created_at.as_deref())?,
                    updated: None,
                })
            })
            .collect::<Result<_, Error>>()?,
    };
    Ok(read.into_iter().map(weighed).collect())
}

/// The versions one page of GitHub's lists of the package `of` names, its
/// type and its name parted by the first `/`, each weighed as a poll does.
fn versions(_forge: Forge, of: &str, body: &[u8]) -> Result<Vec<Weighed<Package>>, Error> {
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
                linked: None,
                repository_id: None,
                visibility: None,
                url: version.html_url,
                created: at_any(version.created_at.as_deref())?,
                updated: at_any(version.updated_at.as_deref())?,
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok(items.into_iter().map(weighed).collect())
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
        Ok(List::of_stamped(self.api(), first, page))
    }

    /// The flow that lists the versions of its GitHub package `name` of
    /// the type `kind`, each with its container's tags, in the order GitHub
    /// lists them, which its documentation does not name: a caller that
    /// polls them and takes it to be the newest first says so by
    /// [`newest_first`](List::newest_first).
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
        Ok(List::of_stamped_below(self.api(), first, versions, &of))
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
        Ok(List::stamped(self, &tail, page))
    }
}

impl List<Package> {
    /// The same listing, which the caller says is the newest published
    /// first: a poll of it stops at the page that reaches what the poll
    /// before had read, and asks its first page with the cursor's
    /// validators, so a poll that finds nothing new is one request, which
    /// the forge answers that nothing changed.
    ///
    /// GitLab, asked so, and Forgejo list packages the newest first, and
    /// are read back so whatever is said. GitHub's documentation names no
    /// order for a package's [versions](Owner::package_versions), though
    /// each example it shows lists the newest first, and none for an
    /// owner's packages. So a poll of either reads the listing whole unless
    /// this is said. Where it is said of a listing in another order, a poll
    /// passes over what was published since on a page past the one it
    /// stops at.
    #[must_use]
    pub const fn newest_first(self) -> Self {
        self.said_newest_first()
    }
}

impl sealed::Sealed for Package {
    /// On GitHub, which says nothing of the order it lists an owner's
    /// packages or a package's versions in, so a poll reads the listing
    /// whole, and asks with no validators, as a first page that did not
    /// change says nothing of those past it, unless the caller says it is
    /// [`newest_first`](List::newest_first). GitLab, asked so, and Forgejo
    /// list each version the newest first, so a poll reads them back to
    /// one the poll before had read.
    fn by_made(forge: Forge) -> bool {
        forge == Forge::GitHub
    }
}
impl Pollable for Package {}

#[cfg(test)]
mod tests;
