use std::sync::atomic::{AtomicU64, Ordering};

use lunarlight_files::Opened;

use super::*;
use crate::FakeFiles;
use crate::conformance::staged::tests::Slipped;
use crate::conformance::tests::fails_exactly;
use crate::testing::finished;

/// One way files read a piece at a time are written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slip {
    /// It reads one byte more than it is asked for.
    ReadsOneMore,
    /// It never reads the last byte.
    LeavesOutTheLast,
    /// It reads nothing at all.
    ReadsNothing,
    /// It says a file is a byte longer than it is.
    SaysItIsLonger,
    /// Its tag is a weak one.
    TagsWeakly,
    /// It does not say when a file was changed.
    TellsNoTime,
    /// It tags each opening of a file, and not each version.
    TagsEachOpening,
    /// It has one tag for every version.
    TagsAlike,
    /// It has this tag, which is none.
    TagsWith(&'static str),
    /// It reads whatever is at the path by then.
    ReadsOnInTheNew,
    /// It refuses a file that was replaced as the platform refuses one.
    RefusesTheReplaced,
    /// It opens an empty file for one that is not there.
    OpensNothing,
    /// The same, where the directory it would stand in is there.
    OpensNothingBesideAnother,
    /// It answers that a directory is no file, and refuses nothing.
    PassesOverADirectory,
}

/// A file opened by files that slip.
struct SlippedFile {
    opened: Box<dyn DynOpened>,
    files: FakeFiles,
    path: Below,
    slip: Slip,
    /// Which opening it is of all of the test's.
    opening: u64,
}

impl Opened for SlippedFile {
    fn version(&self) -> Version {
        let version = self.opened.version_erased();
        match self.slip {
            Slip::SaysItIsLonger => Version {
                length: version.length.saturating_add(1),
                ..version
            },
            Slip::TagsWeakly => Version {
                tag: format!("W/{}", version.tag),
                ..version
            },
            Slip::TellsNoTime => Version {
                modified: None,
                ..version
            },
            Slip::TagsEachOpening => Version {
                tag: format!("\"{}\"", self.opening),
                ..version
            },
            Slip::TagsAlike => Version {
                tag: "\"alike\"".to_owned(),
                ..version
            },
            Slip::TagsWith(tag) => Version {
                tag: tag.to_owned(),
                ..version
            },
            _ => version,
        }
    }

    async fn read(&mut self, first: u64, most: u64) -> Result<Vec<u8>, FilesError> {
        let most = match self.slip {
            Slip::ReadsOneMore => most.saturating_add(1),
            Slip::LeavesOutTheLast => {
                let last = self.opened.version_erased().length.saturating_sub(1);
                most.min(last.saturating_sub(first))
            }
            Slip::ReadsNothing => 0,
            _ => most,
        };
        if self.slip == Slip::ReadsOnInTheNew
            && let Some(new) = self.files.open(&self.path).await?
        {
            self.opened = new;
        }
        let read = self.opened.read_boxed(first, most).await;
        read.map_err(|error| match error.reason() {
            FilesErrorKind::Changed if self.slip == Slip::RefusesTheReplaced => {
                FilesError::new(FilesErrorKind::Refused, &self.path, "")
            }
            _ => error,
        })
    }
}

/// How many files the tests opened.
static OPENINGS: AtomicU64 = AtomicU64::new(0);

impl OpenedFiles for Slipped<Slip> {
    async fn open(&self, path: &Below) -> Result<Option<Box<dyn DynOpened>>, FilesError> {
        let opened = match self.files.open(path).await {
            Err(_) if self.slip == Slip::PassesOverADirectory => return Ok(None),
            opened => opened?,
        };
        let beside = Below::new(&path.parents().join("/"))
            .is_ok_and(|parent| self.files.directory_mode(&parent).is_some());
        let makes_one_up = self.slip == Slip::OpensNothing
            || (self.slip == Slip::OpensNothingBesideAnother && beside);
        let opened = match opened {
            None if makes_one_up => {
                let empty = Below::new("empty").unwrap();
                self.files.write(&empty, vec![], Kept::PRIVATE).await?;
                self.files.open(&empty).await?
            }
            opened => opened,
        };
        Ok(opened.map(|opened| {
            Box::new(SlippedFile {
                opened,
                files: self.files.clone(),
                path: path.clone(),
                slip: self.slip,
                opening: OPENINGS.fetch_add(1, Ordering::SeqCst),
            }) as Box<dyn DynOpened>
        }))
    }
}

const WHOLE: &str = "a file opened is read whole in its pieces";
const ANY: &str = "a file opened is read from any byte and not past its end";
const VERSION: &str = "a file opened tells its version by a strong tag";
const REPLACED: &str = "a file replaced as it is read is never joined with the new one";
const NOTHING: &str = "what is not there is not opened and a directory is refused";
const NOT_THE_FILE: &str = "the pieces of a file are not the file";
const ANOTHER_BYTE: &str = "a file was read from another byte than the one asked for";
const NOT_STRONG: &str = "a tag is not written as a strong one is";

/// Each slip, and the cases it fails, each with the reason it gives.
const FAILS: &[(Slip, &[(&str, &str)])] = &[
    (
        Slip::ReadsOneMore,
        &[
            (WHOLE, "more was read than was asked for"),
            (ANY, "a read of nothing read something"),
        ],
    ),
    (
        Slip::LeavesOutTheLast,
        &[(WHOLE, NOT_THE_FILE), (ANY, ANOTHER_BYTE)],
    ),
    (
        Slip::ReadsNothing,
        &[
            (WHOLE, NOT_THE_FILE),
            (ANY, ANOTHER_BYTE),
            (REPLACED, "nothing was read of a file that holds some"),
        ],
    ),
    (
        Slip::SaysItIsLonger,
        &[(VERSION, "a file is said to be of another length")],
    ),
    (Slip::TagsWeakly, &[(VERSION, NOT_STRONG)]),
    (Slip::TagsWith("\"\""), &[(VERSION, NOT_STRONG)]),
    (Slip::TagsWith("\"a b\""), &[(VERSION, NOT_STRONG)]),
    (Slip::TagsWith("\"a\"b\""), &[(VERSION, NOT_STRONG)]),
    (
        Slip::TellsNoTime,
        &[(
            VERSION,
            "a file opened tells another time than the one it was changed at",
        )],
    ),
    (
        Slip::TagsEachOpening,
        &[(VERSION, "one version of a file has two tags")],
    ),
    (
        Slip::TagsAlike,
        &[(VERSION, "two versions of a file have one tag")],
    ),
    (
        Slip::ReadsOnInTheNew,
        &[(
            REPLACED,
            "a file replaced as it was read was joined with the new one",
        )],
    ),
    (
        Slip::RefusesTheReplaced,
        &[(
            REPLACED,
            "a file replaced as it was read is refused for another reason",
        )],
    ),
    (
        Slip::OpensNothing,
        &[(NOTHING, "a file that is not there was opened")],
    ),
    (
        Slip::OpensNothingBesideAnother,
        &[(
            NOTHING,
            "a file that is not there was opened beside one that is",
        )],
    ),
    (
        Slip::PassesOverADirectory,
        &[(NOTHING, "a directory was opened as a file")],
    ),
];

#[test]
fn each_slip_fails_the_case_that_is_about_it() {
    for (slip, fails) in FAILS {
        let ran = finished(opened_conformance().run(&Slipped::new(*slip)));
        fails_exactly(ran, &format!("{slip:?}"), fails);
    }
}
