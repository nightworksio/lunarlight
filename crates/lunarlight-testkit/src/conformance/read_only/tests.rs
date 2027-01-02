use std::time::SystemTime;

use lunarlight_files::{FilesError, Walked};

use super::*;
use crate::FakeFiles;
use crate::testing::finished;

/// One way files that only read are written wrong, or less than whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slip {
    /// None: they are written right.
    None,
    /// They list nothing, walk nothing and tell no time.
    TellsLess,
    /// They hide what is below a directory whose name starts with a dot.
    HidesDotted,
    /// They read a file whatever the bound.
    Unbounded,
    /// They deny what stands at every path.
    DeniesAll,
    /// They tell a time of what is not there.
    TellsATimeOfNothing,
    /// They list names in the other order.
    ListsBackwards,
    /// They pass over nothing in a walk.
    PassesOverNothing,
    /// They write, as files that do more than read.
    Writes,
    /// They refuse a change for another reason.
    RefusesOtherwise,
    /// They refuse a change and make it.
    MakesTheRefused,
    /// They read nothing as an empty file.
    ReadsTheAbsent,
    /// They tell no time of what is there.
    TellsNoTime,
    /// They say that something stands at every path.
    FindsAll,
    /// They say of a directory that is there that it is not, as it is walked.
    WalksNothing,
    /// They walk from the start whatever the cursor.
    WalksForEver,
    /// They list more names than were asked for.
    ListsPastItsBound,
    /// They list nothing as an empty directory.
    ListsTheAbsent,
}

/// Files in memory that only read, but for one slip.
struct Reading(FakeFiles, Slip);

impl Reading {
    /// Files that hold [`READ_ONLY_FILES`], with `slip`.
    fn new(slip: Slip) -> Self {
        let files = FakeFiles::new();
        for (path, contents) in READ_ONLY_FILES {
            let path = Below::new(path).unwrap();
            finished(files.write(&path, contents.to_vec(), Kept::PRIVATE)).unwrap();
        }
        Self(files, slip)
    }

    fn is(&self, slip: Slip) -> bool {
        self.1 == slip
    }

    fn hides(&self, path: &Below) -> bool {
        self.is(Slip::HidesDotted) && path.as_str().contains("/.state")
    }

    /// The refusal of a change of `path`.
    async fn refusal<T>(&self, path: &Below) -> Result<T, FilesError> {
        if self.is(Slip::MakesTheRefused) {
            let _ = self.0.write(path, b"changed".to_vec(), Kept::PRIVATE).await;
        }
        let reason = if self.is(Slip::RefusesOtherwise) {
            FilesErrorKind::Refused
        } else {
            FilesErrorKind::Unsupported
        };
        Err(FilesError::new(reason, path, "these files only read"))
    }
}

impl Files for Reading {
    async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        if self.hides(path) {
            return Ok(None);
        }
        let most = if self.is(Slip::Unbounded) {
            u64::MAX
        } else {
            most
        };
        let read = self.0.read(path, most).await?;
        Ok(read.or_else(|| self.is(Slip::ReadsTheAbsent).then(Vec::new)))
    }

    async fn write(&self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        if self.is(Slip::Writes) {
            return self.0.write(path, contents, kept).await;
        }
        self.refusal(path).await
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        self.refusal(path).await
    }

    async fn create(&self, path: &Below, _: Vec<u8>, _: Kept) -> Result<bool, FilesError> {
        self.refusal(path).await
    }

    async fn rename(&self, from: &Below, _: &Below, _: Kept) -> Result<bool, FilesError> {
        self.refusal(from).await
    }

    async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        if self.is(Slip::DeniesAll) {
            return Ok(false);
        }
        Ok(self.is(Slip::FindsAll) || self.0.exists(path).await?)
    }

    async fn make_directory(&self, path: &Below, _: Kept) -> Result<bool, FilesError> {
        self.refusal(path).await
    }

    async fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        if self.is(Slip::TellsLess) {
            return Err(FilesError::at(FilesErrorKind::Unsupported, directory, ""));
        }
        let most = if self.is(Slip::ListsPastItsBound) {
            usize::MAX
        } else {
            most
        };
        let mut listed = self.0.list(directory, most).await?;
        if self.is(Slip::ListsTheAbsent) {
            listed.get_or_insert_default();
        }
        if let Some(names) = listed.as_mut().filter(|_| self.is(Slip::ListsBackwards)) {
            names.reverse();
        }
        Ok(listed)
    }

    async fn walk(
        &self,
        directory: Place<'_>,
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        if self.is(Slip::TellsLess) {
            return Err(FilesError::at(FilesErrorKind::Unsupported, directory, ""));
        }
        if self.is(Slip::WalksNothing) {
            return Ok(None);
        }
        if self.is(Slip::WalksForEver) {
            return self.0.walk(directory, walk, &Cursor::start()).await;
        }
        if self.is(Slip::PassesOverNothing) && walk.passed_over_by().is_some() {
            return self.0.walk(directory, Walk::deep(), after).await;
        }
        self.0.walk(directory, walk, after).await
    }

    async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        if self.is(Slip::TellsLess) {
            return Err(FilesError::new(FilesErrorKind::Unsupported, path, ""));
        }
        if self.is(Slip::TellsNoTime) {
            return Ok(None);
        }
        if self.is(Slip::TellsATimeOfNothing) {
            return Ok(Some(SystemTime::UNIX_EPOCH));
        }
        self.0.modified(path).await
    }
}

#[test]
fn files_that_only_read_pass_again_and_again_and_so_do_those_that_tell_less() {
    for slip in [Slip::None, Slip::TellsLess] {
        let files = Reading::new(slip);
        for _ in 0..2 {
            let ran = finished(read_only_files_conformance().run(&files));
            assert_eq!(ran, Ok(()), "{slip:?}");
        }
    }
}

const READ: &str = "each file is read whole and within its bound";
const TOLD: &str = "what stands at a path is told";
const LISTED: &str = "a directory is listed and walked";
const REFUSED: &str = "every change is refused and changes nothing";

/// A slip, and each case it fails with the reason.
type Fails = (Slip, &'static [(&'static str, &'static str)]);

const FAILS: &[Fails] = &[
    (
        Slip::ReadsTheAbsent,
        &[
            (READ, "a file that is not there was read"),
            (REFUSED, "a file that is not there was read"),
        ],
    ),
    (
        Slip::TellsNoTime,
        &[(TOLD, "no time was told of what stands at a path")],
    ),
    (
        Slip::FindsAll,
        &[
            (TOLD, "something was said to stand where nothing does"),
            (REFUSED, "a change that was refused made something"),
        ],
    ),
    (
        Slip::WalksNothing,
        &[(LISTED, "a directory that is there was not walked")],
    ),
    (Slip::WalksForEver, &[(LISTED, "a walk did not end")]),
    (
        Slip::ListsPastItsBound,
        &[(LISTED, "a listing named more than its bound")],
    ),
    (
        Slip::ListsTheAbsent,
        &[(LISTED, "a directory that is not there was listed")],
    ),
    (
        Slip::HidesDotted,
        &[
            (READ, "a file was not read whole as it is"),
            (REFUSED, "a file was not read whole as it is"),
        ],
    ),
    (
        Slip::Unbounded,
        &[
            (
                READ,
                "a file larger than the bound was not refused as too large",
            ),
            (
                REFUSED,
                "a file larger than the bound was not refused as too large",
            ),
        ],
    ),
    (
        Slip::DeniesAll,
        &[(TOLD, "what stands at a path was denied")],
    ),
    (
        Slip::TellsATimeOfNothing,
        &[(TOLD, "a time was told of what is not there")],
    ),
    (
        Slip::ListsBackwards,
        &[(
            LISTED,
            "a listing did not name what the directory holds, in order",
        )],
    ),
    (
        Slip::PassesOverNothing,
        &[(
            LISTED,
            "a walk did not name the files below the directory, in order",
        )],
    ),
    (
        Slip::Writes,
        &[(
            REFUSED,
            "`write` was not refused as unsupported by files that only read",
        )],
    ),
    (
        Slip::RefusesOtherwise,
        &[(
            REFUSED,
            "`write` was not refused as unsupported by files that only read",
        )],
    ),
    (
        Slip::MakesTheRefused,
        &[(REFUSED, "a change that was refused made something")],
    ),
];

#[test]
fn each_slip_fails_the_case_that_is_about_it() {
    for (slip, fails) in FAILS {
        let ran = finished(read_only_files_conformance().run(&Reading::new(*slip)));
        crate::conformance::tests::fails_exactly(ran, &format!("{slip:?}"), fails);
    }
}
