//! Several files written and removed as one commit, each only where the
//! branch holds what is expected of it.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Place};
use lunarlight_forge::{Author, Change, Revision};
use lunarlight_http::Http;

use crate::branch::{BranchFiles, MOST_TRIES, Standing, exhausted, no_branch, signed};
use crate::error::Error;

/// What a stage expects the branch to hold at a path it writes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Expect {
    /// Nothing: the file is made, and the stage is refused where anything
    /// stands there.
    Absent,
    /// A file at this revision, as a [`Held`](crate::Held) read gave it:
    /// the file is replaced, and the stage is refused where it is gone or
    /// at another.
    At(Revision),
}

/// One file a stage writes or removes.
enum Staged {
    Put {
        path: Below,
        contents: Vec<u8>,
        expect: Expect,
    },
    Remove {
        path: Below,
        at: Revision,
    },
}

impl Staged {
    const fn path(&self) -> &Below {
        match self {
            Self::Put { path, .. } | Self::Remove { path, .. } => path,
        }
    }
}

/// What a stage came to: the commit it made on the branch.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Landed {
    commit: String,
}

impl Landed {
    /// The sha of the commit the stage made. On GitLab it is the revision
    /// of each file the stage wrote, the last commit that changed it; on
    /// GitHub and Forgejo a file's revision is its blob's sha, which a
    /// read of it gives.
    #[must_use]
    pub fn commit(&self) -> &str {
        &self.commit
    }
}

/// Several files gathered to be written and removed as one commit of a
/// branch, each with what the branch is expected to hold there.
///
/// The commit lands whole or not at all. Before it is written, every
/// file is compared with its expectation at one commit of the branch, and
/// where any differs the stage is refused as a [`Error::Conflict`] that
/// names each of them. The forge then takes the commit only where the
/// branch still holds what was compared, and where it moved on meanwhile
/// the stage compares again, up to [`MOST_TRIES`] times in all.
///
/// A revision on GitHub and Forgejo is the hash of what a file holds, so
/// a file written back as it was has the revision it had: a caller that
/// must tell every write from every other writes something new into each.
///
/// Its `Debug` shows what each file holds by its length alone.
#[must_use = "a stage writes nothing until it is committed"]
pub struct Stage<'a, H> {
    files: &'a BranchFiles<H>,
    message: String,
    author: Option<Author>,
    committer: Option<Author>,
    staged: Vec<Staged>,
}

impl<'a, H> Stage<'a, H> {
    /// A stage of no files, on `files`, committed with `message`.
    pub(crate) fn new(files: &'a BranchFiles<H>, message: &str) -> Self {
        Self {
            files,
            message: message.to_owned(),
            author: files.author.clone(),
            committer: files.committer.clone(),
            staged: Vec::new(),
        }
    }

    /// The same stage, putting `contents` at `path`, whole, where the
    /// branch holds there what `expect` says. The directories on the way
    /// are made, as git makes them.
    pub fn put(mut self, path: &Below, contents: Vec<u8>, expect: Expect) -> Self {
        self.staged.push(Staged::Put {
            path: path.clone(),
            contents,
            expect,
        });
        self
    }

    /// The same stage, taking the file at `path` away, where it is still
    /// at the revision `at`. Its directory is left there, as a removal
    /// through the port leaves it.
    pub fn remove(mut self, path: &Below, at: Revision) -> Self {
        self.staged.push(Staged::Remove {
            path: path.clone(),
            at,
        });
        self
    }

    /// The same stage, its commit saying `author` wrote it, in place of the
    /// one its files name, or of the token's account, as
    /// [`BranchFiles::by`] says.
    #[must_use]
    pub fn by(mut self, author: Author) -> Self {
        self.author = Some(author);
        self
    }

    /// The same stage, its commit saying `committer` committed it, in place
    /// of the one its files name, as [`BranchFiles::committed_by`] says.
    #[must_use]
    pub fn committed_by(mut self, committer: Author) -> Self {
        self.committer = Some(committer);
        self
    }

    /// The same stage, its commit made with `message` in place of the
    /// handle's. A blank one is refused as the stage is committed.
    pub fn message(mut self, message: &str) -> Self {
        message.clone_into(&mut self.message);
        self
    }

    /// How many files it writes and removes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.staged.len()
    }

    /// Whether it writes and removes no file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.staged.is_empty()
    }

    /// Nothing, where the stage is one a commit is made of.
    ///
    /// # Errors
    ///
    /// Where it names no file, a path the handle keeps for its own, or one
    /// path twice.
    fn checked(&self) -> Result<(), FilesError> {
        if self.staged.is_empty() {
            return Err(FilesError::at(
                FilesErrorKind::Refused,
                Place::Root,
                "the stage names no file",
            ));
        }
        let mut named = BTreeSet::new();
        for staged in &self.staged {
            let path = staged.path();
            self.files.open(path)?;
            if !named.insert(path.as_str()) {
                return Err(FilesError::new(
                    FilesErrorKind::Refused,
                    path,
                    "the stage names it twice",
                ));
            }
        }
        Ok(())
    }
}

impl<H: Http> Stage<'_, H> {
    /// Writes the stage as one commit, and answers the commit it made.
    ///
    /// # Errors
    ///
    /// [`Error::Conflict`], naming every path that broke its expectation;
    /// and [`Error::Refused`] where the stage names no file, a path the
    /// handle keeps for its own or one path twice, more files than one
    /// commit takes, which is `lunarlight_forge::MOST_CHANGED` with the
    /// markers it makes and GitLab's guard counted, or a blank message,
    /// where the branch is not there,
    /// where a file stands on the way to a path, as the forge refuses,
    /// and where it refused the commit [`MOST_TRIES`] times as the branch
    /// kept moving on.
    pub async fn commit(self) -> Result<Landed, Error> {
        self.checked()?;
        for _ in 0..MOST_TRIES {
            if let Some(commit) = self.once().await? {
                return Ok(Landed { commit });
            }
        }
        Err(Error::Refused(exhausted(Place::Root)))
    }

    /// One try: every file compared at one commit of the branch, and the
    /// commit written. Nothing where the forge refused it as a conflict.
    async fn once(&self) -> Result<Option<String>, Error> {
        let files = self.files;
        let Some(at) = files.at(Place::Root).await? else {
            return Err(Error::Refused(no_branch(Place::Root)));
        };
        let mut change = signed(
            Change::new(&self.message),
            self.author.as_ref(),
            self.committer.as_ref(),
        );
        let mut broken = Vec::new();
        let mut markers = BTreeSet::new();
        for staged in &self.staged {
            let path = staged.path();
            let place = Place::Below(path);
            let full = files.full(path.segments());
            // What the branch holds there: nothing, a file at a revision,
            // or what is neither, which no expectation is of.
            let held = match files.seen(&at, path).await?.standing {
                Standing::Nothing => Some(None),
                Standing::File { sha, marked, .. } => {
                    let revision = files.revision(&at, &full, sha, place).await?;
                    Some(Some((revision, marked)))
                }
                Standing::Directory | Standing::Other => None,
            };
            change = match (staged, held) {
                (
                    Staged::Put {
                        contents,
                        expect: Expect::Absent,
                        ..
                    },
                    Some(None),
                ) => change.create(&full, contents.clone()),
                (
                    Staged::Put {
                        contents,
                        expect: Expect::At(expected),
                        ..
                    },
                    Some(Some((revision, _))),
                ) if revision == *expected => change.update(&full, contents.clone(), revision),
                (Staged::Remove { at: expected, .. }, Some(Some((revision, marked))))
                    if revision == *expected =>
                {
                    if !marked {
                        markers.insert(files.marker_of(path.parents()));
                    }
                    change.delete(&full, revision)
                }
                _ => {
                    broken.push(path.as_str().to_owned());
                    change
                }
            };
        }
        if !broken.is_empty() {
            return Err(Error::Conflict { paths: broken });
        }
        for marker in markers {
            change = change.create(&marker, Vec::new());
        }
        Ok(files.committed(&at, change, Place::Root).await?)
    }
}

impl<H> fmt::Debug for Stage<'_, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown: Vec<String> = self
            .staged
            .iter()
            .map(|staged| match staged {
                Staged::Put { path, contents, .. } => {
                    format!("put {path}: {} bytes", contents.len())
                }
                Staged::Remove { path, .. } => format!("remove {path}"),
            })
            .collect();
        f.debug_struct("Stage")
            .field("files", &self.files)
            .field("staged", &shown)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
