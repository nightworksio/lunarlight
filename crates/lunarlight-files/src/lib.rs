//! Layer 3, edges: files below a directory, behind a port, where a path
//! never climbs out, nothing is followed through a link, and a write is
//! whole or not at all.
//!
//! A program keeps its state, a credential among it, in a directory, and
//! reads files a repository or another program put there. Each of those
//! files is a way out of the directory for whoever could write in it: a
//! name that climbs with `..`, a symbolic link to the program's own
//! secrets, a link put on the way between a check and the write it guards.
//!
//! And a write cut short by a crash leaves half a file that the next start
//! reads as a whole one. The rules against all of that are the same in
//! every program, so they are written here once.
//!
//! What is here:
//!
//! - [`Below`], a path checked to stay below the directory it is read from:
//!   relative, parted by `/`, climbing through no `..`, as
//!   `lunarlight_glob::stays_below` says, and with no segment the platform
//!   cannot hold. [`Names`] says how strictly a segment is read: as any name
//!   a Unix file system takes, as one every platform takes in any script,
//!   or as one every file system takes, of printable ASCII; and
//!   [`Separators`] whether a `\` parts it as well, as Windows reads a path,
//!   each segment then a name Windows takes, and never a drive, a UNC or a
//!   device path. A [`Reading`] is the two together, and
//!   [`Below::or_root`] reads `.` as the directory itself.
//! - A path is held to that rule both as it was written and as it is
//!   kept, as `lunarlight_glob::kept_below` keeps it: `./C:x` is `C:x`
//!   without its `.`, and leaves. So a [`Below`] read again from what it
//!   is written as is itself.
//! - [`Kept`], what a write makes: the mode of the file and of the
//!   directories it makes on the way, whether it makes them, and whether
//!   every directory on the way must be the writer's own. [`Kept::OWNER`] is
//!   a file only its owner can read.
//! - [`Files`], the port: a read with a bound on its size, a write that
//!   lands whole, and a removal, each of a [`Below`] in the directory the
//!   implementation is rooted at. A file is also made only where none is,
//!   and a file or a directory moved, each in one step; a directory is
//!   made and listed, and a path asked whether something stands at it and
//!   when it was last changed. [`DynFiles`] is its twin as a trait object.
//! - [`Entry`], a name in a listed directory, with its [`EntryKind`], and
//!   [`Place`], where a listing reads: the root or a directory below it.
//! - [`FilesError`], why an implementation did not do what it was asked,
//!   [`FilesErrorKind::Unsupported`] among its reasons, for what an
//!   implementation cannot do in one step and so does not do; and
//!   [`Error`], why a path was refused.
//! - [`Objects`], the port of a store of whole objects by key, a bucket,
//!   which has no directories, with [`DynObjects`] and [`ObjectsError`];
//!   and [`ObjectFiles`], the [`Files`] kept in one, each directory a
//!   marker, so that a file and a directory are kept apart in a bucket as
//!   they are on a disk.
//!
//! A core crate reaches no file system, so the implementations are crates
//! of their own: `lunarlight-files-std`, over the standard library and, on
//! Unix, the directory-handle calls, whose promises on each platform are
//! written there; and for each kind of bucket an adapter of its own,
//! which writes the [`Objects`] its files are kept in.
//!
//! # Credentials
//!
//! A path names a file and holds no secret, so [`Below`] prints as it is
//! written. What a file holds may be one, and is handed back as bytes that
//! this crate never prints. A [`FilesError`] quotes the platform's words
//! through `lunarlight_secret::withheld::Quoted`.
//!
//! With the `problem` feature, which is off by default, the errors explain
//! themselves as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_files::{Below, Names, Separators};
//!
//! let state = Below::new("state/./session.json")?;
//! assert_eq!(state.as_str(), "state/session.json");
//! assert_eq!(state.name(), "session.json");
//!
//! assert_eq!(Below::new("../etc/passwd").unwrap_err().kind(), "parent");
//! assert_eq!(Below::with("CON.txt", Names::Portable).unwrap_err().kind(), "unportable");
//!
//! let written = Below::with("templates\\body.md", Separators::Both)?;
//! assert_eq!(written.as_str(), "templates/body.md");
//! assert_eq!(Below::with("..\\secret", Separators::Both).unwrap_err().kind(), "parent");
//! assert_eq!(Below::with("templates\\body.md", Separators::Slash).unwrap_err().kind(), "backslash");
//! assert_eq!(Below::or_root(".", Names::Any)?, None);
//! # Ok::<(), lunarlight_files::Error>(())
//! ```

#![forbid(unsafe_code)]
// A path is a stranger's text, and an overflow in a count of it panics in a
// debug build and wraps in a release one. Each count is bounded by the
// length of a text in memory.
#![deny(clippy::arithmetic_side_effects)]

mod below;
mod entry;
mod error;
mod failed;
mod kept;
mod object_files;
mod objects;
mod port;
#[cfg(feature = "problem")]
mod problem;

pub use below::{Below, MOST_SEGMENT_BYTES, Names, Reading, Separators};
pub use entry::{Entry, EntryKind, Place};
pub use error::Error;
pub use failed::{FilesError, FilesErrorKind};
pub use kept::Kept;
pub use object_files::ObjectFiles;
pub use objects::{DynObjects, Objects, ObjectsError};
pub use port::{DynFiles, Files};
