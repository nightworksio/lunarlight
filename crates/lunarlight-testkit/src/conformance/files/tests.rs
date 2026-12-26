use std::collections::BTreeMap;
use std::future::ready;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::FakeFiles;
use crate::testing::finished;

mod more;
mod walked;

/// One way files are written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// It answers an empty file for one that is not there.
    AnswersForNothing,
    /// It answers an empty file for one that is not there where the
    /// directory it would stand in is not there either, as one that makes
    /// the way to a file it is asked for and reads what it made.
    AnswersInAMissingDirectory,
    /// It refuses a read in a directory that is not there.
    RefusesAMissingDirectory,
    /// It keeps a file as text.
    KeepsText,
    /// It cuts a file short at the bound.
    CutsShort,
    /// It reads into room for one byte fewer than its bound, and answers
    /// what fit.
    CutsOneShort,
    /// It reads a file whatever the bound.
    Unbounded,
    /// It takes a bound of nothing for no bound at all.
    ZeroIsUnbounded,
    /// It writes over a file in place, and keeps the longer one's end.
    WritesInPlace,
    /// It says it took a file away, and keeps it.
    KeepsTheRemoved,
    /// It says it took a file away where there was none.
    RemovesWhatIsNotThere,
    /// It answers that nothing was there where a file stands on the way to
    /// one it is asked to take away, as one that reads "not a directory" as
    /// "not found".
    RemovesThroughAFileAsNothing,
    /// It takes away the directory of the last file in it.
    RemovesTheDirectory,
    /// It makes the directories on the way whatever the write says.
    AlwaysMakes,
    /// It keeps a write it refused.
    KeepsTheRefused,
    /// It refuses a write through a file as a directory that is missing,
    /// rather than as one that escapes.
    WritesThroughAFileAsAbsent,
    /// It refuses a write in place of a directory as one that escapes,
    /// rather than as one the platform refuses.
    WritesOverADirectoryAsEscaped,
}

/// Files in memory with one flaw, and the directories it took away.
struct Flawed(FakeFiles, Flaw, Mutex<Vec<Vec<String>>>);

impl Flawed {
    /// Files with `flaw`, holding the directory of the case about absent
    /// files, so that a file not there in a directory that is stands apart
    /// from one in a directory that is not.
    fn new(flaw: Flaw) -> Self {
        let files = FakeFiles::new();
        files
            .hold_directory(&Below::new("lunarlight-conformance/absent").unwrap(), 0o700)
            .unwrap();
        Self(files, flaw, Mutex::default())
    }

    fn is(&self, flaw: Flaw) -> bool {
        self.1 == flaw
    }

    /// Whether the directory `path` is in is there.
    fn has_directory(&self, path: &Below) -> bool {
        let parents = path.parents();
        !self.2.lock().unwrap().iter().any(|gone| gone == parents)
            && Below::new(&parents.join("/"))
                .is_ok_and(|parent| self.0.directory_mode(&parent).is_some())
    }
}

impl Files for Flawed {
    async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        let read = match self.0.read(path, u64::MAX).await? {
            None if self.is(Flaw::AnswersForNothing) => return Ok(Some(vec![])),
            None if self.is(Flaw::AnswersInAMissingDirectory) && !self.has_directory(path) => {
                return Ok(Some(vec![]));
            }
            None if self.is(Flaw::RefusesAMissingDirectory) && !self.has_directory(path) => {
                return Err(FilesError::new(FilesErrorKind::Absent, path, ""));
            }
            None => return Ok(None),
            Some(read) => read,
        };
        let bound = usize::try_from(most).unwrap_or(usize::MAX);
        if self.is(Flaw::CutsShort) {
            return Ok(Some(read.into_iter().take(bound).collect()));
        }
        if self.is(Flaw::CutsOneShort) && read.len() >= bound {
            return Ok(Some(
                read.into_iter().take(bound.saturating_sub(1)).collect(),
            ));
        }
        let unbounded = self.is(Flaw::Unbounded) || (self.is(Flaw::ZeroIsUnbounded) && most == 0);
        if read.len() > bound && !unbounded {
            return Err(FilesError::too_large(path, most));
        }
        Ok(Some(read))
    }

    async fn write(&self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        let mut contents = contents;
        if self.is(Flaw::KeepsText) {
            contents = String::from_utf8_lossy(&contents).into_owned().into_bytes();
        }
        if self.is(Flaw::WritesInPlace)
            && let Ok(Some(old)) = self.0.read(path, u64::MAX).await
            && old.len() > contents.len()
        {
            contents.extend_from_slice(&old[contents.len()..]);
        }
        let kept = if self.is(Flaw::AlwaysMakes) {
            kept.making(true)
        } else {
            kept
        };
        if !kept.makes()
            && self
                .2
                .lock()
                .unwrap()
                .iter()
                .any(|gone| gone == path.parents())
        {
            return Err(FilesError::new(FilesErrorKind::Absent, path, ""));
        }
        let written = self.0.write(path, contents.clone(), kept).await;
        if written.is_err() && self.is(Flaw::KeepsTheRefused) {
            let _ = self.0.write(path, contents, kept.making(true)).await;
        }
        written.map_err(|error| match error.reason() {
            FilesErrorKind::Escaped if self.is(Flaw::WritesThroughAFileAsAbsent) => {
                FilesError::new(FilesErrorKind::Absent, path, "")
            }
            FilesErrorKind::Refused if self.is(Flaw::WritesOverADirectoryAsEscaped) => {
                FilesError::new(FilesErrorKind::Escaped, path, "")
            }
            _ => error,
        })
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        if self.is(Flaw::KeepsTheRemoved) {
            return Ok(self.0.read(path, u64::MAX).await?.is_some());
        }
        let removed = match self.0.remove(path).await {
            Err(error)
                if error.reason() == FilesErrorKind::Escaped
                    && self.is(Flaw::RemovesThroughAFileAsNothing) =>
            {
                return Ok(false);
            }
            removed => removed? || self.is(Flaw::RemovesWhatIsNotThere),
        };
        if removed && self.is(Flaw::RemovesTheDirectory) {
            self.2.lock().unwrap().push(path.parents().to_vec());
        }
        Ok(removed)
    }

    async fn create(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> Result<bool, FilesError> {
        self.0.create(path, contents, kept).await
    }

    async fn rename(&self, from: &Below, to: &Below, kept: Kept) -> Result<bool, FilesError> {
        self.0.rename(from, to, kept).await
    }

    async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        self.0.exists(path).await
    }

    async fn make_directory(&self, path: &Below, kept: Kept) -> Result<bool, FilesError> {
        self.0.make_directory(path, kept).await
    }

    async fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        self.0.list(directory, most).await
    }

    async fn walk(
        &self,
        directory: Place<'_>,
        walk: Walk,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        self.0.walk(directory, walk, after).await
    }

    async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        self.0.modified(path).await
    }
}

/// Files kept by their whole path, with no directories: each is a name and
/// nothing stands on the way to another. It has no move, no listing and
/// no walk, and says so.
#[derive(Default)]
struct Flat(Mutex<BTreeMap<String, Vec<u8>>>);

impl Files for Flat {
    fn read(
        &self,
        path: &Below,
        most: u64,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, FilesError>> + Send {
        let read = self.0.lock().unwrap().get(path.as_str()).cloned();
        ready(match read {
            Some(read) if u64::try_from(read.len()).unwrap() > most => {
                Err(FilesError::too_large(path, most))
            }
            read => Ok(read),
        })
    }

    fn write(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> impl Future<Output = Result<(), FilesError>> + Send {
        if !kept.makes() && path.as_str().contains("never-made") {
            return ready(Err(FilesError::new(FilesErrorKind::Absent, path, "")));
        }
        self.0
            .lock()
            .unwrap()
            .insert(path.as_str().to_owned(), contents);
        ready(Ok(()))
    }

    fn remove(&self, path: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send {
        ready(Ok(self.0.lock().unwrap().remove(path.as_str()).is_some()))
    }

    fn create(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> impl Future<Output = Result<bool, FilesError>> + Send {
        if !kept.makes() && path.as_str().contains("never-made") {
            return ready(Err(FilesError::new(FilesErrorKind::Absent, path, "")));
        }
        let mut held = self.0.lock().unwrap();
        let absent = !held.contains_key(path.as_str());
        if absent {
            held.insert(path.as_str().to_owned(), contents);
        }
        ready(Ok(absent))
    }

    fn rename(
        &self,
        from: &Below,
        _: &Below,
        _: Kept,
    ) -> impl Future<Output = Result<bool, FilesError>> + Send {
        ready(Err(FilesError::new(FilesErrorKind::Unsupported, from, "")))
    }

    fn exists(&self, path: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send {
        ready(Ok(self.0.lock().unwrap().contains_key(path.as_str())))
    }

    /// It has no directory to make, and says each time that it made one.
    fn make_directory(
        &self,
        _: &Below,
        _: Kept,
    ) -> impl Future<Output = Result<bool, FilesError>> + Send {
        ready(Ok(true))
    }

    fn list(
        &self,
        directory: Place<'_>,
        _: usize,
    ) -> impl Future<Output = Result<Option<Vec<Entry>>, FilesError>> + Send {
        ready(Err(FilesError::at(
            FilesErrorKind::Unsupported,
            directory,
            "",
        )))
    }

    fn walk(
        &self,
        directory: Place<'_>,
        _: Walk,
        _: &Cursor,
    ) -> impl Future<Output = Result<Option<Walked>, FilesError>> + Send {
        ready(Err(FilesError::at(
            FilesErrorKind::Unsupported,
            directory,
            "",
        )))
    }

    fn modified(
        &self,
        path: &Below,
    ) -> impl Future<Output = Result<Option<SystemTime>, FilesError>> + Send {
        let held = self.0.lock().unwrap().contains_key(path.as_str());
        ready(Ok(held.then_some(UNIX_EPOCH)))
    }
}

/// A directory that outlives the run is run again as it is, and one in use
/// keeps what it had.
#[test]
fn the_fake_passes_again_and_again_and_keeps_what_else_it_holds() {
    let files = FakeFiles::new();
    let notes = Below::new("notes").unwrap();
    finished(files.write(&notes, b"kept".to_vec(), Kept::OWNER)).unwrap();
    // A file a run before left where a case asks for none is taken away.
    let left = super::path("absent", "absent").unwrap();
    finished(files.write(&left, b"left".to_vec(), Kept::OWNER)).unwrap();
    for _ in 0..2 {
        assert_eq!(finished(files_conformance().run(&files)), Ok(()));
    }
    assert_eq!(finished(files.read(&notes, 4)), Ok(Some(b"kept".to_vec())));
}

const ABSENT: &str = "a file never written is absent";
const READ_BACK: &str = "a file is read back as it was written";
const BOUNDED: &str = "a read takes at most its bound";
const REPLACED: &str = "a write replaces a file whole";
const REMOVED: &str = "a removed file is gone and its directory stays";
const MADE: &str = "a directory is made on the way only where the write says so";
const ON_THE_WAY: &str = "a file on the way is no directory";
const DIRECTORY: &str = "a directory is no file";
const REFUSED_KEPT: &str = "a write that was refused was kept";
const OTHER_BYTES: &str = "a file holds other bytes than it was written with";
const NOT_REFUSED_AS_TOO_LARGE: &str = "a file larger than the bound was not refused as too large";
const HOLDS_MORE: &str = "lunarlight-conformance/bounded/kept: it holds more than the read takes";

/// Each flaw, and the cases it fails, each with the reason it gives.
const FAILS: &[(Flaw, &[(&str, &str)])] = &[
    (
        Flaw::AnswersForNothing,
        &[
            (ABSENT, "a file that was never written was read"),
            (REMOVED, "a file taken away was read"),
            (MADE, REFUSED_KEPT),
        ],
    ),
    (
        Flaw::AnswersInAMissingDirectory,
        &[
            (ABSENT, "a file in a directory that is not there was read"),
            (MADE, REFUSED_KEPT),
        ],
    ),
    (
        Flaw::RefusesAMissingDirectory,
        &[
            (
                ABSENT,
                "lunarlight-conformance/absent/never-made/absent: a directory on the way is not \
                 there",
            ),
            (
                MADE,
                "lunarlight-conformance/made/never-made/kept: a directory on the way is not there",
            ),
        ],
    ),
    (
        Flaw::KeepsText,
        &[
            (READ_BACK, OTHER_BYTES),
            (BOUNDED, HOLDS_MORE),
            (MADE, "a write that makes its directories was not read back"),
            (
                ON_THE_WAY,
                "a file on the way does not hold what it was written with",
            ),
            (
                DIRECTORY,
                "a file in a directory something was refused at does not hold what it was \
                 written with",
            ),
        ],
    ),
    (Flaw::CutsShort, &[(BOUNDED, NOT_REFUSED_AS_TOO_LARGE)]),
    (
        Flaw::CutsOneShort,
        &[(BOUNDED, "a file as large as the bound was not read")],
    ),
    (Flaw::Unbounded, &[(BOUNDED, NOT_REFUSED_AS_TOO_LARGE)]),
    (
        Flaw::ZeroIsUnbounded,
        &[(BOUNDED, "a file was read with a bound of nothing")],
    ),
    (
        Flaw::WritesInPlace,
        &[
            (READ_BACK, OTHER_BYTES),
            (BOUNDED, HOLDS_MORE),
            (
                REPLACED,
                "a file holds other bytes than the write that replaced it",
            ),
        ],
    ),
    (
        Flaw::KeepsTheRemoved,
        &[
            (REMOVED, "a file taken away was read"),
            (DIRECTORY, "a removal of a directory was not refused"),
        ],
    ),
    (
        Flaw::RemovesWhatIsNotThere,
        &[
            (ABSENT, "a file that was never written was taken away"),
            (REMOVED, "a file was taken away twice"),
        ],
    ),
    (
        Flaw::RemovesThroughAFileAsNothing,
        &[(
            ON_THE_WAY,
            "a removal through a file was not refused as escaped",
        )],
    ),
    (
        Flaw::RemovesTheDirectory,
        &[(REMOVED, "the directory of a file taken away went with it")],
    ),
    (
        Flaw::AlwaysMakes,
        &[(
            MADE,
            "a write that makes no directory was not refused as absent where one is missing",
        )],
    ),
    (Flaw::KeepsTheRefused, &[(MADE, REFUSED_KEPT)]),
    (
        Flaw::WritesThroughAFileAsAbsent,
        &[(
            ON_THE_WAY,
            "a write through a file was not refused as escaped",
        )],
    ),
    (
        Flaw::WritesOverADirectoryAsEscaped,
        &[(DIRECTORY, "a write in place of a directory was not refused")],
    ),
];

/// Holds that `files`, which are `flawed`, fail exactly the cases of
/// `fails`, and each for the reason it is named with.
fn fails_exactly<F: Files>(files: &F, flawed: &str, fails: &[(&str, &str)]) {
    let failures = finished(files_conformance().run(files)).unwrap_err();
    let cases: Vec<&str> = fails.iter().map(|(case, _)| *case).collect();
    assert_eq!(
        failures.cases().collect::<Vec<_>>(),
        cases,
        "{flawed}: {failures}"
    );
    let told = failures.to_string();
    for (case, why) in fails {
        assert!(
            told.contains(&format!("\n- {case}: {why}")),
            "{flawed}: {told}"
        );
    }
}

/// Each flaw fails exactly the cases it is named with, and each for the
/// reason it is named with.
#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    for (flaw, fails) in FAILS {
        fails_exactly(&Flawed::new(*flaw), &format!("{flaw:?}"), fails);
    }
}

#[test]
fn files_with_no_directories_fail_where_a_file_and_a_directory_meet() {
    let failures = finished(files_conformance().run(&Flat::default())).unwrap_err();
    let failed: Vec<&str> = failures.cases().collect();
    assert_eq!(
        failed,
        [
            "a file on the way is no directory",
            "a directory is no file",
            "a file is made at no name that is taken or has no way",
            "what stands at a path is told and when it was changed",
            "a directory is made once and never where a file stands",
        ],
        "{failures}"
    );
}
