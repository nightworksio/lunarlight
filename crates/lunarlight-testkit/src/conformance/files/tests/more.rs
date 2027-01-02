//! Files that do one of the calls beyond read, write and remove wrong.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::super::*;
use super::fails_exactly;
use crate::FakeFiles;

/// One way a file is made, moved, looked at or listed wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lack {
    /// It makes no file, and says so.
    MakesNoFile,
    /// It makes a file and keeps none of what it was to hold, as one that
    /// claims the name first and writes after.
    MakesAFileEmpty,
    /// It says it made a file where something stood.
    MakesAFileTwice,
    /// It writes over the file that stood, and says it made none.
    MakesAFileOverAnother,
    /// It refuses a file made through a file as a directory that is
    /// missing, rather than as one that escapes.
    MakesAFileThroughAFileAsAbsent,
    /// It makes the directories on the way to a file made, whatever the
    /// call says.
    AlwaysMakesAFilesWay,
    /// It keeps a file whose making it refused.
    KeepsTheFileRefused,
    /// It moves nothing, and says so.
    MovesNothing,
    /// It leaves what it moved at the name it had too.
    CopiesOnAMove,
    /// It moves a file and keeps none of what it held.
    MovesAFileEmpty,
    /// It moves a file over the one that stood at the new name.
    MovesOverAFile,
    /// It moves a file over the one that stood, and says it moved none.
    MovesOverAFileUntold,
    /// It answers that it moved nothing where nothing was there to move.
    MovesWhatIsNotThereAsNothing,
    /// It moves a file, and refuses the move as one it has no step for.
    RefusesAMoveItMade,
    /// It puts the file at the new name, leaves it at the one it had, and
    /// refuses the move as one it has no step for.
    RefusesAMoveItCopied,
    /// It takes the file away, puts it nowhere, and refuses the move as one
    /// it has no step for.
    RefusesAMoveAndLosesTheFile,
    /// It writes the file over the one that stood at the new name, leaves
    /// it at the one it had, and says it moved none.
    CopiesOverAFileUntold,
    /// It moves no file to a name one stands at, and takes away the one it
    /// was to move.
    LosesTheFileNotMoved,
    /// It says nothing stands where a directory does.
    SeesNoDirectory,
    /// It says something stands at every path.
    SeesWhatIsNotThere,
    /// It says nothing stands where a file is on the way.
    SeesThroughAFileAsNothing,
    /// It tells no time anything was changed.
    TellsNoTime,
    /// It tells a time for what is not there.
    TellsATimeForNothing,
    /// It tells no time where a file is on the way, rather than refusing.
    TellsNoTimeThroughAFile,
    /// It makes a directory, and says it made none.
    SaysNoDirectoryMade,
    /// It says it made a directory where one stood.
    MakesADirectoryTwice,
    /// It says it made a directory, once, and makes none.
    MakesADirectoryInNameOnly,
    /// It answers that it made no directory where a file stands, rather
    /// than refusing.
    MakesADirectoryOverAFileAsNothing,
    /// It makes the directories on the way to one, whatever the call says.
    AlwaysMakesADirectoryItsWay,
    /// It makes a directory whose making it refused.
    KeepsTheDirectoryRefused,
    /// It lists the names out of order.
    ListsUnordered,
    /// It lists every name as a file.
    ListsEveryNameAsAFile,
    /// It cuts a listing short at its bound.
    CutsAListingShort,
    /// It lists a directory that is not there as an empty one.
    ListsWhatIsNotThereAsEmpty,
    /// It answers nothing for the listing of a file, rather than refusing.
    ListsAFileAsNothing,
    /// It lists nothing in the root.
    ListsNoRoot,
    /// It takes no directory away, and says so.
    RemovesNoDirectory,
    /// It says it took a directory away, and keeps it.
    KeepsTheDirectoryRemoved,
    /// It says it took away a directory that is not there.
    RemovesADirectoryNotThere,
    /// It says it took away a directory in one that is not there.
    RemovesADirectoryInOneNotThere,
    /// It says it took away a directory that holds a file, and keeps it.
    RemovesAFullDirectoryInNameOnly,
    /// It refuses to take away a directory that holds a file, and takes
    /// the file away all the same.
    EmptiesTheDirectoryRefused,
    /// It refuses to take away a file as a directory that holds something,
    /// rather than as one that escapes.
    RemovesAFileAsAFullDirectory,
}

/// Each lack that takes directories away: the others take none, as an
/// implementation may.
const REMOVING: [Lack; 7] = [
    Lack::RemovesNoDirectory,
    Lack::KeepsTheDirectoryRemoved,
    Lack::RemovesADirectoryNotThere,
    Lack::RemovesADirectoryInOneNotThere,
    Lack::RemovesAFullDirectoryInNameOnly,
    Lack::EmptiesTheDirectoryRefused,
    Lack::RemovesAFileAsAFullDirectory,
];

/// Files in memory that lack one thing, and the directories it said it
/// made.
struct Lacking(FakeFiles, Lack, Mutex<Vec<String>>);

impl Lacking {
    fn new(lack: Lack) -> Self {
        Self(FakeFiles::new(), lack, Mutex::default())
    }

    fn is(&self, lack: Lack) -> bool {
        self.1 == lack
    }

    /// Whether this is the first time it is asked to make the directory
    /// `path`, which it keeps as asked.
    fn first_said(&self, path: &Below) -> bool {
        let mut said = self.2.lock().unwrap();
        let name = path.as_str().to_owned();
        let first = !said.contains(&name);
        said.push(name);
        first
    }
}

/// Whether `answer` is a refusal as escaped.
fn escaped<T>(answer: &Result<T, FilesError>) -> bool {
    refused(answer, FilesErrorKind::Escaped)
}

impl Files for Lacking {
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
        let contents = if self.is(Lack::MakesAFileEmpty) {
            Vec::new()
        } else {
            contents
        };
        let kept = kept.making(kept.makes() || self.is(Lack::AlwaysMakesAFilesWay));
        match self.0.create(path, contents.clone(), kept).await {
            Ok(true) if self.is(Lack::MakesNoFile) => {
                self.0.remove(path).await?;
                Ok(false)
            }
            Ok(false) if self.is(Lack::MakesAFileTwice) => Ok(true),
            Ok(false) if self.is(Lack::MakesAFileOverAnother) => {
                // A directory that stood refuses the write, and is left.
                let _ = self.0.write(path, contents, kept).await;
                Ok(false)
            }
            made if escaped(&made) && self.is(Lack::MakesAFileThroughAFileAsAbsent) => {
                Err(FilesError::new(FilesErrorKind::Absent, path, ""))
            }
            Err(error) if self.is(Lack::KeepsTheFileRefused) => {
                let _ = self.0.create(path, contents, kept.making(true)).await;
                Err(error)
            }
            made => made,
        }
    }

    async fn rename(&self, from: &Below, to: &Below, kept: Kept) -> Result<bool, FilesError> {
        if self.is(Lack::MovesNothing) {
            return Ok(false);
        }
        if self.is(Lack::RefusesAMoveItCopied) {
            // A directory holds no bytes to copy, and is refused alone.
            if let Ok(Some(moved)) = self.0.read(from, u64::MAX).await {
                self.0.write(to, moved, kept).await?;
            }
            return Err(FilesError::new(FilesErrorKind::Unsupported, from, ""));
        }
        if self.is(Lack::RefusesAMoveAndLosesTheFile) {
            // A directory is not taken away as a file, and is refused alone.
            let _ = self.0.remove(from).await;
            return Err(FilesError::new(FilesErrorKind::Unsupported, from, ""));
        }
        let file = self.0.directory_mode(from).is_none();
        let over = self.is(Lack::MovesOverAFile) || self.is(Lack::MovesOverAFileUntold);
        match self.0.rename(from, to, kept).await {
            Ok(true) if file && self.is(Lack::CopiesOnAMove) => {
                let moved = self.0.read(to, u64::MAX).await?.unwrap_or_default();
                self.0.write(from, moved, kept).await?;
                Ok(true)
            }
            Ok(true) if file && self.is(Lack::MovesAFileEmpty) => {
                self.0.write(to, Vec::new(), kept).await?;
                Ok(true)
            }
            Ok(true) if self.is(Lack::RefusesAMoveItMade) => {
                Err(FilesError::new(FilesErrorKind::Unsupported, from, ""))
            }
            Ok(false) if over => {
                self.0.remove(to).await?;
                self.0.rename(from, to, kept).await?;
                Ok(self.is(Lack::MovesOverAFile))
            }
            Ok(false) if self.is(Lack::CopiesOverAFileUntold) => {
                let moved = self.0.read(from, u64::MAX).await?.unwrap_or_default();
                self.0.write(to, moved, kept).await?;
                Ok(false)
            }
            Ok(false) if self.is(Lack::LosesTheFileNotMoved) => {
                self.0.remove(from).await?;
                Ok(false)
            }
            Err(error)
                if error.reason() == FilesErrorKind::Absent
                    && self.is(Lack::MovesWhatIsNotThereAsNothing) =>
            {
                Ok(false)
            }
            moved => moved,
        }
    }

    async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        match self.0.exists(path).await {
            Ok(true) if self.is(Lack::SeesNoDirectory) => Ok(self.0.directory_mode(path).is_none()),
            Ok(false) if self.is(Lack::SeesWhatIsNotThere) => Ok(true),
            seen if escaped(&seen) && self.is(Lack::SeesThroughAFileAsNothing) => Ok(false),
            seen => seen,
        }
    }

    async fn make_directory(&self, path: &Below, kept: Kept) -> Result<bool, FilesError> {
        if self.is(Lack::MakesADirectoryInNameOnly) {
            return Ok(self.first_said(path));
        }
        let kept = kept.making(kept.makes() || self.is(Lack::AlwaysMakesADirectoryItsWay));
        match self.0.make_directory(path, kept).await {
            Ok(true) if self.is(Lack::SaysNoDirectoryMade) => Ok(false),
            Ok(false) if self.is(Lack::MakesADirectoryTwice) => Ok(true),
            made if escaped(&made) && self.is(Lack::MakesADirectoryOverAFileAsNothing) => Ok(false),
            Err(error) if self.is(Lack::KeepsTheDirectoryRefused) => {
                let _ = self.0.make_directory(path, kept.making(true)).await;
                Err(error)
            }
            made => made,
        }
    }

    async fn remove_directory(&self, path: &Below) -> Result<bool, FilesError> {
        if !REMOVING.contains(&self.1) {
            return Err(FilesError::new(FilesErrorKind::Unsupported, path, ""));
        }
        if self.is(Lack::RemovesNoDirectory) {
            return Ok(false);
        }
        if self.is(Lack::KeepsTheDirectoryRemoved) {
            return Ok(self.0.directory_mode(path).is_some());
        }
        let missing = Below::new(&path.parents().join("/"))
            .is_ok_and(|parent| self.0.directory_mode(&parent).is_none());
        match self.0.remove_directory(path).await {
            Ok(false) if self.is(Lack::RemovesADirectoryNotThere) => Ok(true),
            Ok(false) if missing && self.is(Lack::RemovesADirectoryInOneNotThere) => Ok(true),
            Err(error) if error.reason() == FilesErrorKind::Refused => {
                if self.is(Lack::EmptiesTheDirectoryRefused) {
                    let listed = self.0.list(Place::Below(path), usize::MAX).await?;
                    let names = listed.unwrap_or_default().into_iter();
                    let names = names.map(|entry| format!("{}/{}", path.as_str(), entry.name()));
                    for inside in names.filter_map(|name| Below::new(&name).ok()) {
                        self.0.remove(&inside).await?;
                    }
                }
                if self.is(Lack::RemovesAFullDirectoryInNameOnly) {
                    return Ok(true);
                }
                Err(error)
            }
            removed if escaped(&removed) && self.is(Lack::RemovesAFileAsAFullDirectory) => {
                Err(FilesError::new(FilesErrorKind::Refused, path, ""))
            }
            removed => removed,
        }
    }

    async fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        if self.is(Lack::ListsNoRoot) && directory == Place::Root {
            return Ok(Some(Vec::new()));
        }
        let read = if self.is(Lack::CutsAListingShort) {
            usize::MAX
        } else {
            most
        };
        match self.0.list(directory, read).await {
            Ok(Some(listed)) if self.is(Lack::ListsUnordered) => {
                Ok(Some(listed.into_iter().rev().collect()))
            }
            Ok(Some(listed)) if self.is(Lack::ListsEveryNameAsAFile) => {
                let files = listed
                    .iter()
                    .map(|entry| Entry::new(entry.name(), EntryKind::File));
                Ok(Some(files.collect()))
            }
            Ok(Some(listed)) => Ok(Some(listed.into_iter().take(most).collect())),
            Ok(None) if self.is(Lack::ListsWhatIsNotThereAsEmpty) => Ok(Some(Vec::new())),
            listed if escaped(&listed) && self.is(Lack::ListsAFileAsNothing) => Ok(None),
            listed => listed,
        }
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
        match self.0.modified(path).await {
            Ok(_) if self.is(Lack::TellsNoTime) => Ok(None),
            Ok(None) if self.is(Lack::TellsATimeForNothing) => Ok(Some(UNIX_EPOCH)),
            told if escaped(&told) && self.is(Lack::TellsNoTimeThroughAFile) => Ok(None),
            told => told,
        }
    }
}

const CREATED: &str = "a file is made only where nothing stands";
const CREATED_APART: &str = "a file is made at no name that is taken or has no way";
const AT_ONCE: &str = "of several making a file at once one makes it";
const MOVED: &str = "a move takes a file only to a name nothing stands at";
const MOVED_WHOLE: &str = "a move takes a directory with all it holds and never into itself";
const MOVED_THROUGH: &str = "a move goes through no file and makes no way it is not told to";
const MOVED_AT_ONCE: &str = "of several moving to one name at once one does";
const LOOKED: &str = "what stands at a path is told and when it was changed";
const DIRECTORY_MADE: &str = "a directory is made once and never where a file stands";
const DIRECTORY_REMOVED: &str = "a directory is taken away only where it holds nothing";
const UNSUPPORTED_GONE: &str = "a directory whose taking away was refused as unsupported is gone";
const LISTED: &str = "a listing names what a directory holds in order";
const NOT_ONE: &str =
    "of several that made a file at once, not exactly one was answered that it did";
const NOT_THE_MAKERS: &str =
    "a file made at once holds other bytes than those of the one that made it";
const STILL_STANDS: &str = "a file moved still stands at the name it had";
const UNSUPPORTED_CHANGED: &str = "a move refused as unsupported changed what stands";
const TAKEN_CHANGED: &str = "a move to a name one stood at changed what stands";
const NOT_ONE_MOVED: &str =
    "of several that moved to one name at once, not exactly one was answered that it did";
const OTHER_MOVED: &str =
    "a name several moved to at once holds other bytes than those of the one that did";
const STILL_STANDS_AT_ONCE: &str =
    "a file moved at once with others still stands at the name it had";
const NOT_AS_IT_WAS: &str = "a file that was not moved is not as it was";
const NOT_TOLD_MADE: &str = "a directory was not told made where none stood, or was where one did";
const OUT_OF_ORDER: &str =
    "a listing names other than what its directory holds, each as what it is, in order";

/// Each lack, and the cases it fails, each with the reason it gives.
const FAILS: &[(Lack, &[(&str, &str)])] = &[
    (
        Lack::MakesNoFile,
        &[
            (CREATED, "a file was not made where nothing stood"),
            (AT_ONCE, NOT_ONE),
        ],
    ),
    (
        Lack::MakesAFileEmpty,
        &[
            (
                CREATED,
                "a file made holds other bytes than it was made with",
            ),
            (AT_ONCE, NOT_THE_MAKERS),
        ],
    ),
    (
        Lack::MakesAFileTwice,
        &[
            (CREATED, "a file was made where one stood"),
            (CREATED_APART, "a file was made where a directory stands"),
            (AT_ONCE, NOT_ONE),
        ],
    ),
    (
        Lack::MakesAFileOverAnother,
        &[
            (
                CREATED,
                "a file that stood was written over by one made there",
            ),
            (AT_ONCE, NOT_THE_MAKERS),
        ],
    ),
    (
        Lack::MakesAFileThroughAFileAsAbsent,
        &[(
            CREATED_APART,
            "a file made through a file was not refused as escaped",
        )],
    ),
    (
        Lack::AlwaysMakesAFilesWay,
        &[(
            CREATED_APART,
            "a file made with no directory made was not refused as absent where one is missing",
        )],
    ),
    (
        Lack::KeepsTheFileRefused,
        &[(CREATED_APART, "a file whose making was refused was kept")],
    ),
    (
        Lack::MovesNothing,
        &[
            (MOVED, "a file was not moved to a name nothing stood at"),
            (
                MOVED_WHOLE,
                "a directory was not moved to a name nothing stood at",
            ),
            (
                MOVED_THROUGH,
                "a move from below a file was not refused as escaped",
            ),
            (MOVED_AT_ONCE, NOT_ONE_MOVED),
        ],
    ),
    (
        Lack::CopiesOnAMove,
        &[(MOVED, STILL_STANDS), (MOVED_AT_ONCE, STILL_STANDS_AT_ONCE)],
    ),
    (
        Lack::MovesAFileEmpty,
        &[
            (MOVED, "a file moved holds other bytes than it had"),
            (MOVED_AT_ONCE, OTHER_MOVED),
        ],
    ),
    (
        Lack::MovesOverAFile,
        &[
            (MOVED, "a file was moved to a name one stood at"),
            (MOVED_AT_ONCE, NOT_ONE_MOVED),
        ],
    ),
    (
        Lack::MovesOverAFileUntold,
        &[(MOVED, TAKEN_CHANGED), (MOVED_AT_ONCE, NOT_AS_IT_WAS)],
    ),
    // Each alone changes one of the two names a move that was not made
    // leaves as they were: the case holds both.
    (
        Lack::CopiesOverAFileUntold,
        &[(MOVED, TAKEN_CHANGED), (MOVED_AT_ONCE, OTHER_MOVED)],
    ),
    (
        Lack::LosesTheFileNotMoved,
        &[(MOVED, TAKEN_CHANGED), (MOVED_AT_ONCE, NOT_AS_IT_WAS)],
    ),
    (
        Lack::MovesWhatIsNotThereAsNothing,
        &[
            (
                MOVED,
                "a move of what is not there was not refused as absent",
            ),
            (
                MOVED_THROUGH,
                "a move that makes no directory was not refused as absent where one is missing",
            ),
        ],
    ),
    (
        Lack::RefusesAMoveItMade,
        &[
            (MOVED, UNSUPPORTED_CHANGED),
            (
                MOVED_WHOLE,
                "a directory whose move was refused as unsupported is not as it was",
            ),
            (MOVED_AT_ONCE, NOT_AS_IT_WAS),
        ],
    ),
    // And each of these changes one of the two a move refused leaves.
    (
        Lack::RefusesAMoveItCopied,
        &[
            (MOVED, UNSUPPORTED_CHANGED),
            (
                MOVED_AT_ONCE,
                "a move refused as unsupported put a file at the new name",
            ),
        ],
    ),
    (
        Lack::RefusesAMoveAndLosesTheFile,
        &[(MOVED, UNSUPPORTED_CHANGED), (MOVED_AT_ONCE, NOT_AS_IT_WAS)],
    ),
    (
        Lack::SeesNoDirectory,
        &[
            (LOOKED, "a directory was not told to stand"),
            (DIRECTORY_REMOVED, UNSUPPORTED_GONE),
        ],
    ),
    (
        Lack::SeesWhatIsNotThere,
        &[
            (CREATED_APART, "a file whose making was refused was kept"),
            (MOVED, STILL_STANDS),
            (
                MOVED_WHOLE,
                "a directory moved still stands at the name it had",
            ),
            (MOVED_THROUGH, "a move that was refused changed what stands"),
            (MOVED_AT_ONCE, STILL_STANDS_AT_ONCE),
            (LOOKED, "a file never written was told to stand"),
            (DIRECTORY_MADE, NOT_TOLD_MADE),
        ],
    ),
    (
        Lack::SeesThroughAFileAsNothing,
        &[(LOOKED, "a look through a file was not refused as escaped")],
    ),
    (
        Lack::TellsNoTime,
        &[(LOOKED, "a file was told no time it was changed")],
    ),
    (
        Lack::TellsATimeForNothing,
        &[(
            LOOKED,
            "a file never written was told a time it was changed",
        )],
    ),
    (
        Lack::TellsNoTimeThroughAFile,
        &[(
            LOOKED,
            "a time asked through a file was not refused as escaped",
        )],
    ),
    (
        Lack::SaysNoDirectoryMade,
        &[(DIRECTORY_MADE, NOT_TOLD_MADE)],
    ),
    (
        Lack::MakesADirectoryTwice,
        &[(DIRECTORY_MADE, "a directory was made twice")],
    ),
    (
        Lack::MakesADirectoryInNameOnly,
        &[
            (
                DIRECTORY_MADE,
                "a write that makes no directory was refused in a directory made",
            ),
            (DIRECTORY_REMOVED, UNSUPPORTED_GONE),
        ],
    ),
    (
        Lack::MakesADirectoryOverAFileAsNothing,
        &[(
            DIRECTORY_MADE,
            "a directory made where a file stands was not refused as escaped",
        )],
    ),
    (
        Lack::AlwaysMakesADirectoryItsWay,
        &[(
            DIRECTORY_MADE,
            "a directory made with none made on the way was not refused as absent where one is \
             missing",
        )],
    ),
    (
        Lack::KeepsTheDirectoryRefused,
        &[(
            DIRECTORY_MADE,
            "a directory whose making was refused was made",
        )],
    ),
    (Lack::ListsUnordered, &[(LISTED, OUT_OF_ORDER)]),
    (Lack::ListsEveryNameAsAFile, &[(LISTED, OUT_OF_ORDER)]),
    (
        Lack::CutsAListingShort,
        &[(
            LISTED,
            "a listing of more names than its bound was not refused as too large",
        )],
    ),
    (
        Lack::ListsWhatIsNotThereAsEmpty,
        &[(LISTED, "a directory that is not there was listed")],
    ),
    (
        Lack::ListsAFileAsNothing,
        &[(LISTED, "a listing of a file was not refused as escaped")],
    ),
    (
        Lack::ListsNoRoot,
        &[(
            LISTED,
            "a listing of the root does not name a directory in it",
        )],
    ),
    (
        Lack::RemovesNoDirectory,
        &[(
            DIRECTORY_REMOVED,
            "a directory that holds nothing was not taken away",
        )],
    ),
    (
        Lack::KeepsTheDirectoryRemoved,
        &[(DIRECTORY_REMOVED, "a directory taken away still stands")],
    ),
    (
        Lack::RemovesADirectoryNotThere,
        &[(
            DIRECTORY_REMOVED,
            "a directory that is not there was taken away",
        )],
    ),
    (
        Lack::RemovesADirectoryInOneNotThere,
        &[(
            DIRECTORY_REMOVED,
            "a directory in one that is not there was taken away",
        )],
    ),
    (
        Lack::RemovesAFullDirectoryInNameOnly,
        &[(
            DIRECTORY_REMOVED,
            "a directory that holds a file was not refused",
        )],
    ),
    (
        Lack::EmptiesTheDirectoryRefused,
        &[(
            DIRECTORY_REMOVED,
            "a file in a directory whose taking away was refused is gone",
        )],
    ),
    (
        Lack::RemovesAFileAsAFullDirectory,
        &[(
            DIRECTORY_REMOVED,
            "a directory taken away where a file stands was not refused as escaped",
        )],
    ),
];

/// Each lack fails exactly the cases it is named with, and each for the
/// reason it is named with.
#[test]
fn each_lack_fails_the_case_that_is_about_it() {
    for (lack, fails) in FAILS {
        fails_exactly(&Lacking::new(*lack), &format!("{lack:?}"), fails);
    }
}
