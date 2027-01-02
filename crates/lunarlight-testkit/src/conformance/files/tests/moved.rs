//! Files that move a directory wrong, or are told a time they were changed
//! that no clock gives.

use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::super::*;
use super::fails_exactly;
use crate::FakeFiles;
use crate::testing::finished;

/// One way a move goes wrong, or a time does, and the ways an implementation
/// may differ and pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// It moves no directory, and says so.
    MovesNoDirectory,
    /// It leaves an empty directory at the name of the one it moved.
    LeavesTheDirectory,
    /// It moves a directory, and not what a directory in it holds.
    LosesWhatLiesDeeper,
    /// It answers that it moved nothing where a directory is to go into
    /// itself.
    MovesIntoItselfAsNothing,
    /// It refuses to move a directory into itself, and takes away a file in
    /// it all the same.
    EmptiesTheDirectoryRefused,
    /// It puts a file of the directory at the new name, leaves it at the old
    /// one, and refuses the move as one it has no step for.
    RefusesADirectoryItCopied,
    /// It takes away a file of the directory, puts it nowhere, and refuses
    /// the move as one it has no step for.
    RefusesADirectoryItLost,
    /// It refuses a move from below a file as one of what is not there.
    MovesFromThroughAFileAsAbsent,
    /// It refuses a move to below a file as one that makes no directory.
    MovesToThroughAFileAsAbsent,
    /// It makes the directories on the way, whatever the move says.
    AlwaysMakesTheWay,
    /// It puts a file whose move it refused at the new name too.
    CopiesTheFileRefused,
    /// It takes away a file whose move it refused.
    LosesTheFileRefused,
    /// Each time it tells is earlier than the one before.
    TellsATimeThatGoesBack,
    /// It refuses a move of a directory as one it has no step for, and
    /// leaves it as it is, as it may.
    RefusesDirectories,
    /// It is told no time by its platform, and says so, as it may.
    IsToldNoTime,
    /// Its clock is so coarse that every time it tells is the same.
    TellsOneTime,
}

/// Files in memory that turn out one way, and the times they told.
struct Turned(FakeFiles, Turn, Mutex<u32>);

impl Turned {
    fn new(turn: Turn) -> Self {
        Self(FakeFiles::new(), turn, Mutex::default())
    }

    /// The move as it goes for the directory at `from`.
    async fn of_a_directory(
        &self,
        from: &Below,
        to: &Below,
        kept: Kept,
    ) -> Result<bool, FilesError> {
        let inside = Below::new(&format!("{}/inside", from.as_str())).unwrap();
        let unsupported = || Err(FilesError::new(FilesErrorKind::Unsupported, from, ""));
        match self.1 {
            Turn::MovesNoDirectory => return Ok(false),
            Turn::RefusesDirectories => return unsupported(),
            Turn::RefusesADirectoryItCopied => {
                let copy = Below::new(&format!("{}/inside", to.as_str())).unwrap();
                self.0.write(&copy, b"inside".to_vec(), kept).await?;
                return unsupported();
            }
            Turn::RefusesADirectoryItLost => {
                self.0.remove(&inside).await?;
                return unsupported();
            }
            _ => {}
        }
        let moved = self.0.rename(from, to, kept).await;
        match self.1 {
            Turn::LeavesTheDirectory => {
                self.0.make_directory(from, kept).await?;
            }
            Turn::LosesWhatLiesDeeper => {
                let deeper = Below::new(&format!("{}/deeper/inside", to.as_str())).unwrap();
                self.0.remove(&deeper).await?;
            }
            Turn::MovesIntoItselfAsNothing if moved.is_err() => return Ok(false),
            Turn::EmptiesTheDirectoryRefused if moved.is_err() => {
                self.0.remove(&inside).await?;
            }
            _ => {}
        }
        moved
    }
}

impl Files for Turned {
    async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        self.0.read(path, most).await
    }

    async fn write(&self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        self.0.write(path, contents, kept).await
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        self.0.remove(path).await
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
        if self.0.directory_mode(from).is_some() {
            return self.of_a_directory(from, to, kept).await;
        }
        let absent = |at| Err(FilesError::new(FilesErrorKind::Absent, at, ""));
        let making = kept.making(kept.makes() || self.1 == Turn::AlwaysMakesTheWay);
        let error = match self.0.rename(from, to, making).await {
            Ok(moved) => return Ok(moved),
            Err(error) => error,
        };
        let escaped = error.reason() == FilesErrorKind::Escaped;
        // What stands at the old name tells which of the two ways it was.
        let stood = self.0.read(from, u64::MAX).await.ok().flatten();
        match (self.1, stood) {
            (Turn::MovesFromThroughAFileAsAbsent, None) if escaped => absent(from),
            (Turn::MovesToThroughAFileAsAbsent, Some(_)) if escaped => absent(to),
            (Turn::CopiesTheFileRefused, Some(held)) if !escaped => {
                self.0.write(to, held, kept.making(true)).await?;
                Err(error)
            }
            (Turn::LosesTheFileRefused, Some(_)) if !escaped => {
                self.0.remove(from).await?;
                Err(error)
            }
            _ => Err(error),
        }
    }

    async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        self.0.exists(path).await
    }

    async fn make_directory(&self, path: &Below, kept: Kept) -> Result<bool, FilesError> {
        self.0.make_directory(path, kept).await
    }

    async fn remove_directory(&self, path: &Below) -> Result<bool, FilesError> {
        self.0.remove_directory(path).await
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
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        self.0.walk(directory, walk, after).await
    }

    async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        let told = self.0.modified(path).await;
        match self.1 {
            Turn::IsToldNoTime => Err(FilesError::new(FilesErrorKind::Unsupported, path, "")),
            Turn::TellsOneTime => Ok(told?.map(|_| UNIX_EPOCH)),
            Turn::TellsATimeThatGoesBack => {
                let mut asked = self.2.lock().unwrap();
                *asked = asked.saturating_add(1);
                let earlier = UNIX_EPOCH.checked_sub(Duration::from_secs(u64::from(*asked)));
                Ok(told?.and(earlier))
            }
            _ => told,
        }
    }
}

const WHOLE: &str = "a move takes a directory with all it holds and never into itself";
const THROUGH: &str = "a move goes through no file and makes no way it is not told to";
const LOOKED: &str = "what stands at a path is told and when it was changed";
const NOT_AS_IT_WAS: &str = "a directory whose move was refused as unsupported is not as it was";
const REFUSED_CHANGED: &str = "a move that was refused changed what stands";

/// Each turn that is wrong, the case it fails and the reason it gives.
const FAILS: &[(Turn, &str, &str)] = &[
    (
        Turn::MovesNoDirectory,
        WHOLE,
        "a directory was not moved to a name nothing stood at",
    ),
    (
        Turn::LeavesTheDirectory,
        WHOLE,
        "a directory moved still stands at the name it had",
    ),
    (
        Turn::LosesWhatLiesDeeper,
        WHOLE,
        "a directory moved holds other than it did",
    ),
    (
        Turn::MovesIntoItselfAsNothing,
        WHOLE,
        "a directory moved into itself was not refused",
    ),
    (
        Turn::EmptiesTheDirectoryRefused,
        WHOLE,
        "a directory whose move into itself was refused holds other than it did",
    ),
    // Each alone changes one of the two names a move refused leaves as they
    // were: the case holds both.
    (Turn::RefusesADirectoryItCopied, WHOLE, NOT_AS_IT_WAS),
    (Turn::RefusesADirectoryItLost, WHOLE, NOT_AS_IT_WAS),
    (
        Turn::MovesFromThroughAFileAsAbsent,
        THROUGH,
        "a move from below a file was not refused as escaped",
    ),
    (
        Turn::MovesToThroughAFileAsAbsent,
        THROUGH,
        "a move to below a file was not refused as escaped",
    ),
    (
        Turn::AlwaysMakesTheWay,
        THROUGH,
        "a move that makes no directory was not refused as absent where one is missing",
    ),
    // And so here.
    (Turn::CopiesTheFileRefused, THROUGH, REFUSED_CHANGED),
    (Turn::LosesTheFileRefused, THROUGH, REFUSED_CHANGED),
    (
        Turn::TellsATimeThatGoesBack,
        LOOKED,
        "a file written again was told an earlier time than before",
    ),
];

#[test]
fn each_turn_that_is_wrong_fails_the_case_that_is_about_it() {
    for (turn, case, why) in FAILS {
        fails_exactly(&Turned::new(*turn), &format!("{turn:?}"), &[(case, why)]);
    }
}

/// A run that was cut off once it had moved a directory, and before it moved
/// it back, left it at its new name.
#[test]
fn a_directory_a_run_before_left_at_its_new_name_fails_no_later_run() {
    for turn in [Turn::IsToldNoTime, Turn::RefusesDirectories] {
        let files = Turned::new(turn);
        for rest in ["inside", "deeper/inside"] {
            let at = path("moved-whole", &format!("deep/new/{rest}")).unwrap();
            finished(files.write(&at, rest.as_bytes().to_vec(), Kept::PRIVATE)).unwrap();
        }
        let ran = finished(files_conformance().run(&files));
        assert_eq!(ran, Ok(()), "{turn:?}");
    }
}

/// What the port lets an implementation leave out, or tell no better, is no
/// fault of it.
#[test]
fn files_that_move_no_directory_or_tell_no_time_pass() {
    for turn in [
        Turn::RefusesDirectories,
        Turn::IsToldNoTime,
        Turn::TellsOneTime,
    ] {
        let ran = finished(files_conformance().run(&Turned::new(turn)));
        assert_eq!(ran, Ok(()), "{turn:?}");
    }
}
