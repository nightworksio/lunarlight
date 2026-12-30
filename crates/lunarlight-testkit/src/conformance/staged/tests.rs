use std::time::SystemTime;

use lunarlight_files::{Cursor, Entry, Place, Staged, Walk, Walked};

use super::*;
use crate::FakeFiles;
use crate::conformance::tests::fails_exactly;
use crate::testing::finished;

/// Files in memory whose port of pieces is written wrong in the way `slip`
/// names, and which are right in all else.
pub(in crate::conformance) struct Slipped<S> {
    pub(in crate::conformance) files: FakeFiles,
    pub(in crate::conformance) slip: S,
}

impl<S> Slipped<S> {
    pub(in crate::conformance) fn new(slip: S) -> Self {
        Self {
            files: FakeFiles::new(),
            slip,
        }
    }
}

impl<S: Sync> Files for Slipped<S> {
    async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        self.files.read(path, most).await
    }

    async fn write(&self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        self.files.write(path, contents, kept).await
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        self.files.remove(path).await
    }

    async fn create(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> Result<bool, FilesError> {
        self.files.create(path, contents, kept).await
    }

    async fn rename(&self, from: &Below, to: &Below, kept: Kept) -> Result<bool, FilesError> {
        self.files.rename(from, to, kept).await
    }

    async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        self.files.exists(path).await
    }

    async fn make_directory(&self, path: &Below, kept: Kept) -> Result<bool, FilesError> {
        self.files.make_directory(path, kept).await
    }

    async fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        self.files.list(directory, most).await
    }

    async fn walk(
        &self,
        directory: Place<'_>,
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        self.files.walk(directory, walk, after).await
    }

    async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        self.files.modified(path).await
    }
}

/// One way files that are staged are written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slip {
    /// It writes each piece at the file's place as it comes.
    ShowsEachPiece,
    /// It keeps the first piece alone.
    KeepsTheFirstPiece,
    /// It lands nothing where it was given no piece.
    LandsNoEmptyFile,
    /// It says it took a piece of a file that is spent.
    TakesAPieceOnceSpent,
    /// It says it landed a file that is spent.
    LandsOnceSpent,
    /// It says it gave up on a file that is spent.
    GivesUpOnceSpent,
    /// It makes the directories on the way whatever it is told.
    AlwaysMakes,
}

/// A file staged by files that slip.
struct SlippedFile {
    staged: Box<dyn DynStaged>,
    files: FakeFiles,
    path: Below,
    slip: Slip,
    /// What it was given so far.
    given: Vec<u8>,
}

impl Staged for SlippedFile {
    async fn add(&mut self, piece: Vec<u8>) -> Result<(), FilesError> {
        let dropped = self.slip == Slip::KeepsTheFirstPiece && !self.given.is_empty();
        let kept = if dropped { Vec::new() } else { piece.clone() };
        let added = self.staged.add_boxed(kept).await;
        if self.slip == Slip::TakesAPieceOnceSpent {
            return Ok(());
        }
        added?;
        self.given.extend(piece);
        if self.slip == Slip::ShowsEachPiece {
            let given = self.given.clone();
            self.files.write(&self.path, given, Kept::PRIVATE).await?;
        }
        Ok(())
    }

    async fn land(&mut self) -> Result<(), FilesError> {
        if self.slip == Slip::LandsNoEmptyFile && self.given.is_empty() {
            return self.staged.abandon_boxed().await;
        }
        let landed = self.staged.land_boxed().await;
        if self.slip == Slip::LandsOnceSpent {
            return Ok(());
        }
        landed
    }

    async fn abandon(&mut self) -> Result<(), FilesError> {
        let abandoned = self.staged.abandon_boxed().await;
        if self.slip == Slip::GivesUpOnceSpent {
            return Ok(());
        }
        abandoned
    }
}

impl StagedFiles for Slipped<Slip> {
    async fn stage(&self, path: &Below, kept: Kept) -> Result<Box<dyn DynStaged>, FilesError> {
        let makes = kept.makes() || self.slip == Slip::AlwaysMakes;
        Ok(Box::new(SlippedFile {
            staged: self.files.stage(path, kept.making(makes)).await?,
            files: self.files.clone(),
            path: path.clone(),
            slip: self.slip,
            given: Vec::new(),
        }))
    }

    async fn sweep(&self, before: SystemTime, most: usize) -> Result<usize, FilesError> {
        self.files.sweep(before, most).await
    }
}

const NEW: &str = "a staged file is seen by nobody until it lands whole";
const OLD: &str = "a staged file lands in place of the one that was there";
const EMPTY: &str = "a staged file of no piece lands empty";
const GIVEN_UP: &str = "a staged file given up on leaves the old as it was";
const SPENT: &str = "a staged file that is spent refuses every call";
const WAY: &str = "a file is staged only where its directory is or is made";

/// Each slip, and the cases it fails, each with the reason it gives.
const FAILS: &[(Slip, &[(&str, &str)])] = &[
    (
        Slip::ShowsEachPiece,
        &[
            (NEW, "a file was read before it landed"),
            (OLD, "the old file was not there until the new one landed"),
            (
                GIVEN_UP,
                "a file given up on changed the one that was there",
            ),
            (
                SPENT,
                "a call of a file that is spent changed the one that landed",
            ),
        ],
    ),
    (
        Slip::KeepsTheFirstPiece,
        &[
            (NEW, "a file that landed is not the pieces it was given"),
            (OLD, "a file that landed did not replace the old one whole"),
        ],
    ),
    (
        Slip::LandsNoEmptyFile,
        &[(EMPTY, "a file of no piece did not land empty")],
    ),
    (
        Slip::TakesAPieceOnceSpent,
        &[(SPENT, "a file that is spent took a piece")],
    ),
    (
        Slip::LandsOnceSpent,
        &[(SPENT, "a file that is spent landed")],
    ),
    (
        Slip::GivesUpOnceSpent,
        &[(SPENT, "a file that is spent was abandoned")],
    ),
    (
        Slip::AlwaysMakes,
        &[(
            WAY,
            "a file was staged where no directory is, and none was to be made",
        )],
    ),
];

#[test]
fn each_slip_fails_the_case_that_is_about_it() {
    for (slip, fails) in FAILS {
        let ran = finished(staged_conformance().run(&Slipped::new(*slip)));
        fails_exactly(ran, &format!("{slip:?}"), fails);
    }
}
