//! Many files of a branch read at one commit, in few requests.
//!
//! A read of one file asks for the branch's head, lists the directories on
//! the way, and reads the file: a caller that reads a dozen files asks
//! the forge some forty times, each read perhaps at another commit. A read
//! of many asks for the head once and the tree below the root once, and
//! reads the files the tree names together, as `lunarlight-forge`'s
//! `read_files` reads them: on GitHub a hundred in one query.
//!
//! A blob the handle read before is not read again where its sha is the
//! revision a write names, as on GitHub and Forgejo, and two paths of one
//! blob are read once.

use std::collections::HashMap;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Place};
use lunarlight_forge::{
    Entry as Listed, EntryKind as Git, FileRead, Forge, MOST_TEXTS, Revision, run,
};
use lunarlight_http::Http;

use crate::branch::{BranchFiles, Standing, failed};
use crate::port::{Held, other};
use crate::walked::Tree;

/// What a read of many comes to at one of the paths asked.
enum Plan {
    /// What is found with no read: nothing, or a blob the handle kept.
    Found(Option<Held>),
    /// What the read of the file at this place among those read finds.
    Read(usize),
}

/// What the tree of the commit holds at a path a read of many asked for.
enum Found {
    /// Nothing, or a directory on the way is not there.
    Nothing,
    /// A file: the sha of its blob, and how many bytes it holds where the
    /// tree says.
    File { sha: String, size: Option<u64> },
}

impl<H: Http> BranchFiles<H> {
    /// What each of `paths` holds at one commit of the branch, in the
    /// order asked, where it is a file of at most `most` bytes, each with
    /// what a [`Stage`](crate::Stage) names to replace or remove it;
    /// nothing for a path where it, or a directory on the way, is not
    /// there, and for every path where the branch is not there.
    ///
    /// The head is asked for once and the tree below the root once, and
    /// the files are read together: on GitHub up to
    /// [`MOST_TEXTS`](lunarlight_forge::MOST_TEXTS) in one query, and on
    /// GitLab and Forgejo a request each. Where GitHub cuts the tree short,
    /// each path is looked for as [`held`](Self::held) looks for one.
    ///
    /// On GitHub and Forgejo, where a blob's sha is the revision a write
    /// names, a blob the handle read before is not read again, and two
    /// paths of one blob are read once. The handle keeps at most
    /// [`MOST_KEPT_BLOB_BYTES`](crate::MOST_KEPT_BLOB_BYTES) of them.
    ///
    /// # Errors
    ///
    /// As [`held`](Self::held) refuses any one of the paths: the first
    /// refused is the call's refusal, and nothing of the rest is handed
    /// back.
    pub async fn held_many(
        &self,
        paths: &[Below],
        most: u64,
    ) -> Result<Vec<Option<Held>>, FilesError> {
        for path in paths {
            self.open(path)?;
        }
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let Some(at) = self.at(Place::Root).await? else {
            return Ok(vec![None; paths.len()]);
        };
        let found = self.found(&at, paths).await?;
        let keeps = self.repository.forge() != Forge::GitLab;
        // Each file to read, by its path of the repository and the sha
        // the tree names, and for each path asked what it comes to.
        let mut asked: Vec<(String, String)> = Vec::new();
        let mut plans: Vec<Plan> = Vec::with_capacity(paths.len());
        let mut of_sha: HashMap<String, usize> = HashMap::new();
        for (path, found) in paths.iter().zip(found) {
            let Found::File { sha, size } = found else {
                plans.push(Plan::Found(None));
                continue;
            };
            // The tree says how much a file holds on GitHub and Forgejo,
            // so one past the bound is refused before any of it is read.
            if size.is_some_and(|size| size > most) {
                return Err(FilesError::too_large(path, most));
            }
            if keeps && let Some(blob) = self.blobs.get(&sha) {
                if !u64::try_from(blob.len()).is_ok_and(|bytes| bytes <= most) {
                    return Err(FilesError::too_large(path, most));
                }
                let held = Held::new(blob.to_vec(), Revision::new(sha));
                plans.push(Plan::Found(Some(held)));
                continue;
            }
            let shared = if keeps {
                of_sha.get(&sha).copied()
            } else {
                None
            };
            let read = shared.unwrap_or(asked.len());
            if shared.is_none() {
                of_sha.insert(sha.clone(), read);
                asked.push((self.full(path.segments()), sha));
            }
            plans.push(Plan::Read(read));
        }
        let read = self.read_together(&at, &asked).await?;
        let mut held = Vec::with_capacity(paths.len());
        for (path, plan) in paths.iter().zip(plans) {
            let from = match plan {
                Plan::Found(found) => {
                    held.push(found);
                    continue;
                }
                Plan::Read(from) => from,
            };
            held.push(match read.get(from).zip(asked.get(from)) {
                Some((FileRead::File(file), (_, sha))) => {
                    if !u64::try_from(file.content().len()).is_ok_and(|bytes| bytes <= most) {
                        return Err(FilesError::too_large(path, most));
                    }
                    if keeps && file.sha() == sha.as_str() {
                        self.blobs.keep(sha, file.content());
                    }
                    Some(Held::new(file.content().to_vec(), file.revision().clone()))
                }
                Some((FileRead::NotAFile, _)) => return Err(other(path)),
                Some((FileRead::TooLong, _)) => {
                    return Err(FilesError::new(
                        FilesErrorKind::Refused,
                        path,
                        "the file is longer than the forge's answer is read within: raise the \
                         API's limits",
                    ));
                }
                // A file the tree named and the forge then answers none of
                // is not there, as a read of one finds it.
                _ => None,
            });
        }
        Ok(held)
    }

    /// What the tree of the commit `at` holds at each of `paths`: from the
    /// tree below the root, listed once, or where the forge cut it short,
    /// as each path is looked for alone.
    ///
    /// # Errors
    ///
    /// [`Escaped`](FilesErrorKind::Escaped) where what stands at a path,
    /// or on the way to it, is no file, and as a listing is refused.
    async fn found(&self, at: &str, paths: &[Below]) -> Result<Vec<Found>, FilesError> {
        let mut found = Vec::with_capacity(paths.len());
        match self.tree(at, Place::Root).await? {
            Tree::Whole(entries) => {
                let index: HashMap<&str, &Listed> =
                    entries.iter().map(|entry| (entry.path(), entry)).collect();
                for path in paths {
                    found.push(self.in_tree(&index, path)?);
                }
            }
            Tree::Nothing => found.extend(paths.iter().map(|_| Found::Nothing)),
            Tree::Cut => {
                for path in paths {
                    found.push(match self.seen(at, path).await?.standing {
                        Standing::Nothing => Found::Nothing,
                        Standing::File { sha, size, .. } => Found::File { sha, size },
                        Standing::Directory => return Err(FilesError::directory_at(path)),
                        Standing::Other => return Err(other(path)),
                    });
                }
            }
        }
        Ok(found)
    }

    /// What `index`, the entries of a whole tree by their paths, holds at
    /// `path`.
    ///
    /// # Errors
    ///
    /// [`Escaped`](FilesErrorKind::Escaped) where what stands at it, or on
    /// the way to it, is no file.
    fn in_tree(&self, index: &HashMap<&str, &Listed>, path: &Below) -> Result<Found, FilesError> {
        let segments = path.segments();
        for depth in 1..segments.len() {
            let above = self.full(segments.get(..depth).unwrap_or_default());
            match index.get(above.as_str()).map(|entry| entry.kind()) {
                None => return Ok(Found::Nothing),
                Some(Git::Directory) => {}
                Some(_) => {
                    return Err(FilesError::new(
                        FilesErrorKind::Escaped,
                        path,
                        format_args!("`{above}` is on the way, and is no directory"),
                    ));
                }
            }
        }
        let Some(entry) = index.get(self.full(segments).as_str()) else {
            return Ok(Found::Nothing);
        };
        match entry.kind() {
            Git::File | Git::Executable => Ok(Found::File {
                sha: entry.sha().to_owned(),
                size: entry.size(),
            }),
            Git::Directory => Err(FilesError::directory_at(path)),
            _ => Err(other(path)),
        }
    }

    /// What is at each of `asked`, paths of the repository, at the commit
    /// `at`, in the order asked: read [`MOST_TEXTS`] at a time.
    ///
    /// # Errors
    ///
    /// As the forge refuses a read.
    async fn read_together(
        &self,
        at: &str,
        asked: &[(String, String)],
    ) -> Result<Vec<FileRead>, FilesError> {
        let mut read = Vec::with_capacity(asked.len());
        for some in asked.chunks(MOST_TEXTS) {
            let paths: Vec<&str> = some.iter().map(|(path, _)| path.as_str()).collect();
            let flow = self
                .repository
                .read_files(at, &paths)
                .map_err(|error| failed(Place::Root, &error))?;
            let found = run(flow, &self.http)
                .await
                .map_err(|error| failed(Place::Root, &error))?;
            read.extend(found);
        }
        Ok(read)
    }
}
