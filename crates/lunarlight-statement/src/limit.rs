//! How much of a file a reader will take.
//!
//! A cap on an upload is a cap on the file, not on what the file expands
//! into: one line of two million cells, or sixty thousand entries, fits
//! under ten megabytes and exhausts a phone's heap. So each thing that grows
//! with the input has a limit of its own, and a file past one is refused
//! with the limit named, before the reader has built anything from it.

use std::fmt;
use std::io::Read;

use lunarlight_said::{Message, Said, Says};

use crate::error::Error;
use crate::messages;

/// The limits a reader holds a file to.
///
/// The defaults fit every statement a bank exports for one account over
/// several years. A caller with a larger file raises the one it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes a file may have. Everything a reader builds is a
    /// bounded multiple of this, because nothing in a file expands: no
    /// entity is resolved and no reference is followed.
    bytes: usize,
    /// The most bytes one line of a CSV or an MT940 file may have. A CSV row
    /// is held whole as its cells, so the longest line decides the peak.
    line: usize,
    /// The most lines an MT940 or a CODA file may have. A file of nothing
    /// but newlines is small and still has to be walked.
    lines: usize,
    /// The most bytes one MT940 field may gather over its continuation
    /// lines, or one cell of a CSV may hold. A narrative runs to a few
    /// hundred.
    field: usize,
    /// The most cells one row of a CSV may have. An empty cell is a byte of
    /// the file and a string in memory, so a row of delimiters alone is
    /// many times larger read than written; an export has a few dozen
    /// columns, and a spreadsheet holds 16,384.
    cells: usize,
    /// The most cells a CSV may have, all its rows together: a file of
    /// delimiters alone is a string for each byte, so the default, a
    /// spreadsheet's rows, holds even such a file in a few tens of
    /// megabytes.
    file_cells: usize,
    /// The most entries a file may hold. A busy account books about 2,700 a
    /// year, so the default is seven years of one.
    entries: usize,
    /// The deepest an XML document may nest. A CAMT entry is about ten
    /// elements deep.
    depth: usize,
}

/// The reader's own limits.
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

impl Limits {
    /// The reader's own limits: 16 MiB, lines of 64 KiB, 100,000 lines,
    /// fields of 16 KiB, rows of 16,384 cells and files of 1,048,576,
    /// 20,000 entries and XML 64 deep.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 16 * 1024 * 1024,
            line: 65_536,
            lines: 100_000,
            field: 16_384,
            cells: 16_384,
            file_cells: 1_048_576,
            entries: 20_000,
            depth: 64,
        }
    }

    /// The same limits, reading a file of at most `bytes` bytes.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading a line of a CSV or an MT940 file of at most
    /// `line` bytes.
    #[must_use]
    pub const fn line(mut self, line: usize) -> Self {
        self.line = line;
        self
    }

    /// The same limits, reading an MT940 or a CODA file of at most `lines`
    /// lines.
    #[must_use]
    pub const fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
        self
    }

    /// The same limits, gathering at most `field` bytes into one MT940
    /// field.
    #[must_use]
    pub const fn field(mut self, field: usize) -> Self {
        self.field = field;
        self
    }

    /// The same limits, reading a row of a CSV of at most `cells` cells.
    #[must_use]
    pub const fn cells(mut self, cells: usize) -> Self {
        self.cells = cells;
        self
    }

    /// The same limits, reading a CSV of at most `file_cells` cells.
    #[must_use]
    pub const fn file_cells(mut self, file_cells: usize) -> Self {
        self.file_cells = file_cells;
        self
    }

    /// The same limits, reading a file of at most `entries` entries.
    #[must_use]
    pub const fn entries(mut self, entries: usize) -> Self {
        self.entries = entries;
        self
    }

    /// The same limits, reading XML nested at most `depth` deep.
    #[must_use]
    pub const fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// The most bytes a file may have.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most bytes one line of a CSV or an MT940 file may have.
    #[must_use]
    pub const fn most_line(self) -> usize {
        self.line
    }

    /// The most lines an MT940 or a CODA file may have.
    #[must_use]
    pub const fn most_lines(self) -> usize {
        self.lines
    }

    /// The most bytes one MT940 field may gather over its continuation
    /// lines.
    #[must_use]
    pub const fn most_field(self) -> usize {
        self.field
    }

    /// The most cells one row of a CSV may have.
    #[must_use]
    pub const fn most_cells(self) -> usize {
        self.cells
    }

    /// The most cells a CSV may have, all its rows together.
    #[must_use]
    pub const fn most_file_cells(self) -> usize {
        self.file_cells
    }

    /// The most entries a file may hold.
    #[must_use]
    pub const fn most_entries(self) -> usize {
        self.entries
    }

    /// The deepest an XML document may nest.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }

    /// Lowers or raises the limit called `name` to `most`: `bytes`,
    /// `line`, `lines`, `field`, `cells`, `file_cells`, `entries` or
    /// `depth`, as the fields are called.
    ///
    /// This is how a caller that is handed limits by name, such as a
    /// binding to another language, sets them, so that a name there is not
    /// is refused in the same words in every language.
    ///
    /// # Errors
    ///
    /// [`NoSuchLimit`] when `name` is none of the eight, and the limits
    /// are then as they were.
    pub fn set(&mut self, name: &str, most: usize) -> Result<(), NoSuchLimit> {
        let slot = match name {
            "bytes" => &mut self.bytes,
            "line" => &mut self.line,
            "lines" => &mut self.lines,
            "field" => &mut self.field,
            "cells" => &mut self.cells,
            "file_cells" => &mut self.file_cells,
            "entries" => &mut self.entries,
            "depth" => &mut self.depth,
            _ => {
                return Err(NoSuchLimit {
                    name: name.to_owned(),
                });
            }
        };
        *slot = most;
        Ok(())
    }

    /// The limit `given` is, as a binding to another language hands one
    /// over: a whole number, or `None` where what it was handed is no whole
    /// number at all, such as a text or a fraction.
    ///
    /// A limit is a whole number of zero or more. One past what this
    /// platform counts to is no limit a file can reach, and is held as
    /// the most it counts to. Every language refuses the rest in the same
    /// words, and looks at a limit's value before its name.
    ///
    /// # Errors
    ///
    /// [`NotALimit`] when `given` is `None` or below zero.
    pub fn limit(given: Option<i64>) -> Result<usize, NotALimit> {
        let whole = given
            .and_then(|given| u64::try_from(given).ok())
            .ok_or(NotALimit(()))?;
        Ok(usize::try_from(whole).unwrap_or(usize::MAX))
    }

    /// Reads `input` to its end, and refuses it once it has given one byte
    /// more than [`most_bytes`](Self::most_bytes).
    ///
    /// This is how a file reaches a reader from a stream: no more than the
    /// limit and one byte is ever held, however much the stream has.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the stream is longer than the limit, and
    /// [`Error::Unreadable`] when it fails.
    pub fn read(&self, input: impl Read) -> Result<Vec<u8>, Error> {
        let most = u64::try_from(self.bytes)
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        let mut bytes = Vec::new();
        input
            .take(most)
            .read_to_end(&mut bytes)
            .map_err(|error| Error::Unreadable(error.kind()))?;
        self.admit(&bytes)?;
        Ok(bytes)
    }

    /// Refuses `bytes` when they are more than [`most_bytes`](Self::most_bytes). Every
    /// reader asks this first, so a slice handed over directly is held to
    /// the same limit as a stream.
    pub(crate) const fn admit(&self, bytes: &[u8]) -> Result<(), Error> {
        if bytes.len() > self.bytes {
            return Err(Error::TooLarge { limit: self.bytes });
        }
        Ok(())
    }

    /// Refuses the line numbered `line` when it is longer than
    /// [`most_line`](Self::most_line), or when the file has run past
    /// [`most_lines`](Self::most_lines).
    pub(crate) const fn admit_line(&self, line: usize, text: &str) -> Result<(), Error> {
        if line > self.lines {
            return Err(Error::TooManyLines { limit: self.lines });
        }
        if text.len() > self.line {
            return Err(Error::LineTooLong {
                line,
                limit: self.line,
            });
        }
        Ok(())
    }

    /// Refuses a file whose entries now number `count` when that is more
    /// than [`most_entries`](Self::most_entries).
    pub(crate) const fn admit_entries(&self, count: usize) -> Result<(), Error> {
        if count > self.entries {
            return Err(Error::TooManyEntries {
                limit: self.entries,
            });
        }
        Ok(())
    }
}

/// A limit was named that there is not.
///
/// It is the caller's mistake and says nothing of a file. Its message
/// quotes the name as Rust's `{:?}` writes a string, so a name with a
/// control character in it is seen for what it is, and every language
/// writes the same message for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoSuchLimit {
    name: String,
}

impl NoSuchLimit {
    /// The name of this refusal, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_such_limit"
    }

    /// The name that was given.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl NoSuchLimit {
    fn message(&self) -> Message<'_> {
        messages::unmade_no_such_limit(&self.name)
    }
}

lunarlight_said::says!(NoSuchLimit);

impl std::error::Error for NoSuchLimit {}

/// A limit was given a value that is no whole number of zero or more.
///
/// It is the caller's mistake and says nothing of a file. Its message does
/// not repeat what was given, which a binding may have been handed as
/// anything at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotALimit(());

impl NotALimit {
    /// The name of this refusal, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_a_limit"
    }
}

impl Says for NotALimit {
    fn said(&self) -> Said<'_> {
        messages::unmade_not_a_limit().into()
    }
}

impl fmt::Display for NotALimit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        messages::unmade_not_a_limit().fmt(f)
    }
}

impl std::error::Error for NotALimit {}

/// A year was given that a reader does not read in: none from
/// [`Options::EARLIEST_YEAR`] to [`Options::LATEST_YEAR`].
///
/// It is the caller's mistake and says nothing of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YearOutOfReach(());

impl YearOutOfReach {
    /// The name of this refusal, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "year_out_of_reach"
    }
}

impl Says for YearOutOfReach {
    fn said(&self) -> Said<'_> {
        messages::unmade_year_out_of_reach().into()
    }
}

impl fmt::Display for YearOutOfReach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        messages::unmade_year_out_of_reach().fmt(f)
    }
}

impl std::error::Error for YearOutOfReach {}

/// What a reader is told besides the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The limits the file is held to.
    pub limits: Limits,
    /// The year the file is read in. MT940 and CODA write a year in two
    /// digits, and it is read as the one within fifty years of this. A
    /// component reads no clock, so the caller says which year it is.
    pub year: i16,
}

impl Options {
    /// The earliest year a reader reads in.
    pub const EARLIEST_YEAR: i16 = i16::MIN;

    /// The latest year a reader reads in.
    pub const LATEST_YEAR: i16 = i16::MAX;

    /// The default limits, for a file read in `year`.
    #[must_use]
    pub fn in_year(year: i16) -> Self {
        Self {
            limits: Limits::default(),
            year,
        }
    }

    /// The default limits, for a file read in `year` as a binding to
    /// another language hands it over: a whole number, or `None` where what
    /// it was handed is no whole number at all.
    ///
    /// This is how such a caller takes a year, so that one a reader does not
    /// read in is refused in the same words in every language. A year is
    /// looked at before the limits and the format.
    ///
    /// # Errors
    ///
    /// [`YearOutOfReach`] when `year` is `None` or outside what a reader
    /// reads in.
    pub fn in_given_year(year: Option<i64>) -> Result<Self, YearOutOfReach> {
        year.and_then(|year| i16::try_from(year).ok())
            .map(Self::in_year)
            .ok_or(YearOutOfReach(()))
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    struct Broken;

    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::ConnectionReset))
        }
    }

    fn small() -> Limits {
        Limits::new().bytes(4)
    }

    fn tight() -> Limits {
        Limits::new().line(3).lines(2).entries(1)
    }

    #[test]
    fn the_defaults_fit_years_of_one_account() {
        let limits = Limits::default();
        assert_eq!(limits, Limits::new());
        assert_eq!(limits.most_bytes(), 16_777_216);
        assert_eq!(limits.most_line(), 65_536);
        assert_eq!(limits.most_lines(), 100_000);
        assert_eq!(limits.most_field(), 16_384);
        assert_eq!(limits.most_cells(), 16_384);
        assert_eq!(limits.most_file_cells(), 1_048_576);
        assert_eq!(limits.most_entries(), 20_000);
        assert_eq!(limits.most_depth(), 64);
        assert_eq!(Options::in_year(2026), Options { limits, year: 2026 });
    }

    #[test]
    fn each_limit_is_set_by_a_method_named_after_it_and_answered_by_its_most() {
        let set = Limits::new()
            .bytes(1)
            .line(2)
            .lines(3)
            .field(4)
            .entries(5)
            .depth(6)
            .cells(7)
            .file_cells(8);
        assert_eq!(
            [
                set.most_bytes(),
                set.most_line(),
                set.most_lines(),
                set.most_field(),
                set.most_entries(),
                set.most_depth(),
                set.most_cells(),
                set.most_file_cells()
            ],
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
    }

    #[test]
    fn a_limit_is_set_by_its_name_and_a_name_there_is_not_is_refused_quoted() {
        let mut limits = Limits::default();
        for (at, name) in [
            "bytes",
            "line",
            "lines",
            "field",
            "entries",
            "depth",
            "cells",
            "file_cells",
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(limits.set(name, at), Ok(()));
        }
        let expected = Limits::new()
            .bytes(0)
            .line(1)
            .lines(2)
            .field(3)
            .entries(4)
            .depth(5)
            .cells(6)
            .file_cells(7);
        assert_eq!(limits, expected);
        for (name, said) in [
            ("pages", r#"there is no limit "pages""#),
            ("Bytes", r#"there is no limit "Bytes""#),
            ("line\u{7}", r#"there is no limit "line\u{7}""#),
            ("\"de\\pth\"\n", r#"there is no limit "\"de\\pth\"\n""#),
            ("", r#"there is no limit """#),
        ] {
            let refused = limits.set(name, 9).unwrap_err();
            assert_eq!(refused.kind(), "no_such_limit");
            assert_eq!(refused.name(), name);
            assert_eq!(refused.to_string(), said);
        }
        assert_eq!(limits, expected, "a refused name changes nothing");
    }

    #[test]
    fn a_limit_is_a_whole_number_of_zero_or_more_and_one_too_large_to_count_is_the_most() {
        assert_eq!(Limits::limit(Some(0)), Ok(0));
        assert_eq!(Limits::limit(Some(64)), Ok(64));
        let most = usize::try_from(i64::MAX).unwrap_or(usize::MAX);
        assert_eq!(Limits::limit(Some(i64::MAX)), Ok(most));
        for refused in [None, Some(-1), Some(i64::MIN)] {
            let refused = Limits::limit(refused).unwrap_err();
            assert_eq!(refused.kind(), "not_a_limit");
            assert_eq!(
                refused.to_string(),
                "a limit is a whole number of zero or more"
            );
        }
    }

    #[test]
    fn a_year_is_taken_within_what_a_reader_reads_and_refused_outside_it() {
        for year in [Options::EARLIEST_YEAR, 0, 2026, Options::LATEST_YEAR] {
            assert_eq!(
                Options::in_given_year(Some(i64::from(year))),
                Ok(Options::in_year(year))
            );
        }
        assert_eq!(Options::EARLIEST_YEAR, -32_768);
        assert_eq!(Options::LATEST_YEAR, 32_767);
        for refused in [None, Some(-32_769), Some(32_768), Some(i64::MAX)] {
            let refused = Options::in_given_year(refused).unwrap_err();
            assert_eq!(refused.kind(), "year_out_of_reach");
            assert_eq!(
                refused.to_string(),
                "the year is outside what a reader reads"
            );
        }
    }

    #[test]
    fn a_stream_is_read_up_to_the_limit_and_refused_one_byte_past_it() {
        assert_eq!(small().read(&b"abcd"[..]), Ok(b"abcd".to_vec()));
        assert_eq!(small().read(&b""[..]), Ok(Vec::new()));
        assert_eq!(
            small().read(&b"abcde"[..]),
            Err(Error::TooLarge { limit: 4 })
        );
        assert_eq!(
            small().read(io::repeat(0)),
            Err(Error::TooLarge { limit: 4 })
        );
    }

    #[test]
    fn a_limit_no_stream_can_reach_refuses_nothing() {
        let unbounded = Limits::new().bytes(usize::MAX);
        assert_eq!(unbounded.read(&b"abcde"[..]), Ok(b"abcde".to_vec()));
    }

    #[test]
    fn a_stream_that_fails_is_unreadable_and_says_how() {
        assert_eq!(
            small().read(Broken),
            Err(Error::Unreadable(io::ErrorKind::ConnectionReset))
        );
    }

    #[test]
    fn a_slice_is_held_to_the_same_limit_as_a_stream() {
        assert_eq!(small().admit(b"abcd"), Ok(()));
        assert_eq!(small().admit(b"abcde"), Err(Error::TooLarge { limit: 4 }));
    }

    #[test]
    fn a_line_is_refused_past_its_length_or_its_number() {
        assert_eq!(tight().admit_line(2, "abc"), Ok(()));
        assert_eq!(
            tight().admit_line(2, "abcd"),
            Err(Error::LineTooLong { line: 2, limit: 3 })
        );
        assert_eq!(
            tight().admit_line(3, "a"),
            Err(Error::TooManyLines { limit: 2 })
        );
    }

    #[test]
    fn entries_are_refused_past_their_count() {
        assert_eq!(tight().admit_entries(1), Ok(()));
        assert_eq!(
            tight().admit_entries(2),
            Err(Error::TooManyEntries { limit: 1 })
        );
    }
}
