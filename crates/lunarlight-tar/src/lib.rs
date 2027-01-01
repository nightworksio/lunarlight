//! Layer 1, values: tar archives read from bytes, within limits, with
//! every path held below the directory it is unpacked into.
//!
//! A release, a plugin and a backup each arrive as a tar archive, and each
//! is a stranger's bytes:
//!
//! - An archive names its own paths, so one names `../../etc/cron.d/job`
//!   or `/root/.ssh/authorized_keys`.
//! - It holds links, so one links `logs` to `/etc` and then writes
//!   `logs/passwd`.
//! - It says of itself how much it holds, so a kilobyte says it holds a
//!   terabyte.
//!
//! A reader that trusts any of that writes where it was never meant to, or
//! runs out of memory.
//!
//! So an archive is read here whole, before anything is done with it:
//!
//! - [`read`] reads the bytes of an archive into its entries, in order.
//!   Each [`Entry`] has its [`Head`], its path, its [`EntryKind`], its mode,
//!   its [`Owner`] and its [`Time`], and what it holds, borrowed from the
//!   archive. ustar, GNU tar's format and the
//!   first tar's are read, with pax records for a path and a size and
//!   GNU's long names for a path longer than a header holds.
//! - A path is relative, parted by `/`, with no `..`, no `\` and no NUL,
//!   and is told with its empty and `.` segments passed over: the rule
//!   `lunarlight_glob::stays_below` holds every path below a directory
//!   to. An archive with one path that breaks it is refused whole. The
//!   directory itself, as `./` names it, is passed over.
//! - The path that is told is held to that rule as well as the one that
//!   was written: `./C:x` is `C:x` without its `.`, a place on a drive, and
//!   is refused. So a path told here is told as itself when read again.
//! - A link, a device and a pipe are told as what they are, where the
//!   caller asks for them, and refuse the archive where not. Nothing is
//!   read through one: no link is followed and none is made here, and
//!   a link's target is not read at all. What to do with one is the
//!   caller's. One that says a size, as a directory named with a `/` may,
//!   is refused: GNU tar passes the bytes it says over and Python reads
//!   some as a file's, so each reader would find other entries.
//! - A header's checksum is held, and an archive ends at its two empty
//!   blocks: one cut short, in a header, in a file or between two
//!   entries, is refused as that and not read as the smaller archive it
//!   looks like.
//! - [`write()`] writes entries as a ustar archive, the same bytes for the
//!   same entries, which [`read`] reads as them again: for a program that
//!   packs what it made, and for a test that needs an archive.
//! - An [`Unpacker`] reads an archive that comes in pieces and is held
//!   nowhere whole, and a [`Packer`] writes one so. Their answers are those of
//!   [`read`] and [`write()`], the refusals among them, wherever the archive
//!   was cut. What a stream cannot is to refuse an archive before its first
//!   entry is answered, so what is made of one is kept aside until its end.
//! - [`Limits`] bound how many entries an archive holds, how many bytes
//!   one holds and all hold together, how long and how deep a path is, and
//!   how many bytes a header says more of an entry in, each refused by a
//!   kind of its own and before the bytes it speaks of are looked for.
//!
//! Nothing here touches a disk: bytes go in and entries come out. Putting
//! them below a directory is `lunarlight-files-std`'s, which writes each
//! through the files port's confined calls.
//!
//! # What is not read
//!
//! An archive that holds anything but files and directories is refused as
//! [`Kind::Unsupported`]: a link, a device, a pipe, a sparse file, or a type of
//! entry of the writer's own. Where [`Limits::others`] asks for
//! [`Others::Told`] each is told instead, as an [`Entry`] with its path and its
//! [`EntryKind`] and nothing it holds. So none is left out in silence, and one
//! whose path leaves the directory refuses the archive either way.
//!
//! What an entry of a type this reader does not know holds is read past by the
//! size it says, as POSIX asks. Another reader may know better, and find other
//! entries after it.
//!
//! A checksum is the sum of the header's bytes as unsigned numbers, which
//! is what POSIX says and every current writer writes. A link's target is
//! read past, and so is the name of a person or a group beside its number.
//!
//! A name is text unless [`Limits::names`] asks for [`Names::Bytes`]: a name
//! on a Unix disk is any bytes, and an archive that gives one back holds them
//! as they are. Every other rule of a path holds for such a name too.
//!
//! A path is held to the rule of paths, not to what a platform takes as a
//! name. A `:` in a segment, a segment such as `C:` after the first, a
//! device's name such as `CON` and a name that ends in `.` are each a
//! name on Unix and something else on Windows. Which of them are made is
//! for whatever unpacks the entries to say, as `lunarlight-files-std`
//! does.
//!
//! # Nothing printed
//!
//! An [`Error`] holds a kind and the number of a header, and nothing of
//! the archive. An [`Entry`]'s `Debug` shows its kind, its mode and its
//! size, and neither its path nor what it holds.
//!
//! With the `problem` feature, which is off by default, [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_tar::{EntryKind, Kind, Limits, read};
//!
//! // An archive of no entries is the two empty blocks that end one.
//! let empty = [0_u8; 1024];
//! assert!(read(&empty, Limits::new())?.is_empty());
//!
//! // One cut short is refused, and says so by its kind.
//! let cut = read(&empty[..512], Limits::new()).unwrap_err();
//! assert_eq!(cut.reason(), Kind::Truncated);
//! assert_eq!(cut.kind(), "truncated");
//! assert_eq!(EntryKind::SymbolicLink.name(), "symbolic_link");
//! # Ok::<(), lunarlight_tar::Error>(())
//! ```

#![forbid(unsafe_code)]
// An archive is a stranger's bytes, and an overflow in a count of them
// panics in a debug build and wraps in a release one. A number a header or
// a record says is checked, and one too large for its type is refused; a
// place within the bytes held saturates, as none passes their length, and
// so does the total of the sizes read, which stays past any limit but the
// largest number there is.
#![deny(clippy::arithmetic_side_effects)]

mod entry;
mod error;
mod header;
mod limits;
mod machine;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod path;
mod pax;
#[cfg(feature = "problem")]
mod problem;
mod read;
mod stream;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;
mod write;

pub use entry::{Entry, EntryKind, Head, Owner, Time};
pub use error::{Error, Kind};
pub use limits::{Limits, Names, Others};
pub use read::read;
pub use stream::{Part, Unpacker};
pub use write::{Packer, write};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused archive into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
