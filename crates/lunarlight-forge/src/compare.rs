//! Two references compared, by how far each is ahead of the other, and
//! the files a pull request changes.

use serde::ser::SerializeStruct as _;
use serde::{Deserialize, Serialize, Serializer};

use crate::answer::{json, number};
use crate::api::Forge;
use crate::error::Error;
use crate::list::List;
use crate::repository::{Repository, numbered, queried, segment};
use crate::single::Get;

/// How a head stands to its base, as their commits tell it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CompareStatus {
    /// The head holds every commit of the base, and more.
    Ahead,
    /// The base holds every commit of the head, and more.
    Behind,
    /// Each holds a commit the other does not.
    Diverged,
    /// They hold the same commits.
    Identical,
}

impl CompareStatus {
    /// Every status, in this order.
    pub const ALL: [Self; 4] = [Self::Ahead, Self::Behind, Self::Diverged, Self::Identical];

    /// Its name, as each language writes it, and GitHub too.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ahead => "ahead",
            Self::Behind => "behind",
            Self::Diverged => "diverged",
            Self::Identical => "identical",
        }
    }

    /// How a head `ahead` commits past its base, which is `behind` past it,
    /// stands to it.
    const fn of(ahead: u64, behind: u64) -> Self {
        match (ahead, behind) {
            (0, 0) => Self::Identical,
            (_, 0) => Self::Ahead,
            (0, _) => Self::Behind,
            _ => Self::Diverged,
        }
    }
}

/// A head compared with its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compared {
    ahead: u64,
    behind: Option<u64>,
}

impl Compared {
    /// How many commits the head holds that the base does not.
    #[must_use]
    pub const fn ahead(&self) -> u64 {
        self.ahead
    }

    /// How many commits the base holds that the head does not, where the
    /// forge counts them, as GitHub alone does.
    #[must_use]
    pub const fn behind(&self) -> Option<u64> {
        self.behind
    }

    /// How the head stands to its base, where both counts are known.
    #[must_use]
    pub const fn status(&self) -> Option<CompareStatus> {
        match self.behind {
            Some(behind) => Some(CompareStatus::of(self.ahead, behind)),
            None => None,
        }
    }
}

/// The two counts, `behind` null where the forge does not say it, and the
/// `status` they come to, by its name.
impl Serialize for Compared {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut said = serializer.serialize_struct("Compared", 3)?;
        said.serialize_field("ahead", &self.ahead)?;
        said.serialize_field("behind", &self.behind)?;
        said.serialize_field("status", &self.status().map(CompareStatus::name))?;
        said.end()
    }
}

/// A comparison, as GitHub describes it.
#[derive(Deserialize)]
struct HubCompared {
    #[serde(deserialize_with = "number")]
    ahead_by: u64,
    #[serde(deserialize_with = "number")]
    behind_by: u64,
}

/// A comparison, as GitLab describes it: the commits the head holds past
/// the base, each passed over.
#[derive(Deserialize)]
struct LabCompared {
    commits: Vec<serde::de::IgnoredAny>,
}

/// A comparison, as Forgejo describes it.
#[derive(Deserialize)]
struct ForgejoCompared {
    #[serde(deserialize_with = "number")]
    total_commits: u64,
}

/// The comparison `forge` answered with.
fn compared(forge: Forge, body: &[u8]) -> Result<Option<Compared>, Error> {
    Ok(Some(match forge {
        Forge::GitHub => {
            let compared: HubCompared = json(body)?;
            Compared {
                ahead: compared.ahead_by,
                behind: Some(compared.behind_by),
            }
        }
        Forge::GitLab => Compared {
            ahead: u64::try_from(json::<LabCompared>(body)?.commits.len()).unwrap_or(u64::MAX),
            behind: None,
        },
        Forge::Forgejo => Compared {
            ahead: json::<ForgejoCompared>(body)?.total_commits,
            behind: None,
        },
    }))
}

/// What a pull request did to a file, as every forge's words are read
/// into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FileStatus {
    /// It made the file.
    Added,
    /// It removed the file: GitHub's `removed`, Forgejo's `deleted`.
    Removed,
    /// It changed what the file holds: GitHub's `modified`, Forgejo's
    /// `changed`.
    Modified,
    /// It moved the file, from its [`previous`](ChangedFile::previous)
    /// path.
    Renamed,
    /// It copied the file, from its previous path.
    Copied,
    /// It changed the file but not what it holds, such as its mode, as
    /// GitHub names `changed`.
    Changed,
    /// It left the file as it was.
    Unchanged,
    /// A word no forge here names otherwise, which
    /// [`said`](ChangedFile::said) keeps.
    Other,
}

impl FileStatus {
    /// Every status, in this order.
    pub const ALL: [Self; 8] = [
        Self::Added,
        Self::Removed,
        Self::Modified,
        Self::Renamed,
        Self::Copied,
        Self::Changed,
        Self::Unchanged,
        Self::Other,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Modified => "modified",
            Self::Renamed => "renamed",
            Self::Copied => "copied",
            Self::Changed => "changed",
            Self::Unchanged => "unchanged",
            Self::Other => "other",
        }
    }

    /// The status `forge` names `said`.
    fn named(forge: Forge, said: &str) -> Self {
        match (forge, said) {
            (_, "added") => Self::Added,
            (_, "removed" | "deleted") => Self::Removed,
            (Forge::Forgejo, "changed") | (_, "modified") => Self::Modified,
            (_, "renamed") => Self::Renamed,
            (_, "copied") => Self::Copied,
            (_, "changed") => Self::Changed,
            (_, "unchanged") => Self::Unchanged,
            _ => Self::Other,
        }
    }
}

/// One file a pull request changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    path: String,
    previous: Option<String>,
    status: FileStatus,
    said: String,
}

impl ChangedFile {
    /// Its path, after the change.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Its path before the change, where it was moved or copied from
    /// another.
    #[must_use]
    pub fn previous(&self) -> Option<&str> {
        self.previous.as_deref()
    }

    /// What the change did to it.
    #[must_use]
    pub const fn status(&self) -> FileStatus {
        self.status
    }

    /// The forge's own word for what the change did, which
    /// [`status`](Self::status) reads: GitHub's and Forgejo's `status`, and
    /// on GitLab, which flags it, the name of its status.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }
}

/// A file a pull request changes, as GitHub and Forgejo describe it.
#[derive(Deserialize)]
struct HubFile {
    filename: String,
    previous_filename: Option<String>,
    status: String,
}

/// A file a merge request changes, as GitLab's diff describes it.
#[derive(Deserialize)]
struct LabDiff {
    new_path: String,
    old_path: Option<String>,
    #[serde(default)]
    new_file: bool,
    #[serde(default)]
    deleted_file: bool,
    #[serde(default)]
    renamed_file: bool,
}

impl LabDiff {
    fn read(self) -> ChangedFile {
        let status = match (self.new_file, self.deleted_file, self.renamed_file) {
            (true, _, _) => FileStatus::Added,
            (_, true, _) => FileStatus::Removed,
            (_, _, true) => FileStatus::Renamed,
            _ => FileStatus::Modified,
        };
        ChangedFile {
            previous: self.old_path.filter(|_| status == FileStatus::Renamed),
            path: self.new_path,
            status,
            said: status.name().to_owned(),
        }
    }
}

/// The most files of a pull request that GitHub lists, however many it
/// changes.
pub const MOST_GITHUB_FILES: usize = 3_000;

/// The files one page of `forge`'s lists, and how many it lists in all.
fn files(forge: Forge, body: &[u8]) -> Result<(Vec<ChangedFile>, usize), Error> {
    let files: Vec<ChangedFile> = match forge {
        Forge::GitLab => json::<Vec<LabDiff>>(body)?
            .into_iter()
            .map(LabDiff::read)
            .collect(),
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubFile>>(body)?
            .into_iter()
            .map(|file| ChangedFile {
                status: FileStatus::named(forge, &file.status),
                path: file.filename,
                previous: file
                    .previous_filename
                    .filter(|previous| !previous.is_empty()),
                said: file.status,
            })
            .collect(),
    };
    let listed = files.len();
    Ok((files, listed))
}

impl Repository {
    /// The flow that compares the head `head` with its base `base`, each a
    /// branch, a tag or a commit, by the commits each holds past the
    /// commit they share: nothing where either is not there.
    ///
    /// GitHub is asked for one commit of the comparison and Forgejo for no
    /// file, as only the counts are read; GitLab names every commit and
    /// every change of the head, which it is read within the most bytes an
    /// answer reads, and counts none behind.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `base` or `head` is
    /// empty, `.` or `..`, or longer than [`MOST_NAME`](crate::MOST_NAME).
    pub fn compare(&self, base: &str, head: &str) -> Result<Get<Compared>, Error> {
        let tail = match self.forge() {
            Forge::GitHub => format!(
                "/compare/{}...{}?per_page=1",
                segment(base)?,
                segment(head)?
            ),
            Forge::GitLab => format!(
                "/repository/compare?from={}&to={}",
                queried(base)?,
                queried(head)?
            ),
            Forge::Forgejo => format!(
                "/compare/{}...{}?files=false&verification=false",
                segment(base)?,
                segment(head)?
            ),
        };
        Ok(Get::new(self.forge(), self.get(&tail), compared))
    }

    /// The flow that lists the files the pull request `number` changes, in
    /// the order the forge lists them, or nothing where there is no such
    /// pull request: GitLab's diffs of a merge request, read for their
    /// paths alone.
    ///
    /// GitHub lists at most [`MOST_GITHUB_FILES`], so as many are never
    /// [`whole`](crate::Listed::whole). GitLab lists no more than its
    /// operator's limits of a diff, and says nothing where it leaves some
    /// out.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `number` is larger
    /// than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn changed_files(&self, number: u64) -> Result<List<ChangedFile>, Error> {
        let number = numbered(number)?;
        let size = self.api().read_within().page_on(self.forge());
        let tail = match self.forge() {
            Forge::GitHub => format!("/pulls/{number}/files?per_page={size}"),
            Forge::GitLab => format!("/merge_requests/{number}/diffs?per_page={size}"),
            Forge::Forgejo => format!("/pulls/{number}/files?limit={size}"),
        };
        let list = List::new(self, &tail, files);
        Ok(match self.forge() {
            Forge::GitHub => list.ending_at(MOST_GITHUB_FILES),
            Forge::GitLab | Forge::Forgejo => list,
        })
    }
}

#[cfg(test)]
mod tests;
