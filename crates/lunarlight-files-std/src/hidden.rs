//! The hidden name a file is written under until it is at its place, which
//! says whose it is.

use std::sync::atomic::{AtomicU64, Ordering};

use lunarlight_files::{Below, FilesError, FilesErrorKind, MOST_SEGMENT_BYTES, Place};

use crate::{Directory, failed};

/// What ends the hidden name of a file being written.
const WRITING: &str = ".writing";

/// The writer of a directory that was not told of one: no name one is given,
/// so nobody's files are taken for another's.
const NOBODY: &str = "_";

/// The most bytes a writer's name has, so that the names of its files have
/// room for the file's own.
const MOST_WRITER_BYTES: usize = 32;

/// Tells the files one process writes apart, so two writes of one file at
/// once never share a hidden name.
static WRITES: AtomicU64 = AtomicU64::new(0);

/// Whether `name` is one a writer is given.
fn is_writer(name: &str) -> bool {
    let byte = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    (1..=MOST_WRITER_BYTES).contains(&name.len()) && name.bytes().all(byte)
}

/// Whose hidden file `name` is, `.<name>.<writer>.<process>.<count>.writing`;
/// nobody's where it is no such name.
pub(crate) fn writer_of(name: &str) -> Option<&str> {
    let number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let inner = name.strip_prefix('.')?.strip_suffix(WRITING)?;
    let (rest, count) = inner.rsplit_once('.')?;
    let (rest, process) = rest.rsplit_once('.')?;
    let (own, writer) = rest.rsplit_once('.')?;
    let written = number(count) && number(process) && !own.is_empty();
    (written && (writer == NOBODY || is_writer(writer))).then_some(writer)
}

/// Nothing, where no name on `path` is one a file being written may have: a
/// file put at such a name would be taken for one, and a directory of one
/// would be swept with all it holds.
///
/// It is read in either case, as `.WRITING` is `.writing` on a disk that tells
/// no case apart: a file put there would take the place of one being written,
/// and land as it.
pub(crate) fn unhidden(path: &Below) -> Result<(), FilesError> {
    let hidden = |name: &String| writer_of(&name.to_ascii_lowercase()).is_some();
    if path.segments().iter().any(hidden) {
        return Err(failed(
            FilesErrorKind::Refused,
            path,
            "a name on it is one a file is given while it is written",
        ));
    }
    Ok(())
}

/// The characters of `name` that `most` bytes hold.
fn cut(name: &str, most: usize) -> &str {
    let ends = name
        .char_indices()
        .map(|(at, one)| at.saturating_add(one.len_utf8()));
    let end = ends.take_while(|end| *end <= most).last();
    name.get(..end.unwrap_or_default()).unwrap_or_default()
}

impl Directory {
    /// The same, its hidden files saying that `writer` wrote them, and a sweep
    /// taking away those that say so and no other: the program's name, which no
    /// other program that writes below the directory has.
    ///
    /// Each process of the program says the same, so that one sweeps what
    /// another left when it died.
    ///
    /// # Errors
    ///
    /// [`FilesErrorKind::Refused`] where `writer` is not 1 to 32 lower-case
    /// ASCII letters, digits and `-`.
    pub fn writing_as(mut self, writer: &str) -> Result<Self, FilesError> {
        if !is_writer(writer) {
            return Err(FilesError::at(
                FilesErrorKind::Refused,
                Place::Root,
                "a writer is named by 1 to 32 lower-case letters, digits and `-`",
            ));
        }
        self.writer = Some(writer.to_owned());
        Ok(self)
    }

    /// The same, a sweep taking away every old hidden file, whichever program
    /// wrote it through this crate: for a directory that is this program's and
    /// nobody else's.
    #[must_use]
    pub fn sweeping_every_writer(mut self) -> Self {
        self.every = true;
        self
    }

    /// A hidden name for a file written beside `name`, unused by any other
    /// write of this process: it starts with `.`, so a listing that passes over
    /// hidden names passes over it, and it lies in the same directory, so the
    /// rename stays on one file system.
    ///
    /// It is no longer than a file system takes, so a file whose own name is as
    /// long as one takes is written all the same.
    pub(crate) fn staging(&self, name: &str) -> String {
        let write = WRITES.fetch_add(1, Ordering::Relaxed);
        let writer = self.writer.as_deref().unwrap_or(NOBODY);
        let process = std::process::id();
        let rest = format!(".{writer}.{process}.{write}{WRITING}");
        let room = MOST_SEGMENT_BYTES
            .saturating_sub(rest.len())
            .saturating_sub(1);
        format!(".{}{rest}", cut(name, room))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{below, names, scratch};
    use lunarlight_files::Kept;

    #[test]
    fn a_hidden_name_says_whose_it_is_and_no_other_name_does() {
        for (hidden, writer) in [
            (".a._.1.2.writing", "_"),
            (".a.txt.notes.10.0.writing", "notes"),
            ("..x.a-1.1.2.writing", "a-1"),
        ] {
            assert_eq!(writer_of(hidden), Some(writer), "{hidden}");
        }
        for named in [
            "a._.1.2.writing",
            ".a._.1.2.written",
            ".a._.1.writing",
            "._.1.2.writing",
            ".._.1.2.writing",
            ".a._.b.2.writing",
            ".a._.1.b.writing",
            ".a._..2.writing",
            ".a._.1..writing",
            ".a..1.2.writing",
            ".a.1.2.writing",
            ".a.Notes.1.2.writing",
            ".a.b_c.1.2.writing",
            ".writing",
        ] {
            assert_eq!(writer_of(named), None, "{named}");
        }
    }

    #[test]
    fn each_write_has_a_hidden_name_of_its_own_beside_the_file() {
        let files = Directory::new("/srv/state");
        let (one, other) = (files.staging("kept.json"), files.staging("kept.json"));
        assert!(one.starts_with(".kept.json._."), "{one}");
        assert_eq!(writer_of(&one), Some("_"));
        assert_ne!(one, other);
        let named = files.writing_as("notes").unwrap().staging("kept.json");
        assert_eq!(writer_of(&named), Some("notes"));
    }

    #[test]
    fn a_writer_is_named_in_few_letters() {
        let named = |writer: &str| Directory::new("/srv/state").writing_as(writer);
        for writer in ["a", "notes-2", "a".repeat(32).as_str()] {
            assert!(named(writer).is_ok(), "{writer}");
        }
        for writer in [
            "",
            "_",
            "Notes",
            "a.b",
            "a/b",
            "\u{e9}",
            "a".repeat(33).as_str(),
        ] {
            let refused = named(writer).unwrap_err();
            assert_eq!(refused.reason(), FilesErrorKind::Refused, "{writer}");
        }
    }

    #[test]
    fn a_name_is_cut_between_characters() {
        for (most, held) in [(0, ""), (1, "a"), (2, "a"), (3, "a\u{e9}"), (9, "a\u{e9}b")] {
            assert_eq!(cut("a\u{e9}b", most), held, "{most}");
        }
    }

    #[test]
    fn a_file_whose_name_is_as_long_as_one_may_be_is_written() {
        let made = scratch("long-name");
        let files = Directory::new(made.path()).writing_as("notes").unwrap();
        let long = "a".repeat(MOST_SEGMENT_BYTES);
        assert_eq!(files.staging(&long).len(), MOST_SEGMENT_BYTES);
        let at = below(&long);
        files.write_blocking(&at, b"kept", Kept::PRIVATE).unwrap();
        assert_eq!(names(made.path()), [long]);
    }

    #[test]
    fn no_file_is_put_at_a_name_a_sweep_takes_away() {
        let made = scratch("hidden-name");
        let files = Directory::new(made.path());
        let (kept, hidden) = (below("a"), below(".a.notes.1.2.writing"));
        files.write_blocking(&kept, b"", Kept::PRIVATE).unwrap();
        let shouted = below(".A.Notes.1.2.WRITING");
        let refused = files.write_blocking(&shouted, b"", Kept::PRIVATE);
        assert_eq!(refused.unwrap_err().reason(), FilesErrorKind::Refused);
        let refused = [
            files.write_blocking(&hidden, b"", Kept::PRIVATE).err(),
            files.create_blocking(&hidden, b"", Kept::PRIVATE).err(),
            files.create_open(&hidden, Kept::PRIVATE).err(),
            files.overwrite_blocking(&hidden, b"").err(),
            files.stage_blocking(&hidden, Kept::PRIVATE).err(),
            files.rename_blocking(&kept, &hidden, Kept::PRIVATE).err(),
            files.make_directory_blocking(&hidden, Kept::PRIVATE).err(),
        ];
        for refused in refused {
            let refused = refused.unwrap();
            assert_eq!(refused.reason(), FilesErrorKind::Refused);
            assert_eq!(refused.path(), hidden.as_str());
        }
        // Nor in a directory of one.
        let inside = below(".a.notes.1.2.writing/b");
        let refused = files.write_blocking(&inside, b"", Kept::PRIVATE);
        assert_eq!(refused.unwrap_err().reason(), FilesErrorKind::Refused);
        assert_eq!(names(made.path()), ["a"]);
    }
}
