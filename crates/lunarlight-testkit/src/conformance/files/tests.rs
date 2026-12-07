use std::collections::BTreeMap;
use std::future::ready;
use std::sync::Mutex;

use super::*;
use crate::FakeFiles;
use crate::testing::finished;

/// One way files are written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// It answers an empty file for one that is not there.
    AnswersForNothing,
    /// It refuses a read in a directory that is not there.
    RefusesAMissingDirectory,
    /// It keeps a file as text.
    KeepsText,
    /// It cuts a file short at the bound.
    CutsShort,
    /// It reads a file whatever the bound.
    Unbounded,
    /// It writes over a file in place, and keeps the longer one's end.
    WritesInPlace,
    /// It says it took a file away, and keeps it.
    KeepsTheRemoved,
    /// It takes away the directory of the last file in it.
    RemovesTheDirectory,
    /// It makes the directories on the way whatever the write says.
    AlwaysMakes,
    /// It keeps a write it refused.
    KeepsTheRefused,
}

/// Files in memory with one flaw, and the directories it took away.
struct Flawed(FakeFiles, Flaw, Mutex<Vec<Vec<String>>>);

impl Flawed {
    fn new(flaw: Flaw) -> Self {
        Self(FakeFiles::new(), flaw, Mutex::default())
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
        if read.len() > bound && !self.is(Flaw::Unbounded) {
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
        written
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        if self.is(Flaw::KeepsTheRemoved) {
            return Ok(self.0.read(path, u64::MAX).await?.is_some());
        }
        let removed = self.0.remove(path).await?;
        if removed && self.is(Flaw::RemovesTheDirectory) {
            self.2.lock().unwrap().push(path.parents().to_vec());
        }
        Ok(removed)
    }
}

/// Files kept by their whole path, with no directories: each is a name and
/// nothing stands on the way to another.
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
}

/// A directory that outlives the run is run again as it is, and one in use
/// keeps what it had.
#[test]
fn the_fake_passes_again_and_again_and_keeps_what_else_it_holds() {
    let files = FakeFiles::new();
    let notes = Below::new("notes").unwrap();
    finished(files.write(&notes, b"kept".to_vec(), Kept::OWNER)).unwrap();
    for _ in 0..2 {
        assert_eq!(finished(files_conformance().run(&files)), Ok(()));
    }
    assert_eq!(finished(files.read(&notes, 4)), Ok(Some(b"kept".to_vec())));
}

#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    for (flaw, fails) in [
        (
            Flaw::AnswersForNothing,
            &["a file never written is absent"][..],
        ),
        (
            Flaw::RefusesAMissingDirectory,
            &["a file never written is absent"],
        ),
        (Flaw::KeepsText, &["a file is read back as it was written"]),
        (Flaw::CutsShort, &["a read takes at most its bound"]),
        (Flaw::Unbounded, &["a read takes at most its bound"]),
        (Flaw::WritesInPlace, &["a write replaces a file whole"]),
        (
            Flaw::KeepsTheRemoved,
            &["a removed file is gone and its directory stays"],
        ),
        (
            Flaw::RemovesTheDirectory,
            &["a removed file is gone and its directory stays"],
        ),
        (
            Flaw::AlwaysMakes,
            &["a directory is made on the way only where the write says so"],
        ),
        (
            Flaw::KeepsTheRefused,
            &["a directory is made on the way only where the write says so"],
        ),
    ] {
        let flawed = Flawed::new(flaw);
        let failures = finished(files_conformance().run(&flawed)).unwrap_err();
        for case in fails {
            assert!(
                failures.cases().any(|failed| failed == *case),
                "{flaw:?} did not fail \"{case}\": {failures}"
            );
        }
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
            "a directory is no file"
        ],
        "{failures}"
    );
}
