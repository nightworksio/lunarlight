//! A path read from a directory, checked to name a file below it.

use std::fmt;
use std::str::FromStr;

use crate::Error;

/// The most bytes a segment of a portable path holds: the longest name the
/// common file systems take.
pub const MOST_SEGMENT_BYTES: usize = 255;

/// What parts the segments of a path.
const SLASH: char = '/';

/// The characters no portable name holds: what Windows refuses in a name,
/// beside the separators, which never reach a segment.
const UNPORTABLE: &[u8] = b"<>:\"|?*";

/// The names Windows gives to devices, which it opens in place of a file of
/// that name in any directory, whatever follows the first `.`.
const DEVICES: &[&str] = &["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

/// The devices Windows numbers, each from 0 to 9: `COM1`, `LPT0`.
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
    /// A name every file system takes, so the file can be copied, checked
    /// in and unpacked on another platform as it is: printable ASCII, none
    /// of `<>:"|?*`, not ending in `.` or a space, at most
    /// [`MOST_SEGMENT_BYTES`], and not a name Windows gives a device
    /// (`CON`, `NUL.txt`, `com1`).
    Portable,
}

/// A path that names a file below a directory, checked as it is made.
///
/// It is relative, parted by `/`, and climbs through no `..`, as
/// `lunarlight_glob::stays_below` says: `a/../b` is refused rather than
/// worked out, since what `a` is, a link among them, is the file system's
/// to say. Its empty and `.` segments stay where they are and are passed
/// over, so `./a//b/` is `a/b`. At least one segment is left, and none holds
/// a NUL. Read with [`Names::Portable`], every segment is also a name every
/// file system takes.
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

    /// `path`, its segments read as `names` says.
    ///
    /// # Errors
    ///
    /// The first of [`Error::Leaves`], [`Error::Empty`], [`Error::Nul`] and
    /// [`Error::Unportable`] that `path` breaks, in that order, and of the
    /// last two the one at the first segment that breaks either.
    pub fn with(path: &str, names: Names) -> Result<Self, Error> {
        lunarlight_glob::stays_below(path)?;
        let segments: Vec<String> = path
            .split(SLASH)
            .filter(|segment| !segment.is_empty() && *segment != ".")
            .map(str::to_owned)
            .collect();
        if segments.is_empty() {
            return Err(Error::Empty);
        }
        for (at, segment) in segments.iter().enumerate() {
            if segment.contains('\0') {
                return Err(Error::Nul { at });
            }
            if names == Names::Portable && !portable(segment) {
                return Err(Error::Unportable { at });
            }
        }
        Ok(Self {
            written: segments.join("/"),
            segments,
        })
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
/// [`Names::Portable`] says.
fn portable(segment: &str) -> bool {
    segment.len() <= MOST_SEGMENT_BYTES
        && !segment.ends_with(['.', ' '])
        && segment
            .bytes()
            .all(|byte| (0x20..0x7f).contains(&byte) && !UNPORTABLE.contains(&byte))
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
        stem.len() == prefix.len().saturating_add(1)
            && stem
                .get(..prefix.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
            && stem
                .bytes()
                .last()
                .is_some_and(|last| last.is_ascii_digit())
    };
    DEVICES.iter().any(named) || NUMBERED.iter().any(numbered)
}

#[cfg(test)]
mod tests;
