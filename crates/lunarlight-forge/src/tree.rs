//! What lies below a path of a repository at a branch, a tag or a commit:
//! every file, link, directory and submodule, however deep.

use serde::Deserialize;

use crate::answer::json;
use crate::api::Forge;
use crate::error::Error;
use crate::file::{checked_path, path_segments};
use crate::list::{End, List, Page};
use crate::repository::{Repository, queried, segment};

/// The mode git gives an executable file.
const EXECUTABLE: &str = "100755";

/// The mode git gives a symbolic link.
const LINK: &str = "120000";

/// What an entry of a tree is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EntryKind {
    /// A file.
    File,
    /// A file git marks executable.
    Executable,
    /// A symbolic link, whose blob holds where it leads.
    Link,
    /// A directory.
    Directory,
    /// A submodule: a commit of another repository.
    Submodule,
}

impl EntryKind {
    /// Every kind.
    pub const ALL: [Self; 5] = [
        Self::File,
        Self::Executable,
        Self::Link,
        Self::Directory,
        Self::Submodule,
    ];

    /// Its name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Executable => "executable",
            Self::Link => "link",
            Self::Directory => "directory",
            Self::Submodule => "submodule",
        }
    }

    /// The kind of an entry of git's `kind` and `mode`; none for an object
    /// git has no tree entry of.
    fn of(kind: &str, mode: &str) -> Option<Self> {
        match (kind, mode) {
            ("blob", EXECUTABLE) => Some(Self::Executable),
            ("blob", LINK) => Some(Self::Link),
            ("blob", _) => Some(Self::File),
            ("tree", _) => Some(Self::Directory),
            ("commit", _) => Some(Self::Submodule),
            _ => None,
        }
    }
}

/// One entry of a tree.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Entry {
    path: String,
    sha: String,
    kind: EntryKind,
}

impl Entry {
    /// Its path, from the repository's root.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The sha of its object: a blob's, a tree's, or a submodule's commit.
    #[must_use]
    pub fn sha(&self) -> &str {
        &self.sha
    }

    /// What it is.
    #[must_use]
    pub const fn kind(&self) -> EntryKind {
        self.kind
    }
}

/// An entry, as GitHub's and Forgejo's Git trees API answer it, its path
/// from the tree listed.
#[derive(Deserialize)]
struct HubEntry {
    path: String,
    mode: String,
    #[serde(rename = "type")]
    kind: String,
    sha: String,
}

/// A tree, as GitHub's and Forgejo's Git trees API answer it.
#[derive(Deserialize)]
struct HubTree {
    tree: Option<Vec<HubEntry>>,
    #[serde(default)]
    truncated: bool,
}

/// An entry, as GitLab's repository tree API answers it, its path from
/// the repository's root.
#[derive(Deserialize)]
struct LabEntry {
    id: String,
    path: String,
    mode: String,
    #[serde(rename = "type")]
    kind: String,
}

/// The entries one page of `forge`'s lists of the tree at `below`.
///
/// GitHub answers a tree in one page, and cuts it short past its own limit,
/// which it says; Forgejo pages it, and says by `truncated` that there are
/// more pages, which are read as any listing's are; GitLab pages it as
/// any listing.
fn page(forge: Forge, below: &str, body: &[u8]) -> Result<Page<Entry>, Error> {
    let from = |path: &str| match below {
        "" => path.to_owned(),
        below => format!("{below}/{path}"),
    };
    let (read, end): (Vec<(String, String, String, String)>, End) = match forge {
        Forge::GitLab => {
            let entries: Vec<LabEntry> = json(body)?;
            let read = entries
                .into_iter()
                .map(|entry| (entry.path, entry.id, entry.kind, entry.mode))
                .collect();
            (read, End::Paged)
        }
        Forge::GitHub | Forge::Forgejo => {
            let tree: HubTree = json(body)?;
            let end = match (forge, tree.truncated) {
                (Forge::GitHub, true) => End::Cut,
                (Forge::GitHub, false) => End::Last,
                _ => End::Paged,
            };
            let read = tree
                .tree
                .unwrap_or_default()
                .into_iter()
                .map(|entry| (from(&entry.path), entry.sha, entry.kind, entry.mode))
                .collect();
            (read, end)
        }
    };
    let listed = read.len();
    let items = read
        .into_iter()
        .filter_map(|(path, sha, kind, mode)| {
            let kind = EntryKind::of(&kind, &mode)?;
            Some(Entry { path, sha, kind })
        })
        .collect();
    Ok(Page { items, listed, end })
}

impl Repository {
    /// The flow that lists what lies below `path`, or below the root where
    /// it names none, at `reference`, a branch, a tag or a commit: every
    /// entry, however deep, in the order the forge lists them, or nothing
    /// where there is no such path or reference.
    ///
    /// GitHub lists a tree in one answer and cuts it short past its own
    /// limit, which the listing says by not being
    /// [`whole`](crate::Listed::whole); Forgejo and GitLab list it page by
    /// page.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `reference` is empty,
    /// `.` or `..`, or longer than is read, and
    /// [`Kind::BadPath`](crate::Kind::BadPath) where `path` is not a path.
    pub fn tree(&self, reference: &str, path: Option<&str>) -> Result<List<Entry>, Error> {
        let path = path.map(checked_path).transpose()?;
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let tail = match forge {
            Forge::GitLab => {
                let below = path.map_or_else(String::new, |path| {
                    format!(
                        "path={}&",
                        url::form_urlencoded::byte_serialize(path.as_bytes()).collect::<String>()
                    )
                });
                format!(
                    "/repository/tree?{below}ref={}&recursive=true&per_page={size}",
                    queried(reference)?
                )
            }
            Forge::GitHub | Forge::Forgejo => {
                let tree = match path {
                    Some(path) => format!("{}:{}", segment(reference)?, path_segments(path)),
                    None => segment(reference)?,
                };
                let query = match forge {
                    Forge::GitHub => "recursive=1".to_owned(),
                    _ => format!("recursive=true&per_page={size}"),
                };
                format!("/git/trees/{tree}?{query}")
            }
        };
        Ok(List::below(self, &tail, page, path.unwrap_or_default()))
    }
}

#[cfg(test)]
mod tests;
