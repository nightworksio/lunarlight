//! What a directory is listed as, and where a listing reads.

use std::fmt;

use crate::Below;

/// How the root of an implementation is written where a path is shown.
const ROOT: &str = ".";

/// Where a listing reads: the implementation's root itself, or a directory
/// below it.
///
/// A [`Below`] names at least one segment, so it cannot name the root. A
/// path read with [`Below::or_root`] is a place as it is answered:
/// `Place::from(read.as_ref())`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place<'a> {
    /// The directory the implementation is rooted at.
    Root,
    /// A directory below the root.
    Below(&'a Below),
}

impl<'a> Place<'a> {
    /// The segments from the root down to the place: none for the root.
    #[must_use]
    pub fn segments(self) -> &'a [String] {
        match self {
            Self::Root => &[],
            Self::Below(below) => below.segments(),
        }
    }

    /// The place as a path: `.` for the root.
    #[must_use]
    pub fn as_str(self) -> &'a str {
        match self {
            Self::Root => ROOT,
            Self::Below(below) => below.as_str(),
        }
    }
}

impl fmt::Display for Place<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<'a> From<&'a Below> for Place<'a> {
    fn from(below: &'a Below) -> Self {
        Self::Below(below)
    }
}

/// What [`Below::or_root`] answers, by reference: nothing is the root.
impl<'a> From<Option<&'a Below>> for Place<'a> {
    fn from(read: Option<&'a Below>) -> Self {
        read.map_or(Self::Root, Self::Below)
    }
}

/// What stands at a name in a directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum EntryKind {
    /// A plain file.
    File,
    /// A directory.
    Directory,
    /// Anything else: a symbolic link, a pipe, a socket, a device. It is
    /// named and never followed or opened, and what a caller does with the
    /// name is the caller's to decide.
    Other,
}

impl EntryKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Directory => "directory",
            Self::Other => "other",
        }
    }
}

/// One name in a listed directory, and what stands at it.
///
/// A name is one segment: it holds no `/`. It is not checked as a
/// [`Below`] is, so a caller that reads the entry makes a path of it, which
/// refuses a name no path holds.
///
/// A name that is no text is told only by an implementation that was asked
/// to, and as [`is_text`](Self::is_text) says: what is told of it then is
/// for a person to read, and no call reaches the file by it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entry {
    name: String,
    kind: EntryKind,
    text: bool,
}

impl Entry {
    /// The entry `name`, at which `kind` stands.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: EntryKind) -> Self {
        Self {
            name: name.into(),
            kind,
            text: true,
        }
    }

    /// An entry whose name is no text, at which `kind` stands: `shown` is
    /// its name with a U+FFFD for what is none, and two such names may be
    /// shown alike.
    #[must_use]
    pub fn no_text(shown: impl Into<String>, kind: EntryKind) -> Self {
        Self {
            text: false,
            ..Self::new(shown, kind)
        }
    }

    /// Whether its name is a text, and so the one it is reached by.
    #[must_use]
    pub const fn is_text(&self) -> bool {
        self.text
    }

    /// Its name in the directory, or as it is shown where that
    /// [is no text](Self::is_text).
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What stands at the name.
    #[must_use]
    pub const fn kind(&self) -> EntryKind {
        self.kind
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_the_root_or_a_directory_below_it() {
        let below = Below::new("state/sessions").unwrap();
        let place = Place::from(&below);
        assert_eq!(place, Place::Below(&below));
        assert_eq!(place.as_str(), "state/sessions");
        assert_eq!(place.segments(), ["state", "sessions"]);
        assert_eq!(place.to_string(), "state/sessions");
        assert_eq!(Place::Root.as_str(), ".");
        assert_eq!(Place::Root.to_string(), ".");
        assert_eq!(Place::Root.segments(), <[String; 0]>::default());
    }

    #[test]
    fn a_path_read_with_or_root_is_a_place_as_it_is_answered() {
        let read = Below::or_root("state", crate::Names::Any).unwrap();
        assert_eq!(Place::from(read.as_ref()).as_str(), "state");
        let root = Below::or_root(".", crate::Names::Any).unwrap();
        assert_eq!(Place::from(root.as_ref()), Place::Root);
    }

    #[test]
    fn an_entry_names_what_stands_at_it_and_sorts_by_its_name() {
        let file = Entry::new("b", EntryKind::File);
        assert_eq!((file.name(), file.kind()), ("b", EntryKind::File));
        let mut entries = [
            file.clone(),
            Entry::new("a", EntryKind::Other),
            Entry::new("c", EntryKind::Directory),
        ];
        entries.sort();
        let names: Vec<&str> = entries.iter().map(Entry::name).collect();
        assert_eq!(names, ["a", "b", "c"]);
        assert_ne!(file, Entry::new("b", EntryKind::Directory));
        assert_ne!(file, Entry::new("a", EntryKind::File));
    }

    #[test]
    fn a_name_that_is_no_text_is_told_apart_from_one_that_reads_the_same() {
        let shown = Entry::no_text("caf\u{fffd}", EntryKind::File);
        let named = Entry::new("caf\u{fffd}", EntryKind::File);
        assert_eq!((shown.name(), shown.kind()), (named.name(), named.kind()));
        assert!(named.is_text() && !shown.is_text());
        assert_ne!(shown, named);
    }

    #[test]
    fn each_kind_has_its_name() {
        for (kind, name) in [
            (EntryKind::File, "file"),
            (EntryKind::Directory, "directory"),
            (EntryKind::Other, "other"),
        ] {
            assert_eq!(kind.name(), name);
        }
    }
}
