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
//!   a file only its owner can read. It also says whether the umask narrows
//!   those modes, whether what root makes goes to the owner of the
//!   directory it is in, and whether a file made new may stand empty at its
//!   name first.
//! - [`Files`], the port: a read with a bound on its size, a write that
//!   lands whole, and a removal, each of a [`Below`] in the directory the
//!   implementation is rooted at. A file is also made only where none is,
//!   and a file or a directory moved, neither ever replacing; a directory is
//!   made, taken away where it holds nothing, and listed, and a path asked
//!   whether something stands at it and when it was last changed.
//!   [`DynFiles`] is its twin as a trait object.
//! - [`Entry`], a name in a listed directory, with its [`EntryKind`], and
//!   [`Place`], where a listing reads: the root or a directory below it.
//! - [`Walk`], how the files below a directory are listed, of that
//!   directory alone or however deep, within bounds on its depth, on the
//!   files it names in all and on those of one page, passing over the
//!   directories of the names it is given, as `node_modules`, and those
//!   a [`PassingRule`] passes over, as every one that starts with a
//!   dot. A page is a [`Walked`]: each file a [`Found`], in the order of
//!   the bytes of its path, and the [`Cursor`] the next page is asked for with.
//! - [`Listing`] and [`Descent`], what an implementation fills a page
//!   through, so that each reads a cursor, orders the files and holds the
//!   bounds as every other does.
//! - [`FilesError`], why an implementation did not do what it was asked,
//!   [`FilesErrorKind::Unsupported`] among its reasons, for what an
//!   implementation cannot do without replacing or losing a file, and
//!   [`FilesErrorKind::Unflushed`], for what is in its place and may not
//!   survive a power cut; and
//!   [`Error`], why a path was refused.
//! - [`Objects`], the port of a store of whole objects by key, a bucket,
//!   which has no directories, with [`DynObjects`] and [`ObjectsError`],
//!   and [`Keys`], what it names of the keys below a prefix; and
//!   [`ObjectFiles`], the [`Files`] kept in one, each directory a
//!   marker, so that a file and a directory are kept apart in a bucket as
//!   they are on a disk.
//! - [`SignedReads`], [`SignedUploads`] and [`UnboundedUploads`], the ports
//!   that sign a link by which a client reads or writes one file without
//!   the program passing its bytes on, each a promise its implementation's
//!   store keeps. A link holds for a [`Lifetime`], an upload to an
//!   [`Upload`], and what is signed is a [`SignedLink`] or a
//!   [`SignedForm`], neither of which shows itself.
//!
//! A core crate reaches no file system, so the implementations are crates
//! of their own: `lunarlight-files-std`, over the standard library and, on
//! Unix, the directory-handle calls, whose promises on each platform are
//! written there; and for each kind of bucket an adapter of its own,
//! which writes the [`Objects`] its files are kept in.
//!
//! # A cursor
//!
//! A [`Cursor`] is text an implementation made: the kind of
//! implementation, whether the listing goes deep, how many files the pages
//! before named, the path of the last of them, and what the implementation
//! pinned the listing to, as a branch's files pin a commit. It holds no
//! secret, so a program hands it to its own caller and takes it back.
//!
//! What comes back is a stranger's text. It is read within
//! [`MOST_CURSOR_BYTES`], and refused as [`FilesErrorKind::BadCursor`]
//! unless it is, to the byte, what this kind of implementation writes for
//! a listing as deep, and its path is one as a [`Below`] keeps it, below
//! the directory listed and no deeper than the listing goes.
//!
//! It ends in a sum of that text, of the directory listed, of what the
//! implementation names its root by: a bucket, a directory of the host, a
//! repository and a branch, and of the names the walk passes over, its
//! rule's among them. None of them is written in it, so a cursor is taken
//! only at the root and the directory it was made for, by a walk that
//! passes over the same names.
//!
//! The sum tells a cursor that was cut, retyped or carried elsewhere; it is
//! no seal. A cursor somebody wrote by its form names a place in a listing
//! they could ask for from its start, and a count that bounds their own
//! listing alone.
//!
//! Of a pinned listing they name the pin too, and so any state the
//! implementation still holds, as any commit whose id they know. A program
//! that lets a stranger list a branch and not its other commits keeps the
//! cursor, and hands out a name for it.
//!
//! A listing whose pin is gone is refused as
//! [`FilesErrorKind::Expired`], and is started again.
//!
//! # A file written in pieces
//!
//! A [`Files`] is handed a file whole. One too large for that is staged:
//! [`StagedFiles::stage`] makes it beside its place under a name of its own,
//! [`Staged::add`] writes each piece as it comes, and [`Staged::land`] makes
//! it durable and moves it to its place, whole or not at all, so no reader
//! sees part of one.
//!
//! One given up on is taken away, by [`Staged::abandon`] or as it is let go
//! of where the platform can. What a crash leaves is taken away by
//! [`StagedFiles::sweep`], by its age, of what the implementation was told is
//! this program's own: a directory of a bucket, or a writer's name on a disk.
//!
//! In a store of objects each is a write in parts, which [`PartedObjects`]
//! asks of the store and [`ObjectFiles`] makes files of. An implementation
//! that has no such write implements neither port: files kept on a branch
//! are written whole.
//!
//! # A file read in pieces
//!
//! [`Files::read`] hands a file back whole. [`OpenedFiles::open`] opens one
//! to be read a piece at a time: [`Opened::version`] says how long it is, its
//! entity tag and when it was changed, and [`Opened::read`] answers bytes from
//! wherever it is asked.
//!
//! Every piece is of the version that was opened. A disk keeps that version
//! for whoever holds it open while another is moved in its place. A bucket does
//! not, so there, and for a file written over where it stands, the read is
//! refused as [`FilesErrorKind::Changed`], and two versions are never joined.
//!
//! A store of objects answers ranges as [`RangedObjects`], which
//! [`ObjectFiles`] reads files by. Files kept on a branch are read whole.
//!
//! # Links
//!
//! A client that sends a large file through the program holds the program
//! up twice, so it is handed the right to one file for a time instead. What
//! a store holds that client to differs, and each port says one promise:
//!
//! - [`SignedReads`]: one file read. A bucket of S3's or R2's, and a
//!   directory a route serves.
//! - [`SignedUploads`]: one file written, held to a size, a media type and
//!   a checksum. S3's POST form, and a directory a route serves. R2 has no
//!   such form, so its links implement no such port.
//! - [`UnboundedUploads`]: one file written, held to its media type and to
//!   no size. S3 and R2, by a presigned `PUT`.
//!
//! No link of any of them says what the bytes are: the media type is what
//! the client sent them as. And none can be taken back, so each is short.
//!
//! With the `grants` feature, which is off by default, `Grants` makes and
//! checks what a directory of the host is served by: a grant is a JWT (RFC
//! 7519, held to RFC 8725) for one method on one path of one route until it
//! expires, and `GrantedLinks` the links that carry one.
//!
//! The route asks `Grants::check` before it opens the file, and holds what it
//! is sent to the grant's `Upload`: whole by `Upload::takes`, or a piece at a
//! time by `Upload::receiving`.
//!
//! # Credentials
//!
//! A path names a file and holds no secret, so [`Below`] prints as it is
//! written. What a file holds may be one, and is handed back as bytes that
//! this crate never prints. A [`FilesError`] quotes the platform's words
//! through `lunarlight_secret::withheld::Quoted`. A link is a credential
//! until it expires, and is a secret.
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
#[cfg(feature = "grants")]
mod grants;
mod kept;
mod links;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod object_files;
mod objects;
mod opened;
mod parts;
mod port;
#[cfg(feature = "problem")]
mod problem;
mod ranged;
mod staged;
mod walk;

pub use below::{Below, MOST_SEGMENT_BYTES, Names, Reading, Separators};
pub use entry::{Entry, EntryKind, Place};
pub use error::Error;
pub use failed::{FilesError, FilesErrorKind};
#[cfg(feature = "grants")]
pub use grants::{
    FEWEST_KEY_BYTES, GrantError, Granted, GrantedLinks, Grants, MOST_GRANT_BYTES, PARAMETER,
    Receiving, UploadError,
};
pub use kept::Kept;
pub use links::{
    DynSignedReads, DynSignedUploads, DynUnboundedUploads, Lifetime, LinkError, LinkErrorKind,
    LinkMethod, SignedForm, SignedLink, SignedReads, SignedUpload, SignedUploads, UnboundedUploads,
    Upload,
};
pub use object_files::ObjectFiles;
pub use objects::{DynObjects, Keys, Objects, ObjectsError};
pub use opened::{DynOpened, DynOpenedFiles, Opened, OpenedFiles, Version};
pub use parts::{DynPartedObjects, PartedObjects, Unfinished};
pub use port::{DynFiles, Files};
pub use ranged::{DynRangedObjects, RangedObjects};
pub use staged::{DynStaged, DynStagedFiles, Staged, StagedFiles};
pub use walk::{
    Asked, Cursor, Descent, Found, Listing, MOST_CURSOR_BYTES, PassingRule, Walk, Walked,
};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a file is not read, written, listed or linked to into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
