//! What lies below a path of a repository at a branch, a tag or a commit:
//! every file, link, directory and submodule, however deep, or those of one
//! directory alone.

use lunarlight_http::status;
use serde::Deserialize;

use crate::answer::{Counted, json};
use crate::api::Forge;
use crate::error::Error;
use crate::file::{checked_path, path_segments};
use crate::list::{End, List, Page};
use crate::repository::{Repository, queried, segment};

#[cfg(feature = "contents")]
mod confirming;

#[cfg(feature = "contents")]
pub use confirming::Confirming;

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
    size: Option<u64>,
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

    /// How many bytes its blob holds, where the forge says: GitHub and
    /// Forgejo say it of a file and a link, and GitLab of none, so a
    /// caller that weighs what it reads before it reads it knows where it
    /// cannot.
    #[must_use]
    pub const fn size(&self) -> Option<u64> {
        self.size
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
    size: Option<Counted>,
}

/// A tree, as GitHub's and Forgejo's Git trees API answer it: Forgejo
/// counts every entry of the whole tree on each page, and GitHub none.
#[derive(Deserialize)]
struct HubTree {
    tree: Option<Vec<HubEntry>>,
    #[serde(default)]
    truncated: bool,
    total_count: Option<Counted>,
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

/// An entry as an answer names it: its path from the root, its object's
/// sha, git's type and mode of it, and its blob's size where the answer
/// says.
type Read = (String, String, String, String, Option<u64>);

/// The status, beside `404`, `forge` answers a tree with that is not
/// there. Forgejo answers `400` for every reference and path it finds no
/// tree at. GitHub answers `422` for a path that is a file, and for a
/// commit it does not hold whose whole tree is asked for from the root.
const fn absent(forge: Forge) -> Option<u16> {
    match forge {
        Forge::GitHub => Some(status::UNPROCESSABLE),
        Forge::Forgejo => Some(status::BAD_REQUEST),
        Forge::GitLab => None,
    }
}

/// The entries one page of `forge`'s lists of the tree at `below`.
///
/// GitHub answers a tree in one page, and cuts it short past its own limit,
/// which it says; GitLab pages it as any listing.
///
/// Forgejo pages it `per_page` entries at a time, no more than its
/// operator's `DefaultGitTreesPerPage` whatever is asked, and gives the
/// pages no `Link`. Its `truncated` does not say that pages remain past
/// this one, whatever its API's description of `page` says: it is set
/// wherever the whole tree is longer than one page, on its last page too,
/// and each page counts every entry of the whole tree in `total_count`
/// (`GetTreeBySHA` in `services/repository/files/tree.go` of Forgejo's
/// source). So a page that is not `truncated` is the whole tree, and one
/// that is ends the listing at the page at which the pages have listed
/// that count, since the page past it lists nothing. A page that is
/// `truncated` and counts nothing is read on as any listing is.
fn page(forge: Forge, below: &str, body: &[u8]) -> Result<Page<Entry>, Error> {
    let from = |path: &str| match below {
        "" => path.to_owned(),
        below => format!("{below}/{path}"),
    };
    let (read, end): (Vec<Read>, End) = match forge {
        Forge::GitLab => {
            let entries: Vec<LabEntry> = json(body)?;
            let read = entries
                .into_iter()
                .map(|entry| (entry.path, entry.id, entry.kind, entry.mode, None))
                .collect();
            (read, End::Paged)
        }
        Forge::GitHub | Forge::Forgejo => {
            let tree: HubTree = json(body)?;
            let end = match (forge, tree.truncated) {
                (Forge::GitHub, true) => End::Cut,
                (_, false) => End::Last,
                _ => tree
                    .total_count
                    .map_or(End::Paged, |Counted(total)| End::Holds(total)),
            };
            let read = tree
                .tree
                .unwrap_or_default()
                .into_iter()
                .map(|entry| {
                    let size = entry.size.map(|Counted(size)| size);
                    (from(&entry.path), entry.sha, entry.kind, entry.mode, size)
                })
                .collect();
            (read, end)
        }
    };
    let listed = read.len();
    let items = read
        .into_iter()
        .filter_map(|(path, sha, kind, mode, size)| {
            let kind = EntryKind::of(&kind, &mode)?;
            let size = size.filter(|_| {
                matches!(
                    kind,
                    EntryKind::File | EntryKind::Executable | EntryKind::Link
                )
            });
            Some(Entry {
                path,
                sha,
                kind,
                size,
            })
        })
        .collect();
    Ok(Page { items, listed, end })
}

impl Repository {
    /// The flow that lists what lies below `path`, or below the root where
    /// it names none, at `reference`, a branch, a tag or a commit: every
    /// entry, however deep, in the order the forge lists them, or nothing
    /// where there is no such path or reference, or the path is a file.
    /// Forgejo answers a tree it could not read as it answers one that is
    /// not there, which [`confirmed_tree`](Self::confirmed_tree) tells
    /// apart.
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
        self.entries(reference, path, true)
    }

    /// The flow that lists the entries of the directory at `path`, or of
    /// the root where it names none, at `reference`, a branch, a tag or a
    /// commit: those of that directory alone, as [`tree`](Self::tree)
    /// lists them, which a caller that walks a repository a directory at a
    /// time reads without the forge listing all of it.
    ///
    /// # Errors
    ///
    /// As [`tree`](Self::tree).
    pub fn directory(&self, reference: &str, path: Option<&str>) -> Result<List<Entry>, Error> {
        self.entries(reference, path, false)
    }

    /// The listing of the entries below `path` at `reference`: however
    /// deep where `deep` says, and of that directory alone where not.
    fn entries(
        &self,
        reference: &str,
        path: Option<&str>,
        deep: bool,
    ) -> Result<List<Entry>, Error> {
        let path = path.map(checked_path).transpose()?;
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let tail = match forge {
            Forge::GitLab => {
                let below = path.map_or_else(String::new, |path| {
                    format!(
                        "path={}&",
                        lunarlight_encoding::percent::form(path.as_bytes())
                    )
                });
                let recursive = if deep { "recursive=true&" } else { "" };
                format!(
                    "/repository/tree?{below}ref={}&{recursive}per_page={size}",
                    queried(reference)?
                )
            }
            Forge::GitHub | Forge::Forgejo => {
                let tree = match path {
                    Some(path) => format!("{}:{}", segment(reference)?, path_segments(path)),
                    None => segment(reference)?,
                };
                let query = match (forge, deep) {
                    (Forge::GitHub, true) => "?recursive=1".to_owned(),
                    (Forge::GitHub, false) => String::new(),
                    (_, true) => format!("?recursive=true&per_page={size}"),
                    (_, false) => format!("?per_page={size}"),
                };
                format!("/git/trees/{tree}{query}")
            }
        };
        let listed = List::below(self, &tail, page, path.unwrap_or_default());
        Ok(listed.absent_as(absent(forge)))
    }
}

#[cfg(test)]
mod tests;
