//! How much of a file a reader will take.
//!
//! A cap on an upload is a cap on the file, not on what the file expands
//! into: one line of two million cells, or sixty thousand entries, fits
//! under ten megabytes and exhausts a phone's heap. So each thing that grows
//! with the input has a ceiling of its own, and a file past one is refused
//! with the ceiling named, before the reader has built anything from it.

use std::fmt;
use std::io::Read;

use crate::error::Error;

/// The ceilings a reader holds a file to.
///
/// The defaults fit every statement a bank exports for one account over
/// several years. A caller with a larger file raises the one it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ceilings {
    /// The most bytes a file may have. Everything a reader builds is a
    /// bounded multiple of this, because nothing in a file expands: no
    /// entity is resolved and no reference is followed.
    pub bytes: usize,
    /// The most bytes one line of a CSV or an MT940 file may have. A CSV row
    /// is held whole as its cells, so the longest line decides the peak.
    pub line: usize,
    /// The most lines an MT940 or a CODA file may have. A file of nothing
    /// but newlines is small and still has to be walked.
    pub lines: usize,
    /// The most bytes one MT940 field may gather over its continuation
    /// lines. A narrative runs to a few hundred.
    pub field: usize,
    /// The most entries a file may hold. A busy account books about 2,700 a
    /// year, so the default is seven years of one.
    pub entries: usize,
    /// The deepest an XML document may nest. A CAMT entry is about ten
    /// elements deep.
    pub depth: usize,
}

impl Default for Ceilings {
    fn default() -> Self {
        Self {
            bytes: 16 * 1024 * 1024,
            line: 65_536,
            lines: 100_000,
            field: 16_384,
            entries: 20_000,
            depth: 64,
        }
    }
}

impl Ceilings {
    /// Lowers or raises the ceiling called `name` to `limit`: `bytes`,
    /// `line`, `lines`, `field`, `entries` or `depth`, as the fields are
    /// called.
    ///
    /// This is how a caller that is handed ceilings by name, such as a
    /// binding to another language, sets them, so that a name there is not
    /// is refused in the same words in every language.
    ///
    /// # Errors
    ///
    /// [`NoSuchCeiling`] when `name` is none of the six, and the ceilings
    /// are then as they were.
    pub fn set(&mut self, name: &str, limit: usize) -> Result<(), NoSuchCeiling> {
        let ceiling = match name {
            "bytes" => &mut self.bytes,
            "line" => &mut self.line,
            "lines" => &mut self.lines,
            "field" => &mut self.field,
            "entries" => &mut self.entries,
            "depth" => &mut self.depth,
            _ => {
                return Err(NoSuchCeiling {
                    name: name.to_owned(),
                });
            }
        };
        *ceiling = limit;
        Ok(())
    }

    /// The limit `given` is, as a binding to another language hands one
    /// over: a whole number, or `None` where what it was handed is no whole
    /// number at all, such as a text or a fraction.
    ///
    /// A ceiling is a whole number of zero or more. One past what this
    /// platform counts to is no ceiling a file can reach, and is held as
    /// the most it counts to. Every language refuses the rest in the same
    /// words, and looks at a ceiling's limit before its name.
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
    /// more than [`bytes`](Self::bytes).
    ///
    /// This is how a file reaches a reader from a stream: no more than the
    /// ceiling and one byte is ever held, however much the stream has.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the stream is longer than the ceiling, and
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

    /// Refuses `bytes` when they are more than [`bytes`](Self::bytes). Every
    /// reader asks this first, so a slice handed over directly is held to
    /// the same ceiling as a stream.
    pub(crate) const fn admit(&self, bytes: &[u8]) -> Result<(), Error> {
        if bytes.len() > self.bytes {
            return Err(Error::TooLarge { limit: self.bytes });
        }
        Ok(())
    }

    /// Refuses the line numbered `line` when it is longer than
    /// [`line`](Self::line), or when the file has run past
    /// [`lines`](Self::lines).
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
    /// than [`entries`](Self::entries).
    pub(crate) const fn admit_entries(&self, count: usize) -> Result<(), Error> {
        if count > self.entries {
            return Err(Error::TooManyEntries {
                limit: self.entries,
            });
        }
        Ok(())
    }
}

/// A ceiling was named that there is not.
///
/// It is the caller's mistake and says nothing of a file. Its message
/// quotes the name as Rust's `{:?}` writes a string, so a name with a
/// control character in it is seen for what it is, and every language
/// writes the same message for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoSuchCeiling {
    name: String,
}

impl NoSuchCeiling {
    /// The name of this refusal, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_such_ceiling"
    }

    /// The name that was given.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for NoSuchCeiling {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "there is no ceiling {:?}", self.name)
    }
}

impl std::error::Error for NoSuchCeiling {}

/// A ceiling was given a limit that is no whole number of zero or more.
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

impl fmt::Display for NotALimit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a ceiling is a whole number of zero or more")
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

impl fmt::Display for YearOutOfReach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the year is outside what a reader reads")
    }
}

impl std::error::Error for YearOutOfReach {}

/// What a reader is told besides the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The ceilings the file is held to.
    pub ceilings: Ceilings,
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

    /// The default ceilings, for a file read in `year`.
    #[must_use]
    pub fn in_year(year: i16) -> Self {
        Self {
            ceilings: Ceilings::default(),
            year,
        }
    }

    /// The default ceilings, for a file read in `year` as a binding to
    /// another language hands it over: a whole number, or `None` where what
    /// it was handed is no whole number at all.
    ///
    /// This is how such a caller takes a year, so that one a reader does not
    /// read in is refused in the same words in every language. A year is
    /// looked at before the ceilings and the format.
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

    fn small() -> Ceilings {
        Ceilings {
            bytes: 4,
            ..Ceilings::default()
        }
    }

    fn tight() -> Ceilings {
        Ceilings {
            line: 3,
            lines: 2,
            entries: 1,
            ..Ceilings::default()
        }
    }

    #[test]
    fn the_defaults_fit_years_of_one_account() {
        let ceilings = Ceilings::default();
        assert_eq!(ceilings.bytes, 16_777_216);
        assert_eq!(ceilings.line, 65_536);
        assert_eq!(ceilings.lines, 100_000);
        assert_eq!(ceilings.field, 16_384);
        assert_eq!(ceilings.entries, 20_000);
        assert_eq!(ceilings.depth, 64);
        assert_eq!(
            Options::in_year(2026),
            Options {
                ceilings,
                year: 2026
            }
        );
    }

    #[test]
    fn a_ceiling_is_set_by_its_name_and_a_name_there_is_not_is_refused_quoted() {
        let mut ceilings = Ceilings::default();
        for (at, name) in ["bytes", "line", "lines", "field", "entries", "depth"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(ceilings.set(name, at), Ok(()));
        }
        let expected = Ceilings {
            bytes: 0,
            line: 1,
            lines: 2,
            field: 3,
            entries: 4,
            depth: 5,
        };
        assert_eq!(ceilings, expected);
        for (name, said) in [
            ("pages", r#"there is no ceiling "pages""#),
            ("Bytes", r#"there is no ceiling "Bytes""#),
            ("line\u{7}", r#"there is no ceiling "line\u{7}""#),
            ("\"de\\pth\"\n", r#"there is no ceiling "\"de\\pth\"\n""#),
            ("", r#"there is no ceiling """#),
        ] {
            let refused = ceilings.set(name, 9).unwrap_err();
            assert_eq!(refused.kind(), "no_such_ceiling");
            assert_eq!(refused.name(), name);
            assert_eq!(refused.to_string(), said);
        }
        assert_eq!(ceilings, expected, "a refused name changes nothing");
    }

    #[test]
    fn a_limit_is_a_whole_number_of_zero_or_more_and_one_too_large_to_count_is_the_most() {
        assert_eq!(Ceilings::limit(Some(0)), Ok(0));
        assert_eq!(Ceilings::limit(Some(64)), Ok(64));
        let most = usize::try_from(i64::MAX).unwrap_or(usize::MAX);
        assert_eq!(Ceilings::limit(Some(i64::MAX)), Ok(most));
        for refused in [None, Some(-1), Some(i64::MIN)] {
            let refused = Ceilings::limit(refused).unwrap_err();
            assert_eq!(refused.kind(), "not_a_limit");
            assert_eq!(
                refused.to_string(),
                "a ceiling is a whole number of zero or more"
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
    fn a_stream_is_read_up_to_the_ceiling_and_refused_one_byte_past_it() {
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
    fn a_ceiling_no_stream_can_reach_refuses_nothing() {
        let unbounded = Ceilings {
            bytes: usize::MAX,
            ..Ceilings::default()
        };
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
    fn a_slice_is_held_to_the_same_ceiling_as_a_stream() {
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
