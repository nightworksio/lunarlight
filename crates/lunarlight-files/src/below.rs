//! A path read from a directory, checked to name a file below it.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use crate::Error;

/// The most bytes a segment of a portable path holds: the longest name the
/// common file systems take.
pub const MOST_SEGMENT_BYTES: usize = 255;

/// What parts the segments of a path.
const SLASH: char = '/';

/// What parts them as well, where a path is read as Windows reads one.
const BACKSLASH: char = '\\';

/// The characters no portable name holds: what Windows refuses in a name,
/// beside the separators, which never reach a segment.
const UNPORTABLE: &[u8] = b"<>:\"|?*";

/// The names Windows gives to devices, which it opens in place of a file of
/// that name in any directory, whatever follows the first `.`.
const DEVICES: &[&str] = &["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

/// The devices Windows numbers, each from 0 to 9, and from `¹` to `³`,
/// which it reads as numbers too: `COM1`, `LPT0`, `COM²`.
const NUMBERED: &[&str] = &["COM", "LPT"];

/// How strictly a segment of a path is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Names {
    /// Any name a Unix file system takes: every segment but one holding a
    /// NUL. For a path the program reads back on the machine it wrote it
    /// on.
    #[default]
    Any,
    /// A name every platform takes as a file's, in any script: for a
    /// name a stranger chose, such as one in an archive or an upload,
    /// that is made on whatever platform the program runs on.
    ///
    /// It is a name Windows takes, held so on every platform: none of
    /// `<>:"|?*`, so no drive and no stream, no control character, not
    /// ending in `.` or a space, and not a name Windows gives a device
    /// (`CON`, `NUL.txt`, `com1`). It is at most [`MOST_SEGMENT_BYTES`].
    /// And it holds none of the characters a name is not seen by: the
    /// controls from U+007F to U+009F, the two that end a line, U+2028
    /// and U+2029, and the nine that turn the direction of what follows
    /// them, U+202A to U+202E and U+2066 to U+2069, by which `gpj.exe`
    /// is shown as `exe.jpg`.
    ///
    /// Every other character is taken as it is, and nothing is folded: a
    /// letter that looks like `:` or like the letters of `CON`, such as
    /// U+FF1A, is no `:` and no device to Windows either, and two names
    /// that differ by case, or by how an accent is written, are two
    /// names here. Whether they are one file is the disk's to say.
    Everywhere,
    /// A name every file system takes, so the file can be copied, checked
    /// in and unpacked on another platform as it is: printable ASCII, none
    /// of `<>:"|?*`, not ending in `.` or a space, at most
    /// [`MOST_SEGMENT_BYTES`], and not a name Windows gives a device
    /// (`CON`, `NUL.txt`, `com1`).
    Portable,
}

/// What parts the segments of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Separators {
    /// `/` alone, on every platform, so a path is read the same wherever
    /// it is read, and a `\` is refused rather than read as part of a
    /// name on one platform and as a separator on another.
    #[default]
    Slash,
    /// `/` and `\`, as Windows reads a path: for a path written on
    /// Windows, such as `templates\body.md`. A path read so is one Windows
    /// opens, so each segment is also a name Windows takes as a file's: no
    /// device, such as `CON`, no character Windows refuses in a name, `:`
    /// among them, and none ending in `.` or a space, which Windows drops,
    /// so `.. ` would climb as `..` does. A drive, `C:`, and a path that
    /// starts with `\`, a UNC or a device path such as `\\?\C:\`, start
    /// at a root, and are refused as any such path is.
    Both,
}

impl Separators {
    /// The separators of the platform the program runs on: [`Both`](Self::Both)
    /// on Windows and [`Slash`](Self::Slash) on every other. A path written
    /// by the program's user, such as one a config names, is read with it;
    /// a path that is stored or sent elsewhere is read with `Slash`, so it
    /// means one file wherever it is read.
    pub const PLATFORM: Self = if cfg!(windows) {
        Self::Both
    } else {
        Self::Slash
    };
}

/// How a path is read: how strictly its segments, by [`Names`], and what
/// parts them, by [`Separators`]. [`Names::Any`] and [`Separators::Slash`]
/// unless it says otherwise; a [`Names`] alone is a reading with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Reading {
    names: Names,
    separators: Separators,
}

impl Reading {
    /// Any name a Unix file system takes, parted by `/` alone.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            names: Names::Any,
            separators: Separators::Slash,
        }
    }

    /// The same reading, its segments read as `names` says.
    #[must_use]
    pub const fn names(self, names: Names) -> Self {
        Self { names, ..self }
    }

    /// The same reading, its segments parted by `separators`.
    #[must_use]
    pub const fn separators(self, separators: Separators) -> Self {
        Self { separators, ..self }
    }
}

impl From<Names> for Reading {
    fn from(names: Names) -> Self {
        Self::new().names(names)
    }
}

impl From<Separators> for Reading {
    fn from(separators: Separators) -> Self {
        Self::new().separators(separators)
    }
}

/// A path that names a file below a directory, checked as it is made.
///
/// It is relative, parted by `/`, and climbs through no `..`, as
/// `lunarlight_glob::stays_below` says: `a/../b` is refused rather than
/// worked out, since what `a` is, a link among them, is the file system's
/// to say. Its empty and `.` segments stay where they are and are passed
/// over, so `./a//b/` is `a/b`. The path that is left is held to that rule
/// as well as the one that was written: `./C:x` is `C:x` without its `.`, a
/// place on a drive that the written path only hid, and leaves. So a
/// `Below` read again from what it is written as is itself. At least one
/// segment is left, and none holds a NUL. Read with [`Names::Portable`], every segment is also a name every
/// file system takes. Read with [`Separators::Both`], a `\` parts it too,
/// and every segment is a name Windows takes; it is kept parted by `/`.
///
/// A path that names the directory itself, `.`, is no file, and is read
/// with [`Below::or_root`] where the directory is meant as well.
///
/// What it does not say is what the file system holds at each segment: a
/// link may stand at any of them. That is the implementation's to refuse
/// as it walks, one segment at a time.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Below {
    written: String,
    segments: Vec<String>,
}

impl Below {
    /// `path`, read with [`Names::Any`].
    ///
    /// # Errors
    ///
    /// Where `path` leaves its directory, names nothing below it, or a
    /// segment holds a NUL, as [`Error`] says.
    pub fn new(path: &str) -> Result<Self, Error> {
        Self::with(path, Names::Any)
    }

    /// `path`, read as `reading` says: a [`Names`], a [`Separators`] or a
    /// [`Reading`] of both.
    ///
    /// # Errors
    ///
    /// The first of [`Error::Leaves`], [`Error::Empty`], [`Error::Nul`] and
    /// [`Error::Unportable`] that `path` breaks, in that order, and of the
    /// last two the one at the first segment that breaks either. A path
    /// that leaves only once its empty and `.` segments are passed over
    /// leaves, before any segment is looked at.
    pub fn with(path: &str, reading: impl Into<Reading>) -> Result<Self, Error> {
        let reading = reading.into();
        let windows = reading.separators == Separators::Both;
        // A `\` read as a separator is one, so each check below, the root
        // and `..` among them, sees it as `/`.
        let path = if windows {
            Cow::Owned(path.replace(BACKSLASH, "/"))
        } else {
            Cow::Borrowed(path)
        };
        lunarlight_glob::stays_below(&path)?;
        let segments: Vec<String> = path
            .split(SLASH)
            .filter(|segment| !segment.is_empty() && *segment != ".")
            .map(str::to_owned)
            .collect();
        // What is kept is held to the rule too: a drive that stood behind
        // a `.` stands first once the `.` is passed over.
        let written = segments.join("/");
        lunarlight_glob::stays_below(&written)?;
        if segments.is_empty() {
            return Err(Error::Empty);
        }
        for (at, segment) in segments.iter().enumerate() {
            if segment.contains('\0') {
                return Err(Error::Nul { at });
            }
            let taken = match reading.names {
                Names::Portable => portable(segment),
                Names::Everywhere => everywhere(segment),
                Names::Any => !windows || named_by_windows(segment),
            };
            if !taken {
                return Err(Error::Unportable { at });
            }
        }
        Ok(Self { written, segments })
    }

    /// `path`, read as [`with`](Self::with) reads it, where it may name the
    /// directory itself as well as a file below it: `.`, `./` or `.\`,
    /// which is `None`. An empty `path` names nothing, not the directory.
    ///
    /// The directory itself is no [`Below`], so it is never handed to a
    /// [`Files`](crate::Files) to read, write or remove: a caller that
    /// meant a file there says so.
    ///
    /// # Errors
    ///
    /// As [`with`](Self::with), and [`Error::Empty`] for an empty `path`
    /// alone.
    pub fn or_root(path: &str, reading: impl Into<Reading>) -> Result<Option<Self>, Error> {
        match Self::with(path, reading) {
            Err(Error::Empty) if !path.is_empty() => Ok(None),
            read => read.map(Some),
        }
    }

    /// Its segments, from the directory down: never empty, and none of them
    /// empty, `.` or `..`.
    #[must_use]
    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    /// The segments of the directories above the file, from the directory
    /// down: every segment but the last.
    #[must_use]
    pub fn parents(&self) -> &[String] {
        self.segments
            .split_last()
            .map_or(&[], |(_, parents)| parents)
    }

    /// The file's own name: its last segment.
    #[must_use]
    pub fn name(&self) -> &str {
        self.segments.last().map_or("", String::as_str)
    }

    /// The path as it is kept: its segments joined by `/`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }
}

impl fmt::Display for Below {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

impl FromStr for Below {
    type Err = Error;

    /// The path `text`, read with [`Names::Any`].
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

/// Whether `segment` is a name every file system takes, as
/// [`Names::Portable`] says: one Windows takes, of printable ASCII, and no
/// longer than the longest name.
fn portable(segment: &str) -> bool {
    segment.len() <= MOST_SEGMENT_BYTES
        && segment.bytes().all(|byte| (0x20..0x7f).contains(&byte))
        && named_by_windows(segment)
}

/// [`Names::Everywhere`] says: one Windows takes, no longer than the
/// longest name, and all of it seen where it is shown.
fn everywhere(segment: &str) -> bool {
    segment.len() <= MOST_SEGMENT_BYTES && named_by_windows(segment) && !segment.chars().any(unseen)
}

/// Whether a name is not seen by `character` where it is shown: a
/// control above ASCII's own, which [`named_by_windows`] refuses, one
/// that ends a line, or one that turns the direction of what follows it.
///
/// The marks that join or part letters, U+200C and U+200D, and those
/// that say a direction without turning one, U+200E, U+200F and U+061C,
/// are part of how some languages and some emoji are written, and are
/// taken.
const fn unseen(character: char) -> bool {
    matches!(
        character,
        '\u{7f}'..='\u{9f}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
    )
}

/// Whether Windows takes `segment` as the name of a file: it holds no
/// control character and none of `<>:"|?*`, does not end in `.` or a space,
/// which Windows drops, and is not a device's name.
fn named_by_windows(segment: &str) -> bool {
    !segment.ends_with(['.', ' '])
        && segment
            .bytes()
            .all(|byte| byte >= 0x20 && !UNPORTABLE.contains(&byte))
        && !device(segment)
}

/// Whether Windows opens a device in place of a file named `segment`: its
/// part before the first `.`, without the spaces that end it, is a device's
/// name in any case.
fn device(segment: &str) -> bool {
    let stem = segment
        .split_once('.')
        .map_or(segment, |(stem, _)| stem)
        .trim_end_matches(' ');
    let named = |name: &&str| stem.eq_ignore_ascii_case(name);
    let numbered = |prefix: &&str| {
        stem.get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
            && stem.get(prefix.len()..).is_some_and(|number| {
                let mut chars = number.chars();
                matches!(
                    (chars.next(), chars.next()),
                    (Some('0'..='9' | '¹' | '²' | '³'), None)
                )
            })
    };
    DEVICES.iter().any(named) || NUMBERED.iter().any(numbered)
}

#[cfg(test)]
mod tests;
