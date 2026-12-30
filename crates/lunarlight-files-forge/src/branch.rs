//! One branch of a repository, as the directory its files are kept below.

use std::fmt;

use lunarlight_files::{Below, Entry, EntryKind, FilesError, FilesErrorKind, Names, Place};
use lunarlight_forge::{
    Author, Change, Entry as Listed, EntryKind as Git, Error as ForgeError, Flow, Forge, Kind,
    Listed as Found, Repository, Revision,
};
use lunarlight_http::Http;
use lunarlight_http::run;

use crate::blobs::Blobs;
use crate::remembered::Remembered;
use crate::stage::Stage;
use crate::trees::Trees;

/// How many times a call is tried where the forge refuses its commit as a
/// conflict: the branch moved on between the call's read and its write, so
/// it reads again. One refused this many times is given up, as something
/// keeps moving the branch.
pub const MOST_TRIES: usize = 5;

/// The message of each commit a call makes, where the caller names none.
pub const MESSAGE: &str = "Write the files";

/// The name of the file that keeps a directory there once it holds no other
/// file, where the caller names none: the one git's users keep one by.
pub const MARKER: &str = ".gitkeep";

/// The name of the directory at the root of the branch that holds its guard
/// on GitLab, where the caller names none.
pub const GUARD: &str = ".guard";

/// What stands at a path, as the tree of a commit lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Standing {
    /// Nothing.
    Nothing,
    /// A file.
    File {
        /// The sha of its blob.
        sha: String,
        /// How many bytes it holds, where the forge's tree says.
        size: Option<u64>,
        /// Whether git holds it as a plain file, and not an executable one.
        plain: bool,
        /// Whether its directory is the root, or holds its marker: taking
        /// the file away then leaves the directory there.
        marked: bool,
    },
    /// A directory.
    Directory,
    /// A symbolic link or a submodule.
    Other,
}

/// What a look at a path found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    /// What stands at it.
    pub(crate) standing: Standing,
    /// Whether every directory on the way to it is there.
    pub(crate) way: bool,
}

/// The files of one branch of a repository on GitHub, GitLab or Forgejo,
/// below its root or a directory of it.
///
/// Every call first reads the commit the branch is at, and then everything
/// else at that commit, so what it decides by is one state of the branch
/// and never parts of two. A call that writes makes one commit, which the
/// forge takes only where the branch still holds what the call read; where
/// it does not, the call reads again, up to [`MOST_TRIES`] times in all.
///
/// The [`Files`](lunarlight_files::Files) it implements says, call by call,
/// what that is on a forge. What the port has no call for, several files
/// written as one commit, each only where the branch holds what is
/// expected of it, is a [`Stage`], which [`stage`](Self::stage) starts.
pub struct BranchFiles<H> {
    pub(crate) repository: Repository,
    /// The branch, or where the files are `pinned`, a commit by its id.
    reference: String,
    /// Whether the files are those of one commit, which no branch's head is
    /// read for and nothing is written to.
    pinned: bool,
    root: Vec<String>,
    pub(crate) message: String,
    pub(crate) author: Option<Author>,
    pub(crate) committer: Option<Author>,
    marker: String,
    guard: String,
    pub(crate) http: H,
    remembered: Remembered,
    pub(crate) trees: Trees<Listed>,
    pub(crate) blobs: Blobs,
}

impl<H> BranchFiles<H> {
    /// The files at the root of `branch` in `repository`, whose requests
    /// are sent through `http` with the token `repository`'s API holds.
    ///
    /// The branch is there before a write: a write on no branch is refused
    /// as [`Absent`](FilesErrorKind::Absent), and a read finds nothing.
    ///
    /// # Errors
    ///
    /// Where `branch` names no branch a forge is asked for: empty, `.` or
    /// `..`, or longer than is read.
    pub fn new(repository: Repository, branch: &str, http: H) -> Result<Self, FilesError> {
        repository
            .branch(branch)
            .map_err(|error| failed(Place::Root, &error))?;
        let mut files = Self::pinned(repository, branch, http);
        files.pinned = false;
        MARKER.clone_into(&mut files.marker);
        GUARD.clone_into(&mut files.guard);
        Ok(files)
    }

    /// The files of the commit `sha`, with no name kept for a marker or a
    /// guard: a commit's files are read as they are. Nothing that writes is
    /// asked of them, which [`CommitFiles`](crate::CommitFiles) alone holds.
    pub(crate) fn pinned(repository: Repository, sha: &str, http: H) -> Self {
        Self {
            repository,
            reference: sha.to_owned(),
            pinned: true,
            root: Vec::new(),
            message: MESSAGE.to_owned(),
            author: None,
            committer: None,
            marker: String::new(),
            guard: String::new(),
            http,
            remembered: Remembered::default(),
            trees: Trees::default(),
            blobs: Blobs::default(),
        }
    }

    /// The branch, or the commit where the files are of one.
    pub(crate) fn reference(&self) -> &str {
        &self.reference
    }

    /// The path of the directory of the repository the files are below.
    pub(crate) fn rooted(&self) -> String {
        self.root.join("/")
    }

    /// The same files, rooted at `directory` of the branch: every path is
    /// read below it, and nothing else of the branch is reached. The
    /// directory need not be there: it is made by the first write below
    /// it, as git makes one.
    #[must_use]
    pub fn below(mut self, directory: &Below) -> Self {
        self.root = directory.segments().to_vec();
        self
    }

    /// The same files, each of their commits made with `message`: one a CI
    /// that runs on every push passes over, such as GitHub's and GitLab's
    /// `[skip ci]`, keeps the writes from running it.
    ///
    /// # Errors
    ///
    /// Where `message` is blank, which a commit's message may not be.
    pub fn message(mut self, message: &str) -> Result<Self, FilesError> {
        if message.trim().is_empty() {
            return Err(FilesError::at(
                FilesErrorKind::Refused,
                Place::Root,
                "a commit's message is blank",
            ));
        }
        message.clone_into(&mut self.message);
        Ok(self)
    }

    /// The same files, each of their commits saying `author` wrote it, in
    /// place of the token's account, as `lunarlight_forge`'s `Change::by`
    /// says: on GitHub, GitLab and Forgejo. A write whose forge refuses the
    /// author is refused as the forge refuses it.
    #[must_use]
    pub fn by(mut self, author: Author) -> Self {
        self.author = Some(author);
        self
    }

    /// The same files, each of their commits saying `committer` committed
    /// it, as `lunarlight_forge`'s `Change::committed_by` says: on GitHub
    /// and Forgejo. GitLab commits as the token's account, and a write
    /// there is refused.
    #[must_use]
    pub fn committed_by(mut self, committer: Author) -> Self {
        self.committer = Some(committer);
        self
    }

    /// A change of no files yet, committed with `message` and naming whom
    /// these files' commits name.
    pub(crate) fn change(&self, message: &str) -> Change {
        signed(
            Change::new(message),
            self.author.as_ref(),
            self.committer.as_ref(),
        )
    }

    /// The same files, a directory kept there by a file named `name` in
    /// it, in place of [`MARKER`]. No path names it: a call of one whose
    /// segment it is, is refused.
    ///
    /// # Errors
    ///
    /// Where `name` is not one name every file system takes.
    pub fn marker(mut self, name: &str) -> Result<Self, FilesError> {
        self.marker = one_name(name)?;
        Ok(self)
    }

    /// The same files, the branch's guard on GitLab kept in the directory
    /// `name` at the root of the branch, in place of [`GUARD`]. Every
    /// handle that writes one branch names the same directory.
    ///
    /// # Errors
    ///
    /// Where `name` is not one name every file system takes.
    pub fn guard(mut self, name: &str) -> Result<Self, FilesError> {
        self.guard = one_name(name)?;
        Ok(self)
    }

    /// A stage of no files yet: several files written and removed as one
    /// commit, each only where the branch holds what is expected of it.
    pub fn stage(&self) -> Stage<'_, H> {
        Stage::new(self, &self.message)
    }

    /// Forgets the handle's own last write, so the next call believes
    /// whatever head the forge answers: for a caller that set the branch
    /// back by force to a commit the handle saw before.
    pub fn forget(&self) {
        self.remembered.forget();
    }

    /// What tells the root of these files from every other a handle
    /// reaches: the repository by the URL of its API, the branch, and the
    /// directory of it the files are rooted at. None of it is a secret,
    /// and the cursor of a walk is bound to it.
    pub(crate) fn told(&self) -> String {
        let (url, root) = (self.repository.url(), self.rooted());
        format!("{url}\n{}\n{root}", self.reference)
    }

    /// The path of the repository that `segments`, below the root, name.
    pub(crate) fn full(&self, segments: &[String]) -> String {
        let all: Vec<&str> = self
            .root
            .iter()
            .chain(segments)
            .map(String::as_str)
            .collect();
        all.join("/")
    }

    /// The path of the marker of the directory `segments` name.
    pub(crate) fn marker_of(&self, segments: &[String]) -> String {
        format!("{}/{}", self.full(segments), self.marker)
    }

    /// Nothing, where `path` is one a call may name.
    ///
    /// # Errors
    ///
    /// [`Refused`](FilesErrorKind::Refused) where a segment of it is the
    /// marker's name, or it is in the guard's directory, which is at the
    /// root of the branch: both are the handle's own to write.
    pub(crate) fn open(&self, path: &Below) -> Result<(), FilesError> {
        let segments = path.segments();
        let guarded = self.root.is_empty() && segments.first() == Some(&self.guard);
        if guarded || segments.contains(&self.marker) {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                path,
                "the name is kept for a directory's marker or the branch's guard",
            ));
        }
        Ok(())
    }

    /// The entry of a listing of `directory` as the port names it, or
    /// nothing where it is a marker or, at the root of the branch, the
    /// guard's directory.
    pub(crate) fn named(&self, entry: &Listed, directory: Place<'_>) -> Option<Entry> {
        let name = entry.path().rsplit('/').next().unwrap_or_default();
        let guard = directory == Place::Root && self.root.is_empty() && name == self.guard;
        if guard || name == self.marker {
            return None;
        }
        Some(Entry::new(name, kind(entry.kind())))
    }

    /// The entry of a tree as a walk names it, by its path below the
    /// root, or nothing where a segment of that path is a marker's name
    /// or, at the root of the branch, its first is the guard's directory:
    /// what no call may name.
    pub(crate) fn placed(&self, entry: &Listed) -> Option<Entry> {
        // A tree listed below the root names nothing beside it, so what
        // follows the root's segments is the path below it.
        let below: Vec<&str> = entry.path().split('/').skip(self.root.len()).collect();
        let guarded = self.root.is_empty() && below.first() == Some(&self.guard.as_str());
        if guarded || below.contains(&self.marker.as_str()) {
            return None;
        }
        Some(Entry::new(below.join("/"), kind(entry.kind())))
    }

    /// What `entry` stands as, found in the listing `beside` of the
    /// directory `directory` names below the root.
    fn standing(&self, entry: &Listed, beside: &[Listed], directory: &[String]) -> Standing {
        let plain = match entry.kind() {
            Git::File => true,
            Git::Executable => false,
            Git::Directory => return Standing::Directory,
            _ => return Standing::Other,
        };
        let marker = self.marker_of(directory);
        Standing::File {
            sha: entry.sha().to_owned(),
            size: entry.size(),
            plain,
            marked: directory.is_empty() || beside.iter().any(|other| other.path() == marker),
        }
    }
}

/// What the port names an entry of git's `kind` as: a link or a submodule
/// is neither a file nor a directory.
const fn kind(kind: Git) -> EntryKind {
    match kind {
        Git::File | Git::Executable => EntryKind::File,
        Git::Directory => EntryKind::Directory,
        _ => EntryKind::Other,
    }
}

impl<H: Http> BranchFiles<H> {
    /// The commit the branch is read at: its head as the forge answers it,
    /// or the handle's own last write where the answer is from before it.
    /// Nothing where the branch is not there. The files of one commit are
    /// read at it, and the forge is asked nothing.
    pub(crate) async fn at(&self, place: Place<'_>) -> Result<Option<String>, FilesError> {
        if self.pinned {
            return Ok(Some(self.reference.clone()));
        }
        let flow = self
            .repository
            .branch(&self.reference)
            .map_err(|error| failed(place, &error))?;
        let head = run(flow, &self.http)
            .await
            .map_err(|error| failed(place, &error))?;
        Ok(head.map(|branch| self.remembered.read_at(branch.sha())))
    }

    /// What the directory at `directory`, a path of the repository, or its
    /// root where it names none, holds at the commit `at`: nothing where
    /// no directory is there. A git tree holds at least one entry, and
    /// GitLab answers a path that is no directory with none, so a listing
    /// of none is no directory.
    ///
    /// The listing confirms that nothing is there: Forgejo answers a
    /// directory it could not read as it answers one that is not there, and
    /// one taken for empty would be written over or left out of a walk.
    ///
    /// # Errors
    ///
    /// [`Refused`](FilesErrorKind::Refused) where it holds more than the
    /// API's limits read, or is there and was not read, and as the forge
    /// refuses.
    pub(crate) async fn entries(
        &self,
        at: &str,
        directory: Option<&str>,
        place: Place<'_>,
    ) -> Result<Option<Vec<Listed>>, FilesError> {
        let flow = self.repository.confirmed_directory(at, directory);
        self.whole(flow, place).await
    }

    /// What `flow`, the listing of one directory, finds, as
    /// [`entries`](Self::entries) answers it.
    ///
    /// # Errors
    ///
    /// [`Refused`](FilesErrorKind::Refused) where the directory holds more
    /// than the API's limits read, and as the forge refuses.
    async fn whole<F>(
        &self,
        flow: Result<F, ForgeError>,
        place: Place<'_>,
    ) -> Result<Option<Vec<Listed>>, FilesError>
    where
        F: Flow<Output = Option<Found<Listed>>, Error = ForgeError> + Send,
    {
        let flow = flow.map_err(|error| failed(place, &error))?;
        let listed = run(flow, &self.http)
            .await
            .map_err(|error| failed(place, &error))?;
        let Some(listed) = listed else {
            return Ok(None);
        };
        if !listed.whole() {
            return Err(FilesError::at(
                FilesErrorKind::Refused,
                place,
                "the directory holds more than the forge's listing is read of: raise the API's \
                 limits",
            ));
        }
        Ok(Some(listed.into_items()).filter(|entries| !entries.is_empty()))
    }

    /// What stands at `path` at the commit `at`, and whether the way to it
    /// is there.
    ///
    /// The directory of the path is listed. A tree is found only through
    /// trees, so a listing that answers vouches for every directory above
    /// it. Where none answers, the directory above is listed in turn, up
    /// to the root, until one does: what it holds at the next name is a
    /// file on the way, or nothing, a directory that is not there. So the
    /// way up confirms what was not listed, and the root of these files,
    /// which has nothing above it here, is confirmed by its listing.
    ///
    /// # Errors
    ///
    /// [`Escaped`](FilesErrorKind::Escaped) where something that is no
    /// directory stands on the way, [`Refused`](FilesErrorKind::Refused)
    /// where a directory stands there that the forge did not list, and as a
    /// listing is refused.
    pub(crate) async fn seen(&self, at: &str, path: &Below) -> Result<Seen, FilesError> {
        let segments = path.segments();
        let place = Place::Below(path);
        let deepest = path.parents().len();
        let mut depth = deepest;
        loop {
            let directory = segments.get(..depth).unwrap_or_default();
            let listed = Some(self.full(directory)).filter(|full| !full.is_empty());
            let way = depth == deepest;
            let entries = if depth == 0 {
                self.entries(at, listed.as_deref(), place).await?
            } else {
                let flow = self.repository.directory(at, listed.as_deref());
                self.whole(flow, place).await?
            };
            let Some(entries) = entries else {
                if depth == 0 {
                    return Ok(Seen {
                        standing: Standing::Nothing,
                        way,
                    });
                }
                depth = depth.saturating_sub(1);
                continue;
            };
            let child = self.full(segments.get(..=depth).unwrap_or_default());
            let found = entries.iter().find(|entry| entry.path() == child);
            return match (found, way) {
                (None, _) => Ok(Seen {
                    standing: Standing::Nothing,
                    way,
                }),
                (Some(entry), true) => Ok(Seen {
                    standing: self.standing(entry, &entries, directory),
                    way,
                }),
                (Some(entry), false) if entry.kind() == Git::Directory => Err(FilesError::new(
                    FilesErrorKind::Refused,
                    path,
                    format_args!("`{child}` is there, and the forge did not list it"),
                )),
                (Some(_), false) => Err(FilesError::new(
                    FilesErrorKind::Escaped,
                    path,
                    format_args!("`{child}` is on the way, and is no directory"),
                )),
            };
        }
    }

    /// What a write names to replace or remove the file at `full`, whose
    /// blob is `sha` at the commit `at`: the blob's sha on GitHub and
    /// Forgejo, and on GitLab the last commit that changed the file, which
    /// the file is read for.
    pub(crate) async fn revision(
        &self,
        at: &str,
        full: &str,
        sha: String,
        place: Place<'_>,
    ) -> Result<Revision, FilesError> {
        if self.repository.forge() != Forge::GitLab {
            return Ok(Revision::new(sha));
        }
        let flow = self
            .repository
            .file(at, full)
            .map_err(|error| failed(place, &error))?;
        let file = run(flow, &self.http)
            .await
            .map_err(|error| failed(place, &error))?;
        // A file the tree listed and the forge then answers none of is
        // named by its blob, which GitLab refuses, and the call reads
        // again.
        Ok(file.map_or_else(|| Revision::new(sha), |file| file.revision().clone()))
    }

    /// `change`, which also replaces the branch's guard, on GitLab.
    ///
    /// GitLab compares the revision a write names apart from the commit it
    /// then makes, so a write landing between the two would be taken over.
    /// It makes the commit itself on the branch's head, and refuses one
    /// that removes a file that is not there, or makes one that is. So the
    /// branch holds one guard, a file named after the commit it was made
    /// on, and every commit removes the guard it read and makes its own:
    /// of two commits that read one guard, one alone is taken.
    ///
    /// Every guard the directory holds is removed, so a branch that came
    /// to hold several, as one merged into it would, holds one again.
    async fn guarded(
        &self,
        at: &str,
        mut change: Change,
        place: Place<'_>,
    ) -> Result<Change, FilesError> {
        let held = self.entries(at, Some(self.guard.as_str()), place).await?;
        for guard in held.unwrap_or_default() {
            let revision = self
                .revision(at, guard.path(), guard.sha().to_owned(), place)
                .await?;
            change = change.delete(guard.path(), revision);
        }
        Ok(change.create(&format!("{}/{at}", self.guard), at))
    }

    /// Writes `change` as one commit on the branch, which was read at the
    /// commit `at`, and answers the commit it made; nothing where the forge
    /// refused it as a conflict, or as naming what is not there, which a
    /// file removed since it was read is: the caller reads again.
    ///
    /// The commit is made from `at`, never from a second read of the
    /// branch: GitHub may answer that read with the head from before the
    /// handle's last write, and a commit of several files started there
    /// would be refused for as long as it did.
    pub(crate) async fn committed(
        &self,
        at: &str,
        change: Change,
        place: Place<'_>,
    ) -> Result<Option<String>, FilesError> {
        let change = if self.repository.forge() == Forge::GitLab {
            self.guarded(at, change, place).await?
        } else {
            change
        };
        let flow = self
            .repository
            .commit_files_from(&self.reference, &change, at)
            .map_err(|error| failed(place, &error))?;
        match run(flow, &self.http).await {
            Ok(made) => {
                self.remembered.wrote(made.commit(), at);
                Ok(Some(made.commit().to_owned()))
            }
            Err(error) if matches!(error.reason(), Kind::Conflict | Kind::Missing) => Ok(None),
            Err(error) => Err(failed(place, &error)),
        }
    }
}

impl<H> fmt::Debug for BranchFiles<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BranchFiles")
            .field("forge", &self.repository.forge())
            .field("repository", &self.repository.path())
            .field("branch", &self.reference)
            .field("root", &self.rooted())
            .finish_non_exhaustive()
    }
}

/// `change`, naming `author` and `committer` where they are named.
pub(crate) fn signed(
    change: Change,
    author: Option<&Author>,
    committer: Option<&Author>,
) -> Change {
    let change = match author {
        Some(author) => change.by(author.clone()),
        None => change,
    };
    match committer {
        Some(committer) => change.committed_by(committer.clone()),
        None => change,
    }
}

/// `name`, where it is one name every file system takes.
///
/// # Errors
///
/// [`Refused`](FilesErrorKind::Refused) where it is none, or more than
/// one.
fn one_name(name: &str) -> Result<String, FilesError> {
    match Below::with(name, Names::Portable) {
        Ok(read) if read.as_str() == name && read.segments().len() == 1 => Ok(name.to_owned()),
        _ => Err(FilesError::at(
            FilesErrorKind::Refused,
            Place::Root,
            "the name is not one name every file system takes",
        )),
    }
}

/// What the port says of what the forge answered of `place`: escaped where
/// what stands at a path is no file; unavailable where asking again later
/// may be answered otherwise, as where nothing answered, its rate limit was
/// reached or it failed itself; and refused, in the forge's own words,
/// otherwise.
pub(crate) fn failed(place: Place<'_>, error: &ForgeError) -> FilesError {
    let reason = match error.reason() {
        Kind::NotAFile => FilesErrorKind::Escaped,
        _ if error.transient() => FilesErrorKind::Unavailable,
        _ => FilesErrorKind::Refused,
    };
    FilesError::at(reason, place, error)
}

/// `place` refused, as the branch is not there.
pub(crate) fn no_branch(place: Place<'_>) -> FilesError {
    FilesError::at(
        FilesErrorKind::Absent,
        place,
        "the branch is not there, or the token is not shown it",
    )
}

/// `place` refused, as the forge kept refusing the commit of a call.
pub(crate) fn exhausted(place: Place<'_>) -> FilesError {
    FilesError::at(
        FilesErrorKind::Refused,
        place,
        format_args!(
            "the forge refused the commit {MOST_TRIES} times, as the branch kept moving on or \
             holds what no write is made over"
        ),
    )
}

#[cfg(test)]
mod tests;
