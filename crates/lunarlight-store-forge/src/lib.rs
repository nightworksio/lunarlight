//! Layer 3, edges, backend: the key-value port kept in a branch on GitHub,
//! GitLab or Forgejo.
//!
//! [`BranchKv`] is a [`Kv`](lunarlight_store::Kv) whose every value is a file
//! on one branch of a repository, written through `lunarlight-forge`'s requests
//! and sent by any [`Http`](lunarlight_http::Http). So a tool that already has a
//! token for a repository keeps its state there, in the open and in its
//! history, with no database beside it.
//!
//! A forge answers the tree of a directory, and none from a file on. So a
//! page of the keys under a prefix is cut from the prefix's whole tree, with
//! no value read, in the order of the keys' parts, each compared byte by byte.
//!
//! Each file holds, before its value, a write stamp drawn for that write
//! alone, and a write compares that stamp with the one the caller read.
//!
//! A forge compares a file by its blob sha, which is the hash of what it
//! holds, so a value written back as it was has the sha it had: a write
//! that saw the first value would be taken over one it never saw.
//!
//! The stamp makes every write's file one no earlier write made, so the
//! blob sha the forge compares changes with each write, and the
//! versionstamp the store answers is the stamp.
//!
//! GitLab compares the revision a write names apart from the commit it
//! makes, so a write landing between the two would be taken over.
//!
//! There each value is kept beside a mark of its stamp, which a write
//! deletes as it makes its own, in one commit, and GitLab, which refuses a
//! commit that deletes a file not on the head it is made on, takes one
//! write of a stamp alone.
//!
//! GitHub may answer a read of the branch with a file as it was before a
//! write it has just taken, while it checks each write against the branch's
//! head, so a store that read its own write back would take it for
//! another's.
//!
//! A write is checked in one place, the branch at the forge, wherever it is sent
//! from: of two that expect the same, one is let through. Another process's
//! write may be read late all the same, so the store is not
//! [`Current`](lunarlight_store::Current), and nothing that signs people in is
//! kept in it.
//!
//! On GitHub the store keeps, for each path it wrote, the commit its last
//! write of it made and the revisions the path had before.
//!
//! A read of the branch, or a tree of it, that answers one of those reads
//! the path at that commit, and one that answers anything else is of that
//! write or a later one, and the path is read at the branch from then on.
//!
//! A path another store removed after this one made it is read as removed
//! on the first read that finds no file there: the store then asks for the
//! branch's head, and reads the path at its own write's commit only while
//! the head is before that write.
//!
//! A list reads the tree below its prefix once, and its values a hundred to
//! a query of GitHub's or GitLab's GraphQL API, where the forge has one that
//! reads them, so it asks a few requests for many values; its
//! [`keys`](lunarlight_store::Kv::keys) reads the tree alone.
//!
//! [`BranchKv::parts`] reads one level alone, the parts that come next after
//! a prefix, at an entry of the forge's listing for each.
//!
//! A file at a key's path that the store did not write is refused as
//! [`Foreign`](lunarlight_store::FailedKind::Foreign), and never read as a
//! value or written over. A list has nowhere to name it, so it is refused
//! too; [`BranchKv::listing`] answers every value beside it, and names the
//! keys it passed over.
//!
//! A file longer than an answer is read within is one of those, so none that
//! is planted at a key's path keeps the rest from being listed; and a value
//! that could not be read back for its length at the longest path a key has
//! is refused before it is written, whatever its own key: `most_value` says
//! how long that is under the API's limits, about 5.9 MB at their default.
//!
//! A write on a branch that is not there is refused, and [`NoBranch`] tells
//! it from every other refusal: also where the store makes its branch, and
//! the forge makes none in a repository that holds other branches.
//!
//! What a forge refuses is a [`StoreError`](lunarlight_store::StoreError) by
//! [`store_error`], which an application that asks the same forge beside its
//! store words its own refusals by, and the forge's error is its source.
//!
//! A caller that kept values in files of its own form moves them in with
//! [`BranchKv::moving`]: each value is made in the commit that removes its
//! old files, at most `lunarlight-forge`'s
//! [`MOST_CHANGED`](lunarlight_forge::MOST_CHANGED) files a commit, so a move
//! that stops between two commits leaves each value in one place alone, and
//! is run again to finish.
//!
//! A key that holds another value already keeps it, and so do the old files,
//! as [`Moved::Other`] tells the caller, and an old file written since it
//! was read refuses the commit.
//!
//! [`BranchKv::import`] writes values that were in no file so, each whose key
//! holds none, and [`BranchKv::creating`] adds the files of one value to a
//! change the caller commits.
//!
//! What the store imported or moved it reads right after, though GitHub still
//! answers the branch without it. Another store, as in another process, knows
//! of no such write, so one that finds nothing where there may be old files
//! looks for them first.
//!
//! A store given the first commit of its branch,
//! [`BranchKv::making_branch`], makes the branch where a write finds it not
//! there, with no history, through `lunarlight-forge`'s
//! [`create_orphan_branch`](lunarlight_forge::Repository::create_orphan_branch),
//! so none of the repository's files or workflows ride on it.
//!
//! It does so on GitHub in any repository that holds a commit, and on
//! GitLab and Forgejo in one that holds none.
//!
//! Of two stores that make one branch, one makes it, and the other reads it
//! and writes on it.
//!
//! Each commit is made with one message, the caller's or the store's own, or
//! with one the caller makes of the key it writes,
//! [`BranchKv::message_for`], so the branch's history names what was written.
//!
//! A write is a commit, so a branch keeps what is written seldom: settings, a
//! cursor, a lease, the state of a scheduled job. Every write is a request or
//! two and a commit, a forge limits how often a token may ask, and a branch
//! that every write runs CI on runs it for each.
//!
//! With the `problem` feature, which is off by default, [`NoBranch`]
//! explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod key;
mod no_branch;
#[cfg(feature = "problem")]
mod problem;
mod remembered;
mod store;
mod stored;

pub use error::store_error;
pub use no_branch::NoBranch;
pub use store::{BranchKv, Listing, Moved, Moving};
