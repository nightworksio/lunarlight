//! The listing of a store: the files of a branch that hold its values, and
//! what each holds.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use lunarlight_forge::{Entry, EntryKind, Error, FileAt, Forge, List, MOST_TEXTS, Revision, run};
use lunarlight_http::{Http, status};
use lunarlight_rand::Random;
use lunarlight_store::{FailedKind, Pair, Stamped, StoreError};

use super::{BranchKv, failed};
use crate::key::{VALUE, directory, goes_on, key_of, part, within};
use crate::stored::read;

/// What the store holds below a prefix, and what stands there that it did
/// not write.
///
/// Its `Debug` counts the keys and shows none: a session is kept under its
/// own token as often as not, so a key is no safer to print than a value.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// Each key longer than the prefix that holds a value, and its value.
    pub pairs: Vec<Pair>,
    /// Each key longer than the prefix at whose path something else
    /// stands: a file with no write stamp, or a link, a directory or a
    /// submodule where the file would be. The store reads none of it as a
    /// value and writes over none of it, until it is moved away.
    pub passed: Vec<Vec<String>>,
}

impl fmt::Debug for Listing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Listing")
            .field("pairs", &self.pairs.len())
            .field("passed", &self.passed.len())
            .finish()
    }
}

/// What a tree lists at the keys' paths.
pub(super) struct Standing {
    /// Each file, whoever wrote it.
    pub(super) files: Vec<Listed>,
    /// The key of each path that holds no file.
    pub(super) others: Vec<Vec<String>>,
}

/// The file of a value a tree lists, and the commit it is read at where it
/// is not read at the branch.
pub(super) struct Listed {
    pub(super) key: Vec<String>,
    pub(super) path: String,
    pub(super) at: Option<String>,
}

impl<H: Http, R: Random> BranchKv<H, R> {
    /// Each value below `prefix`, as [`list`](lunarlight_store::Kv::list)
    /// answers it, and each key there whose path holds what the store did
    /// not write.
    ///
    /// A list has nowhere to say what it left out, so it refuses, as
    /// [`Foreign`](FailedKind::Foreign), where one such path is below the
    /// prefix. This passes over it and names it, so a file that anyone who
    /// may write to the branch puts there keeps no other value from being
    /// read. A file at no key's path, such as a README, is neither.
    ///
    /// # Errors
    ///
    /// Where the tree below the prefix is longer than is read, and where
    /// the forge refuses or does not answer.
    pub async fn listing(&self, prefix: &[String]) -> Result<Listing, StoreError> {
        let standing = self.standing(prefix).await?;
        let values = self.values(&standing.files).await?;
        let mut listing = Listing {
            pairs: Vec::with_capacity(values.len()),
            passed: standing.others,
        };
        for (Listed { key, .. }, value) in standing.files.into_iter().zip(values) {
            match value {
                Found::Value(Stamped { value, .. }) => listing.pairs.push(Pair { key, value }),
                Found::Foreign => listing.passed.push(key),
                // Deleted since the tree was read.
                Found::Nothing => {}
            }
        }
        Ok(listing)
    }

    /// What each of `listed` holds, read through the forge's GraphQL API a
    /// hundred at a time where it has one that reads them, and through its
    /// REST API where it has none, refuses the query, or answers a file it
    /// does not hold whole as text.
    ///
    /// # Errors
    ///
    /// Where the forge does not answer, or answers that it may later.
    pub(super) async fn values(&self, listed: &[Listed]) -> Result<Vec<Found>, StoreError> {
        let mut values = Vec::with_capacity(listed.len());
        for some in listed.chunks(MOST_TEXTS) {
            let asked: Vec<FileAt> = some
                .iter()
                .map(|listed| {
                    FileAt::new(listed.at.as_deref().unwrap_or(&self.branch), &listed.path)
                })
                .collect();
            for (answered, file) in self.texts(&asked).await?.into_iter().zip(&asked) {
                let value = match answered {
                    Some(content) => read(content).map(Some),
                    None => self
                        .read_at(file.reference(), file.path())
                        .await
                        .map(|read| read.map(|(stamped, _)| stamped)),
                };
                values.push(match value {
                    Ok(Some(stamped)) => Found::Value(stamped),
                    Ok(None) => Found::Nothing,
                    Err(error) if error.failed() == FailedKind::Foreign => Found::Foreign,
                    Err(error) => return Err(error),
                });
            }
        }
        Ok(values)
    }

    /// What the forge's GraphQL API answers of each of `asked`: nothing of
    /// any where the forge has none that reads them, or it refuses the
    /// query, as where the token may not use it, so each is read through
    /// the REST API.
    ///
    /// # Errors
    ///
    /// Where it does not answer, or answers that it may later.
    async fn texts(&self, asked: &[FileAt]) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        let none = || vec![None; asked.len()];
        let Ok(flow) = self.repository.texts(asked) else {
            return Ok(none());
        };
        match run(flow, &self.http).await {
            Ok(read) => Ok(read),
            Err(error) if error.transient() => Err(failed(error)),
            Err(_) => Ok(none()),
        }
    }

    /// Where a listing is read: the branch on GitHub, which lists a tree in
    /// one answer, and the commit it is at on GitLab and Forgejo, which list
    /// one page by page, so no write between two pages takes an entry out of
    /// both. Nothing where the branch is not there.
    ///
    /// # Errors
    ///
    /// Where the forge refuses or does not answer.
    async fn listed_at(&self) -> Result<Option<String>, StoreError> {
        if self.repository.forge() == Forge::GitHub {
            return Ok(Some(self.branch.clone()));
        }
        let flow = self.repository.branch(&self.branch).map_err(failed)?;
        let branch = run(flow, &self.http).await.map_err(failed)?;
        Ok(branch.map(|branch| branch.sha().to_owned()))
    }

    /// The entries `listing` finds of `directory` at `at`, and none where it
    /// is not there.
    ///
    /// # Errors
    ///
    /// Where they are more than are read, or the forge does not answer.
    async fn entries(
        &self,
        listing: Result<List<Entry>, Error>,
        at: &str,
        directory: &str,
    ) -> Result<Vec<Entry>, StoreError> {
        let flow = listing.map_err(failed)?;
        match run(flow, &self.http).await {
            Ok(Some(listed)) if !listed.whole() => Err(StoreError::refused(
                "the tree below the prefix is longer than is read: raise the API's limits",
            )),
            Ok(Some(listed)) => Ok(listed.into_items()),
            Ok(None) => Ok(Vec::new()),
            Err(error) => {
                if unread(&error) && self.absent(at, directory).await? {
                    return Ok(Vec::new());
                }
                Err(failed(error))
            }
        }
    }

    /// Whether `directory` is not there at `at`, as a directory above it
    /// that is there says by not listing it.
    ///
    /// Forgejo answers `400` of a tree that is not there and of one it could
    /// not read alike, so its answer alone does not say a store is empty. A
    /// caller told so of a store that was not read would do over what it
    /// had done.
    ///
    /// # Errors
    ///
    /// Where the forge refuses otherwise, or does not answer.
    async fn absent(&self, at: &str, directory: &str) -> Result<bool, StoreError> {
        let mut below = directory;
        while !below.is_empty() {
            let above = below.rsplit_once('/').map_or("", |(above, _)| above);
            let flow = self
                .repository
                .directory(at, rooted(above))
                .map_err(failed)?;
            match run(flow, &self.http).await {
                Ok(listed) => {
                    return Ok(listed.is_some_and(|listed| {
                        listed.whole() && listed.items().iter().all(|entry| entry.path() != below)
                    }));
                }
                Err(error) if unread(&error) => below = above,
                Err(error) => return Err(failed(error)),
            }
        }
        Ok(false)
    }

    /// Each part that comes next after `prefix` in a key below it, in
    /// their own order: one level of the store, where
    /// [`keys`](lunarlight_store::Kv::keys) reads every level below.
    ///
    /// Where each key below the prefix has one part more than it, as a
    /// list of records has, they are those parts, read at a request and an
    /// entry for each record: `keys` is answered two or three entries for
    /// each, so the API's [`Limits`](lunarlight_forge::Limits), and what
    /// GitHub lists of a tree, hold as many records again and more.
    ///
    /// A part is a directory, and what is in it is not read: a key of the
    /// prefix and the part may hold no value where a longer one does, or
    /// where another made the directory. [`get`](lunarlight_store::Kv::get)
    /// says. Where the store removed a value on GitHub and the branch may
    /// still answer as it was before, the part's own tree is read, and so
    /// is the directory of a part whose name is as long as a name is.
    ///
    /// # Errors
    ///
    /// Where a directory holds more than is read, and where the forge
    /// refuses or does not answer.
    pub async fn parts(&self, prefix: &[String]) -> Result<Vec<String>, StoreError> {
        let below = directory(&self.root, prefix);
        let Some(at) = self.listed_at().await? else {
            return Ok(Vec::new());
        };
        let mut found = BTreeSet::new();
        // Each directory to read, and the part it is of, none in the
        // prefix's own.
        let mut unread = vec![(below.clone(), String::new())];
        while let Some((directory, written)) = unread.pop() {
            let listing = self.repository.directory(&at, rooted(&directory));
            for entry in self.entries(listing, &at, &directory).await? {
                let name = entry.path().rsplit('/').next().unwrap_or_default();
                // In a long part's directory, its value or a part after it
                // is a key of the part itself; the prefix's own is of none.
                if name == VALUE || name.starts_with('_') {
                    found.extend(part(&written));
                }
                if entry.kind() != EntryKind::Directory {
                    continue;
                }
                let Some(whole) = within(&written, name) else {
                    continue;
                };
                if goes_on(name) {
                    unread.push((entry.path().to_owned(), whole));
                } else {
                    found.extend(part(&whole));
                }
            }
        }
        let mut removed = BTreeSet::new();
        for (path, wrote) in self.remembered.below(&below) {
            // None where the path is the prefix's own, or that of a longer
            // part which begins with the prefix's last.
            let next = key_of(&self.root, &path)
                .and_then(|key| key.strip_prefix(prefix)?.first().cloned());
            if wrote.gone {
                removed.extend(next);
            } else if wrote.before(None) {
                found.extend(next);
            }
        }
        // A part the branch lists none of is gone, whatever was removed.
        let doubtful: Vec<String> = removed.intersection(&found).cloned().collect();
        for next in doubtful {
            let key: Vec<String> = prefix.iter().chain([&next]).cloned().collect();
            let standing = self.standing_from(&key, key.len()).await?;
            if standing.files.is_empty() && standing.others.is_empty() {
                found.remove(&next);
            }
        }
        Ok(found.into_iter().collect())
    }

    /// What stands at the path of each key below `prefix`, longer than it,
    /// as the tree of the prefix's directory lists them, and where each
    /// file is read: on GitHub, a file the store wrote that the tree lists
    /// as it was before the write is read at the write's commit, or passed
    /// over where the write removed it, and one it made that the tree does
    /// not list yet is read there too.
    ///
    /// # Errors
    ///
    /// Where the tree is longer than is read, or the forge does not answer.
    pub(super) async fn standing(&self, prefix: &[String]) -> Result<Standing, StoreError> {
        self.standing_from(prefix, prefix.len().saturating_add(1))
            .await
    }

    /// What stands at the path of each key of `least` parts and more that
    /// starts with `prefix`, as [`standing`](Self::standing) says.
    ///
    /// # Errors
    ///
    /// As [`standing`](Self::standing).
    async fn standing_from(&self, prefix: &[String], least: usize) -> Result<Standing, StoreError> {
        let below = directory(&self.root, prefix);
        let entries = match self.listed_at().await? {
            Some(at) => {
                let tree = self.repository.tree(&at, rooted(&below));
                self.entries(tree, &at, &below).await?
            }
            None => Vec::new(),
        };
        // A long part's directory is in that of the part it begins with, so
        // what is below the prefix's directory need not be of its keys.
        let ours = |path: &str| {
            key_of(&self.root, path).filter(|key| key.len() >= least && key.starts_with(prefix))
        };
        let mut files: BTreeMap<String, (Vec<String>, Option<Revision>)> = BTreeMap::new();
        let mut others = Vec::new();
        for entry in entries {
            let Some(key) = ours(entry.path()) else {
                continue;
            };
            // A checkout that makes the file executable changes none of
            // what it holds.
            if matches!(entry.kind(), EntryKind::File | EntryKind::Executable) {
                let revision = Revision::new(entry.sha());
                files.insert(entry.path().to_owned(), (key, Some(revision)));
            } else {
                others.push(key);
            }
        }
        let mut at = BTreeMap::new();
        for (path, wrote) in self.remembered.below(&below) {
            let Some(key) = ours(&path) else {
                continue;
            };
            let seen = files.get(&path).and_then(|(_, revision)| revision.as_ref());
            if !wrote.before(seen) {
                self.remembered.forget(&path);
                continue;
            }
            if wrote.gone {
                files.remove(&path);
                continue;
            }
            files.entry(path.clone()).or_insert((key, None));
            at.insert(path, wrote.commit);
        }
        let files = files
            .into_iter()
            .map(|(path, (key, _))| Listed {
                key,
                at: at.remove(&path),
                path,
            })
            .collect();
        Ok(Standing { files, others })
    }
}

/// Whether `error` is Forgejo's answer of a tree it did not read, which may
/// not be there; GitHub and GitLab answer one that is not there `404`.
fn unread(error: &Error) -> bool {
    error.status() == Some(status::BAD_REQUEST)
}

/// The directory of the branch a listing asks for, and none where it is
/// the branch's root.
fn rooted(directory: &str) -> Option<&str> {
    Some(directory).filter(|directory| !directory.is_empty())
}

/// What a file at a key's path holds.
pub(super) enum Found {
    /// A value the store wrote, and its stamp.
    Value(Stamped),
    /// What another wrote.
    Foreign,
    /// Nothing: the file is gone.
    Nothing,
}
