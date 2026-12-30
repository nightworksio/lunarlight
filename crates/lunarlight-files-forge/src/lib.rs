//! Layer 3, edges, backend: the files port over one branch of a repository
//! on GitHub, GitLab or Forgejo.
//!
//! [`BranchFiles`] is a [`Files`](lunarlight_files::Files) whose root is a
//! branch, or a directory of one, written through `lunarlight-forge`'s
//! requests and sent by any [`Http`](lunarlight_http::Http). So a tool
//! that already has a token for a repository keeps its files there, in the
//! open and in its history, with no disk and no bucket beside it.
//!
//! A write is a commit, so a branch keeps what is written seldom. Every
//! call is a few requests, a forge limits how often a token may ask, and a
//! branch that every push runs CI on runs it for each write.
//!
//! # One commit read, one commit written
//!
//! Every call first reads the commit the branch is at, and then
//! everything else at that commit: what a directory holds, what a file
//! holds, when a path last changed. So a call decides by one state of the
//! branch, never by parts of two.
//!
//! A call that writes makes one commit, of every file it changes, and the
//! forge takes it only where the branch still holds what the call read.
//! Where it does not, the call reads again, up to [`MOST_TRIES`] times.
//! Nothing is done in two commits that a failure between could leave half
//! done.
//!
//! A commit names the token's account as its author and its committer,
//! or whom [`BranchFiles::by`] and [`BranchFiles::committed_by`] name
//! where the forge takes them.
//!
//! What a forge has no one commit for is refused as
//! `FilesErrorKind::Unsupported`: a move of a directory, which would
//! leave behind a file written into it meanwhile, and a move of an
//! executable file, which a forge would write back as a plain one.
//!
//! # Many files read at once
//!
//! [`BranchFiles::held_many`] reads many files at one commit in few
//! requests: the head once, the tree below the root once, and the files
//! together, on GitHub a hundred in one query.
//!
//! On GitHub and Forgejo a blob's sha is the revision a write names, so
//! the handle keeps the blobs it read by their sha, at most
//! [`MOST_KEPT_BLOB_BYTES`] of them, and reads none of them again.
//!
//! # The files of a commit
//!
//! [`CommitFiles`] reads the files of one commit, named by its whole id, in
//! as few requests: many at once, one, a directory or a walk. It is no
//! `Files`, as a commit never changes, so nothing that writes is there to
//! call.
//!
//! [`ReadOnlyCommitFiles`] hands the same files to code that takes any
//! `Files` and only reads. Each call that changes something is refused as
//! `FilesErrorKind::Unsupported`, and the forge is asked nothing.
//!
//! A commit the forge does not hold is refused as `FilesErrorKind::Absent`,
//! and never read as one that holds nothing.
//!
//! # Directories
//!
//! Git keeps no directory that holds no file. A directory made through
//! the port holds a marker, a file named [`MARKER`], and a removal or a
//! move that takes a file out of a directory makes the marker in the same
//! commit. So a directory outlives its files, as it does on a disk.
//!
//! A directory is taken away where it holds its marker alone, by the
//! commit that deletes the marker, and makes the marker of the one above
//! where that holds none.
//!
//! A listing leaves the markers out, and no path may name one. Nothing is
//! followed: git holds a symbolic link as a file of its own kind, and a
//! call that meets one, or a submodule, is refused.
//!
//! A forge that did not answer, whose rate limit was reached, or that failed
//! itself with a status of 500 or more is `FilesErrorKind::Unavailable`, and
//! asking again later may pass; anything else it answered is refused in its own
//! words.
//!
//! # A walk
//!
//! A walk of the files below a directory is of one commit. Its first page
//! reads the branch's head and writes the commit's id in the cursor, and
//! every page after is read at that commit, whatever the branch is at by
//! then. Where the forge holds the commit no more, as after a push by
//! force, the page is refused as `FilesErrorKind::Expired`, and the walk is
//! started again.
//!
//! A walk that goes deep asks the forge for the whole tree below the
//! directory. Where the forge answers part of it, as GitHub does past its
//! own limit, the walk goes a directory at a time instead.
//!
//! A handle keeps the last whole tree it listed, by its commit and its
//! directory, where it holds at most [`MOST_KEPT_ENTRIES`] entries. So the
//! pages of a walk after the first ask the forge nothing. It is kept as the
//! handle's own writes are, behind a lock held across no wait, and a second
//! handle of the same branch keeps its own.
//!
//! A cursor is bound to the repository, the branch, the root and the
//! directory it was made for, and is refused anywhere else. Whoever writes
//! a cursor names a commit: a walk by it names the files of any commit of
//! the repository whose id they know, and reads none.
//!
//! # Several files as one commit
//!
//! The port writes one file a call. A [`Stage`] gathers several files to
//! write and remove, each with what the branch is expected to hold there,
//! an [`Expect`]: nothing, or a file at the revision a [`Held`] read gave.
//!
//! It is committed as one commit or not at all. Where the branch holds
//! other than expected, it is refused as an [`Error::Conflict`] that names
//! every file that differs.
//!
//! # A handle reads its own writes
//!
//! GitHub may answer a read of a branch with the head it had before a
//! write it has just taken. A handle that believed it would read its own
//! write as not made.
//!
//! So a handle keeps the commit its last write made, and at most
//! [`MOST_HEADS`] heads it was answered before that write. An answer that
//! names one of those heads is from before the write, and the handle
//! reads at its own commit instead. Its next commit is made from that
//! commit too, never from a second read of the branch.
//!
//! An answer that names any other head is newer: it is believed, and
//! everything kept is forgotten. At most [`MOST_OVERRULED`] answers in a
//! row are overruled, and the next is believed whatever it names.
//!
//! A commit's id is never another commit's, so a file written back as it
//! was does not mislead the rule. A branch set back by force to a head the
//! handle saw does, until that bound is reached or the caller says
//! [`BranchFiles::forget`]. What is kept is the handle's alone, and is
//! gone with it.
//!
//! # GitLab's guard
//!
//! GitHub and Forgejo compare what a write expects in the commit itself.
//! GitLab compares the revision a write names apart from the commit it
//! then makes, so a write landing between the two would be taken over.
//!
//! GitLab does refuse a commit that removes a file that is not there, or
//! makes one that is. So on GitLab the branch holds one guard: a file in
//! the directory [`GUARD`] at its root, named after the commit it was made
//! on. Every commit removes the guard it read and makes its own, so of
//! two commits that read one guard, one alone is taken.
//!
//! The guard holds among the handles that write through it. A push by
//! hand that leaves the guard as it is, landing between GitLab's compare
//! and its commit, is still taken over.
//!
//! # Credentials
//!
//! The token is `lunarlight-forge`'s to hold, as a secret. What a file
//! holds may be one, and is handed back as bytes that this crate never
//! prints: a [`Held`] and a [`Stage`] show it by its length alone, and a
//! refusal quotes the forge through `lunarlight_secret::withheld::Quoted`.
//!
//! With the `problem` feature, which is off by default, [`Error`] explains
//! itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// A count of tries or of heads is bounded by a constant, and each sum is
// saturating.
#![deny(clippy::arithmetic_side_effects)]

mod blobs;
mod branch;
mod commit;
mod error;
mod many;
mod port;
#[cfg(feature = "problem")]
mod problem;
mod read_only;
mod remembered;
mod stage;
mod trees;
mod walked;

pub use blobs::MOST_KEPT_BLOB_BYTES;
pub use branch::{BranchFiles, GUARD, MARKER, MESSAGE, MOST_TRIES};
pub use commit::CommitFiles;
pub use error::Error;
pub use port::Held;
pub use read_only::ReadOnlyCommitFiles;
pub use remembered::{MOST_HEADS, MOST_OVERRULED};
pub use stage::{Expect, Landed, Stage};
pub use trees::MOST_KEPT_ENTRIES;
