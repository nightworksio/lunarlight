//! Files that walk below a directory wrong.

use std::sync::Mutex;
use std::time::SystemTime;

use super::super::*;
use super::fails_exactly;
use crate::FakeFiles;

/// One way the files below a directory are walked wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stray {
    /// It names the files of a page the last first.
    WalksUnordered,
    /// It names every file as something that is neither a file nor a
    /// directory.
    NamesEveryFileAsOther,
    /// It gives a cursor with a page that is not full, as one that goes on
    /// after the last file.
    GoesOnAfterTheLast,
    /// It walks below the directories of a directory it is asked to walk
    /// alone.
    WalksDeepAlways,
    /// It walks a directory that is not there as an empty one.
    WalksWhatIsNotThereAsEmpty,
    /// It answers nothing for the walk of a file, rather than refusing.
    WalksAFileAsNothing,
    /// It walks no root.
    WalksNoRoot,
    /// It gives no cursor, whatever is left.
    GivesNoCursor,
    /// It starts over where it is handed a cursor it never gave.
    TakesACursorItNeverGave,
    /// It starts over where it is handed a cursor it gave for another
    /// directory.
    TakesACursorOfAnotherDirectory,
    /// It starts over where it is handed, for a directory, a cursor it
    /// gave for one below it.
    TakesACursorOfADirectoryBelow,
    /// It names twice as many files a page as it is asked for.
    DoublesAPage,
    /// It answers an empty page and the cursor it was handed, where it is
    /// to go on after one.
    StallsAfterACursor,
    /// It goes as deep as there are directories.
    WalksPastItsDepth,
    /// It stops a level above where it is told to.
    StopsALevelShort,
    /// It names as many files as there are.
    WalksPastItsBound,
    /// It refuses the last file its bound takes.
    TakesAFileFewer,
    /// It counts the files of each page from nothing.
    CountsEachPageAnew,
    /// It goes into the directories the walk names.
    GoesIntoWhatIsNamed,
    /// It goes into the directories the walk's rule passes over.
    GoesIntoWhatARulePassesOver,
    /// It starts over where it is handed a cursor it gave for a walk of
    /// another rule.
    TakesACursorOfAnotherRule,
}

/// Files in memory that walk astray in one way, and the cursors it gave.
struct Astray(FakeFiles, Stray, Mutex<Vec<String>>);

impl Astray {
    fn new(stray: Stray) -> Self {
        Self(FakeFiles::new(), stray, Mutex::default())
    }

    fn is(&self, stray: Stray) -> bool {
        self.1 == stray
    }

    /// Whether it gave `cursor`.
    fn gave(&self, cursor: &Cursor) -> bool {
        let gave = self.2.lock().unwrap();
        gave.iter().any(|text| text == cursor.as_str())
    }

    /// The walk it makes of `walk`, asked to go on after `after`.
    fn bent<'w>(&self, walk: Walk<'w>, after: &Cursor) -> Walk<'w> {
        match self.1 {
            Stray::WalksDeepAlways if !walk.is_deep() => {
                Walk::deep().at_most(walk.most()).by(walk.page())
            }
            Stray::DoublesAPage => walk.by(walk.page().saturating_mul(2)),
            Stray::WalksPastItsDepth => walk.within_depth(usize::MAX),
            Stray::StopsALevelShort => walk.within_depth(walk.depth().saturating_sub(1)),
            Stray::WalksPastItsBound => walk.at_most(usize::MAX),
            Stray::TakesAFileFewer => walk.at_most(walk.most().saturating_sub(1)),
            Stray::GoesIntoWhatIsNamed => walk.passing_over(&[]),
            Stray::GoesIntoWhatARulePassesOver if walk.is_deep() => Walk::deep()
                .within_depth(walk.depth())
                .at_most(walk.most())
                .by(walk.page())
                .passing_over(walk.passed_over()),
            Stray::CountsEachPageAnew if !after.is_start() => walk.at_most(usize::MAX),
            _ => walk,
        }
    }

    /// Whether it starts over at `after`, a cursor that was refused for
    /// a walk of `directory`.
    fn takes(&self, directory: Place<'_>, walk: Walk, after: &Cursor) -> bool {
        // The suite walks a directory three names down, and the one above.
        let above = directory.segments().len() == 2;
        match self.1 {
            Stray::TakesACursorItNeverGave => !self.gave(after),
            Stray::TakesACursorOfAnotherDirectory => walk.is_deep() && self.gave(after) && !above,
            Stray::TakesACursorOfADirectoryBelow => above && self.gave(after),
            Stray::TakesACursorOfAnotherRule => walk.passed_over_by().is_some(),
            _ => false,
        }
    }

    /// The page it makes of `page`, which it was asked for as `walk` after
    /// `after`.
    fn strayed(&self, page: Walked, walk: Walk, after: &Cursor) -> Walked {
        let (mut found, mut next) = page.into_parts();
        match self.1 {
            Stray::WalksUnordered => found.reverse(),
            Stray::NamesEveryFileAsOther => {
                let other = |found: Found| Found::new(found.into_path(), EntryKind::Other);
                found = found.into_iter().map(other).collect();
            }
            Stray::GivesNoCursor => next = None,
            Stray::GoesOnAfterTheLast if next.is_none() && found.len() < walk.page() => {
                next = Some(Cursor::new("more"));
            }
            Stray::StallsAfterACursor if !after.is_start() => {
                found.clear();
                next = Some(after.clone());
            }
            _ => {}
        }
        if let Some(next) = &next {
            self.2.lock().unwrap().push(next.as_str().to_owned());
        }
        Walked::new(found, next)
    }
}

impl Files for Astray {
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
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        if self.is(Stray::WalksNoRoot) && directory == Place::Root {
            return Ok(None);
        }
        let asked = self.bent(walk, after);
        let walked = match self.0.walk(directory, asked, after).await {
            Err(error)
                if error.reason() == FilesErrorKind::BadCursor
                    && self.takes(directory, walk, after) =>
            {
                self.0.walk(directory, asked, &Cursor::start()).await
            }
            walked => walked,
        };
        match walked {
            Ok(None) if self.is(Stray::WalksWhatIsNotThereAsEmpty) => {
                Ok(Some(Walked::new(Vec::new(), None)))
            }
            walked
                if refused(&walked, FilesErrorKind::Escaped)
                    && self.is(Stray::WalksAFileAsNothing) =>
            {
                Ok(None)
            }
            Ok(Some(page)) => Ok(Some(self.strayed(page, asked, after))),
            walked => walked,
        }
    }

    async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        self.0.modified(path).await
    }
}

const WALKED: &str = "a walk names the files below a directory in the order of their paths";
const PAGED: &str = "a walk goes on a page at a time after the cursor of the page before";
const BOUNDED: &str = "a walk goes no deeper and names no more files than it is bound to";
const OTHER_FILES: &str = "a walk names other than the files below its directory, each by its path from the root, \
     in the order of the bytes of the paths, or goes on after the last";
const PASSED: &str = "a walk passes over the directories it names and those its rule does";
const WENT_IN: &str =
    "a walk went into a directory it was to pass over, or left out a file that is in none";
const OTHER_RULE: &str =
    "a cursor of a walk was taken by one that passes over directories by another rule";
const NOT_COUNTED: &str = "the files of the pages before were not counted in the bound of a walk";

/// Each way to walk astray, with the cases it fails and why.
const FAILS: &[(Stray, &[(&str, &str)])] = &[
    (
        Stray::WalksUnordered,
        &[
            (WALKED, OTHER_FILES),
            (
                PAGED,
                "a walk a page at a time names other than the files below its directory, in order",
            ),
            (PASSED, WENT_IN),
        ],
    ),
    (
        Stray::NamesEveryFileAsOther,
        &[(WALKED, OTHER_FILES), (PASSED, WENT_IN)],
    ),
    (Stray::GoesOnAfterTheLast, &[(WALKED, OTHER_FILES)]),
    (
        Stray::WalksDeepAlways,
        &[
            (
                WALKED,
                "a walk of a directory alone names other than the files in it, in order",
            ),
            (
                PAGED,
                "a cursor of a walk that goes deep was taken by one of the directory alone",
            ),
        ],
    ),
    (
        Stray::WalksWhatIsNotThereAsEmpty,
        &[(WALKED, "a directory that is not there was walked")],
    ),
    (
        Stray::WalksAFileAsNothing,
        &[(WALKED, "a walk of a file was not refused as escaped")],
    ),
    (
        Stray::WalksNoRoot,
        &[(
            WALKED,
            "a walk of the root alone was of no directory, or names what is not in it",
        )],
    ),
    (
        Stray::GivesNoCursor,
        &[
            (
                PAGED,
                "a page with more files after it gave no cursor to go on after",
            ),
            (BOUNDED, NOT_COUNTED),
            (
                PASSED,
                "a page of a walk that passes over directories gave no cursor to go on after",
            ),
        ],
    ),
    (
        Stray::TakesACursorItNeverGave,
        &[(
            PAGED,
            "a cursor that was changed was not refused as a bad cursor",
        )],
    ),
    (
        Stray::TakesACursorOfAnotherDirectory,
        &[
            (
                PAGED,
                "a cursor of a walk of another directory was not refused as a bad cursor",
            ),
            (PASSED, OTHER_RULE),
        ],
    ),
    (
        Stray::TakesACursorOfADirectoryBelow,
        &[(
            PAGED,
            "a cursor of a walk of a directory was taken by a walk of the directory above it",
        )],
    ),
    (
        Stray::DoublesAPage,
        &[
            (PAGED, "a page names more files than it takes"),
            (BOUNDED, NOT_COUNTED),
        ],
    ),
    (
        Stray::StallsAfterACursor,
        &[(
            PAGED,
            "a walk did not end within as many pages as it has files",
        )],
    ),
    (
        Stray::WalksPastItsDepth,
        &[(
            BOUNDED,
            "a walk that met a directory as deep as it goes was not refused as too deep",
        )],
    ),
    (
        Stray::StopsALevelShort,
        &[
            (
                BOUNDED,
                "a walk that goes as deep as its files lie names other than every file",
            ),
            (PASSED, WENT_IN),
        ],
    ),
    (
        Stray::WalksPastItsBound,
        &[(
            BOUNDED,
            "a walk of more files than its bound was not refused as too large",
        )],
    ),
    (
        Stray::TakesAFileFewer,
        &[(
            BOUNDED,
            "a walk of as many files as its bound names other than every file",
        )],
    ),
    (Stray::CountsEachPageAnew, &[(BOUNDED, NOT_COUNTED)]),
    (Stray::GoesIntoWhatIsNamed, &[(PASSED, WENT_IN)]),
    (Stray::GoesIntoWhatARulePassesOver, &[(PASSED, WENT_IN)]),
    (Stray::TakesACursorOfAnotherRule, &[(PASSED, OTHER_RULE)]),
];

/// Each way to walk astray fails exactly the cases it is named with, and
/// each for the reason it is named with.
#[test]
fn each_way_astray_fails_the_case_that_is_about_it() {
    for (stray, fails) in FAILS {
        fails_exactly(&Astray::new(*stray), &format!("{stray:?}"), fails);
    }
}

#[test]
fn a_cursor_changed_is_another_text_of_the_same_length() {
    for (given, made) in [("a0", "a1"), ("a1", "a0"), ("ab", "a0"), ("", "0")] {
        assert_eq!(changed(&Cursor::new(given)), Cursor::new(made), "{given}");
    }
}
