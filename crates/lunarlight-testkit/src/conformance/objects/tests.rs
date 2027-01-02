use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};

use lunarlight_files::{PartedObjects, RangedObjects, Unfinished, Version};

use super::*;
use crate::FakeObjects;
use crate::testing::finished;

/// One way a store of objects is written wrong, and the ways one may differ
/// and pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// It says no object is there.
    SeesNothing,
    /// It says an object is at every key.
    SeesWhatIsNotThere,
    /// It leaves the last byte off what it reads.
    ReadsShort,
    /// It reads an object whatever the bound.
    ReadsPastItsBound,
    /// It takes an empty object for none.
    ReadsNoEmptyObject,
    /// It answers an empty object at a key that holds none.
    AnswersForNothing,
    /// It tells a time for an object that is not there.
    TellsATimeForNothing,
    /// It refuses to delete what is not there.
    DeletesNoNothing,
    /// It puts nothing where an object is, and says it did.
    KeepsTheOld,
    /// It keeps what it says it deleted.
    KeepsTheDeleted,
    /// It keeps nothing put at a key that ends in a slash.
    LosesWhatEndsInASlash,
    /// It takes away what is below a key that ends in a slash as one is put.
    LosesWhatIsBelowASlash,
    /// It deletes what is below a key that ends in a slash with it.
    DeletesBelowASlash,
    /// It puts over what is there, asked to put only where nothing is.
    PutsOver,
    /// It puts nothing, asked to put only where nothing is, and says so.
    PutsNothingWhereAbsent,
    /// It puts an empty object, asked to put only where nothing is.
    PutsAnEmptyWhereAbsent,
    /// It puts an object and refuses to as what it has no step for.
    RefusesAPutItMade,
    /// It tells no time, and does not say it cannot.
    TellsNoTime,
    /// Each time it tells is earlier than the one before.
    TellsATimeThatGoesBack,
    /// It names keys out of order.
    NamesUnordered,
    /// It names every key beside those a prefix is of.
    WidensThePrefix,
    /// It names the key it is asked to go on after.
    NamesTheKeyAfter,
    /// It starts over after what is no key.
    StartsOverAfterNoKey,
    /// It names a key where none begins with the prefix.
    NamesWhatIsNotThere,
    /// It names a prefix, asked to go deep.
    NamesAPrefixGoingDeep,
    /// It says there is more, and never that it is done.
    NeverEnds,
    /// It goes deep whatever it is asked.
    GoesDeepAlways,
    /// It names no prefix.
    NamesNoPrefix,
    /// It starts over after a prefix.
    StartsOverAfterAPrefix,
    /// It names the prefix `a/` among those below it.
    NamesThePrefixBelowItself,
    /// It names nothing below the prefix `a/`.
    NamesNothingBelowAPrefix,
    /// It tells of an object that is not there.
    TellsOfNothing,
    /// It tells of no object.
    TellsOfNone,
    /// It tells another length.
    TellsAnotherLength,
    /// It tells one object by another tag each time.
    TellsTwoTags,
    /// It tells every object by one tag.
    TellsOneTag,
    /// It reads in pieces of nothing.
    PiecesOfNothing,
    /// It leaves the last byte off a piece.
    PiecesShort,
    /// It reads a byte after a piece.
    PiecesLong,
    /// It reads a piece from the first byte, whichever is asked for.
    PiecesFromTheStart,
    /// It reads a piece of whichever object is there.
    PiecesOfAnyObject,
    /// It refuses a piece of an object that is gone as the store does.
    PiecesOfNoneAsRefused,
    /// It shows a part before the parts are joined.
    ShowsAPart,
    /// It joins the parts as nothing.
    JoinsNothing,
    /// It says it let go of an upload, and keeps it.
    KeepsTheUpload,
    /// It says it joined what it did not.
    JoinsInNameOnly,
    /// It deletes the object as it lets go of an upload.
    LetsGoOfTheObject,
    /// It deletes the object as it refuses a join.
    LosesTheObjectOfARefusedJoin,
    /// It names no upload as unfinished, and does not say it cannot.
    NamesNoUpload,
    /// It names an upload under another key.
    NamesAnUploadElsewhere,
    /// It names an upload as another.
    NamesAnotherUpload,
    /// It starts over after an upload.
    NamesAnUploadAgain,
    /// It goes on naming an upload that is gone.
    NamesAnUploadThatIsGone,
    /// It has no put that what is there refuses, tells no time, and names
    /// neither keys nor uploads, and says so of each, as it may.
    HasTheLeast,
    /// Its clock is so coarse that every time it tells is the same.
    TellsOneTime,
}

/// A store in memory with one flaw, how often it was asked what its flaw
/// counts, and the uploads it named.
struct Bent {
    objects: FakeObjects,
    flaw: Flaw,
    asked: Mutex<u32>,
    named: Mutex<Vec<Unfinished>>,
}

impl Bent {
    fn new(flaw: Flaw) -> Self {
        Self {
            objects: FakeObjects::new().parting(64),
            flaw,
            asked: Mutex::default(),
            named: Mutex::default(),
        }
    }

    fn is(&self, flaw: Flaw) -> bool {
        self.flaw == flaw
    }

    /// A number that is one more each time it is asked.
    fn counted(&self) -> u32 {
        let mut asked = self.asked.lock().unwrap();
        *asked = asked.saturating_add(1);
        *asked
    }

    /// Takes away every object below `key`, and not the one at it.
    async fn sweep_below(&self, key: &str) -> Result<(), ObjectsError> {
        let below = |one: &String| one.starts_with(key) && one != key;
        for one in self.objects.keys().into_iter().filter(below) {
            self.objects.delete(&one).await?;
        }
        Ok(())
    }
}

/// The refusal of what it cannot do.
fn unable<T>() -> Result<T, ObjectsError> {
    Err(ObjectsError::unsupported("it has no such call"))
}

impl Objects for Bent {
    async fn get(&self, key: &str, most: u64) -> Result<Option<Vec<u8>>, ObjectsError> {
        let most = if self.is(Flaw::ReadsPastItsBound) {
            u64::MAX
        } else {
            most
        };
        let mut read = self.objects.get(key, most).await?;
        match (self.flaw, &mut read) {
            (Flaw::ReadsShort, Some(read)) => {
                read.pop();
            }
            (Flaw::ReadsNoEmptyObject, Some(held)) if held.is_empty() => return Ok(None),
            (Flaw::AnswersForNothing, None) => return Ok(Some(Vec::new())),
            _ => {}
        }
        Ok(read)
    }

    async fn exists(&self, key: &str) -> Result<bool, ObjectsError> {
        match self.flaw {
            Flaw::SeesNothing => Ok(false),
            Flaw::SeesWhatIsNotThere => Ok(true),
            _ => self.objects.exists(key).await,
        }
    }

    async fn put(&self, key: &str, contents: Vec<u8>) -> Result<(), ObjectsError> {
        if self.is(Flaw::KeepsTheOld) {
            self.objects.put_absent(key, contents).await?;
            return Ok(());
        }
        if key.ends_with('/') {
            if self.is(Flaw::LosesWhatEndsInASlash) {
                return Ok(());
            }
            if self.is(Flaw::LosesWhatIsBelowASlash) {
                self.sweep_below(key).await?;
            }
        }
        self.objects.put(key, contents).await
    }

    async fn put_absent(&self, key: &str, contents: Vec<u8>) -> Result<bool, ObjectsError> {
        match self.flaw {
            Flaw::PutsOver => {
                self.objects.put(key, contents).await?;
                Ok(true)
            }
            Flaw::PutsNothingWhereAbsent => Ok(false),
            Flaw::PutsAnEmptyWhereAbsent => self.objects.put_absent(key, Vec::new()).await,
            Flaw::RefusesAPutItMade => {
                self.objects.put(key, contents).await?;
                unable()
            }
            Flaw::HasTheLeast => unable(),
            _ => self.objects.put_absent(key, contents).await,
        }
    }

    async fn modified(&self, key: &str) -> Result<Option<SystemTime>, ObjectsError> {
        let told = self.objects.modified(key).await?;
        Ok(match self.flaw {
            Flaw::HasTheLeast => return unable(),
            Flaw::TellsNoTime => None,
            Flaw::TellsATimeForNothing => told.or(Some(UNIX_EPOCH)),
            Flaw::TellsOneTime => told.map(|_| UNIX_EPOCH),
            Flaw::TellsATimeThatGoesBack => {
                let back = Duration::from_secs(u64::from(self.counted()));
                told.and(UNIX_EPOCH.checked_sub(back))
            }
            _ => told,
        })
    }

    async fn delete(&self, key: &str) -> Result<(), ObjectsError> {
        if self.is(Flaw::KeepsTheDeleted) {
            return Ok(());
        }
        if self.is(Flaw::DeletesNoNothing) && !self.objects.exists(key).await? {
            return Err(ObjectsError::refused("no object is there"));
        }
        if self.is(Flaw::DeletesBelowASlash) && key.ends_with('/') {
            self.sweep_below(key).await?;
        }
        self.objects.delete(key).await
    }

    async fn list(&self, prefix: &str, after: &str, deep: bool) -> Result<Keys, ObjectsError> {
        let (mut prefix, mut after) = (prefix.to_owned(), after.to_owned());
        let held = self.objects.keys().contains(&after);
        match self.flaw {
            Flaw::HasTheLeast => return unable(),
            Flaw::WidensThePrefix => {
                prefix.truncate(prefix.rfind('/').map_or(0, |at| at.saturating_add(1)));
            }
            Flaw::NamesTheKeyAfter if held => {
                after.pop();
            }
            Flaw::StartsOverAfterNoKey if !held && !after.ends_with('/') => after.clear(),
            Flaw::StartsOverAfterAPrefix if after.ends_with('/') => after.clear(),
            _ => {}
        }
        let deep = deep || self.is(Flaw::GoesDeepAlways);
        let answer = self.objects.list(&prefix, &after, deep).await?;
        let (mut keys, mut prefixes) = (answer.keys().to_vec(), answer.prefixes().to_vec());
        let mut more = answer.more().map(str::to_owned);
        let below = prefix.ends_with("/a/");
        match self.flaw {
            Flaw::NamesUnordered => keys.reverse(),
            Flaw::NamesWhatIsNotThere if keys.is_empty() && prefixes.is_empty() => {
                keys.push(prefix);
            }
            Flaw::NamesAPrefixGoingDeep if deep => prefixes.push(prefix),
            Flaw::NeverEnds => more = Some(after),
            Flaw::NamesNoPrefix => prefixes.clear(),
            Flaw::NamesThePrefixBelowItself if below => prefixes.push(prefix),
            Flaw::NamesNothingBelowAPrefix if below => keys.clear(),
            _ => {}
        }
        Ok(Keys::new(keys, prefixes, more))
    }

    fn identity(&self) -> String {
        self.objects.identity()
    }
}

impl RangedObjects for Bent {
    fn piece_bytes(&self) -> u64 {
        if self.is(Flaw::PiecesOfNothing) {
            0
        } else {
            self.objects.piece_bytes()
        }
    }

    async fn stored(&self, key: &str) -> Result<Option<Version>, ObjectsError> {
        let mut stored = self.objects.stored(key).await?;
        if self.is(Flaw::TellsOfNone) {
            return Ok(None);
        }
        let Some(version) = &mut stored else {
            let nothing = Version {
                length: 0,
                tag: "\"none\"".to_owned(),
                modified: None,
            };
            return Ok(self.is(Flaw::TellsOfNothing).then_some(nothing));
        };
        match self.flaw {
            Flaw::TellsAnotherLength => {
                version.length = version.length.saturating_add(1);
            }
            Flaw::TellsTwoTags => version.tag = format!("\"{}\"", self.counted()),
            Flaw::TellsOneTag => "\"one\"".clone_into(&mut version.tag),
            _ => {}
        }
        Ok(stored)
    }

    async fn get_piece(
        &self,
        key: &str,
        tag: &str,
        first: u64,
        length: u64,
    ) -> Result<Vec<u8>, ObjectsError> {
        let there = self.objects.stored(key).await?;
        let (mut tag, mut first) = (tag.to_owned(), first);
        match (self.flaw, there) {
            (Flaw::PiecesOfAnyObject, Some(there)) => tag = there.tag,
            (Flaw::PiecesOfNoneAsRefused, None) => {
                return Err(ObjectsError::refused("no object is there"));
            }
            (Flaw::PiecesFromTheStart, _) => first = 0,
            _ => {}
        }
        let mut piece = self.objects.get_piece(key, &tag, first, length).await?;
        match self.flaw {
            Flaw::PiecesShort => {
                piece.pop();
            }
            Flaw::PiecesLong => piece.push(0),
            _ => {}
        }
        Ok(piece)
    }
}

impl PartedObjects for Bent {
    fn part_bytes(&self) -> usize {
        self.objects.part_bytes()
    }

    async fn begin(&self, key: &str) -> Result<String, ObjectsError> {
        self.objects.begin(key).await
    }

    async fn put_part(
        &self,
        key: &str,
        upload: &str,
        number: u16,
        contents: Vec<u8>,
    ) -> Result<String, ObjectsError> {
        if self.is(Flaw::ShowsAPart) {
            self.objects.hold(key, contents.clone());
        }
        self.objects.put_part(key, upload, number, contents).await
    }

    async fn join(&self, key: &str, upload: &str, tags: &[String]) -> Result<(), ObjectsError> {
        let joined = self.objects.join(key, upload, tags).await;
        match self.flaw {
            Flaw::JoinsNothing => self.objects.hold(key, Vec::new()),
            Flaw::JoinsInNameOnly => return Ok(()),
            Flaw::LosesTheObjectOfARefusedJoin if joined.is_err() => {
                self.objects.delete(key).await?;
            }
            _ => {}
        }
        joined
    }

    async fn let_go(&self, key: &str, upload: &str) -> Result<(), ObjectsError> {
        match self.flaw {
            Flaw::KeepsTheUpload => return Ok(()),
            Flaw::LetsGoOfTheObject => self.objects.delete(key).await?,
            _ => {}
        }
        self.objects.let_go(key, upload).await
    }

    async fn unfinished(
        &self,
        prefix: &str,
        after: Option<Unfinished>,
    ) -> Result<Vec<Unfinished>, ObjectsError> {
        let after = after.filter(|_| !self.is(Flaw::NamesAnUploadAgain));
        let goes_on = after.is_some();
        let mut left = self.objects.unfinished(prefix, after).await?;
        match self.flaw {
            Flaw::HasTheLeast => return unable(),
            Flaw::NamesNoUpload => left.clear(),
            Flaw::NamesAnUploadElsewhere => {
                for one in &mut left {
                    one.key.push_str("-elsewhere");
                }
            }
            Flaw::NamesAnotherUpload => {
                for one in &mut left {
                    one.upload.push_str("-other");
                }
            }
            Flaw::NamesAnUploadThatIsGone if !goes_on => {
                let mut named = self.named.lock().unwrap();
                named.append(&mut left);
                return Ok(named.clone());
            }
            _ => {}
        }
        Ok(left)
    }
}

/// What `objects` fail of the three suites, each as its suite says it.
fn failures<O: Objects + RangedObjects + PartedObjects>(objects: &O) -> String {
    [
        finished(objects_conformance().run(objects)),
        finished(ranged_conformance().run(objects)),
        finished(parted_conformance().run(objects)),
    ]
    .into_iter()
    .filter_map(Result::err)
    .map(|failures| failures.to_string())
    .collect()
}

/// A bucket that outlives the run is run again as it is, however few keys it
/// names in an answer.
#[test]
fn the_fake_passes_every_suite_again_and_again() {
    for objects in [
        FakeObjects::new(),
        FakeObjects::new().parting(8),
        FakeObjects::new().naming(2),
        FakeObjects::new().naming(3),
    ] {
        for _ in 0..2 {
            assert_eq!(failures(&objects), "");
        }
        assert_eq!(objects.uploads(), Vec::<String>::new());
    }
}

/// What the ports let a store leave out, or tell no better, is no fault of it.
#[test]
fn a_store_passes_without_what_it_may_leave_out() {
    for flaw in [Flaw::HasTheLeast, Flaw::TellsOneTime] {
        let objects = Bent::new(flaw);
        assert_eq!(failures(&objects), "", "{flaw:?}");
        assert_eq!(objects.objects.uploads(), Vec::<String>::new());
    }
}

const READ: &str = "an object is read back whole or refused as too large";
const ABSENT: &str = "a key that holds nothing answers nothing";
const REPLACED: &str = "a put replaces an object whole and a deleted one is gone";
const SLASH: &str = "a slash in a key has no meaning";
const AT_ONCE: &str = "of several putting where nothing is at once one does";
const MODIFIED: &str = "when an object was put is told and does not go back";
const NAMED: &str = "keys are named in the order of their bytes after any text";
const ROLLED: &str = "the keys below a slash are named once where it does not go deep";
const TOLD: &str = "an object is told by its length and a tag no other has";
const RANGE: &str = "a range of an object is every byte of it and no other";
const CHANGED: &str = "a range of an object replaced or gone is refused as changed";
const JOINED: &str = "parts put in any order are one object once they are joined";
const LET_GO: &str = "an upload let go of takes no part and is not joined";
const MISTAGGED: &str = "an upload joined by a tag it never gave is refused";
const UNFINISHED: &str = "an upload is named as unfinished until it is let go of";

const STILL_THERE: &str = "an object deleted is there still";
const NOT_THEIR_OWN: &str =
    "a key that ends in a slash and one below it do not each hold their own";
const NOT_ONE: &str =
    "of several that put an object at once, not exactly one was answered that it did";
const OTHER_BELOW: &str = "a listing below a prefix names other than the keys below it";
const OTHER_PIECE: &str = "a range of an object is other than the bytes asked for";
const NOT_NAMED: &str = "an upload under way was not named as unfinished";

/// Each flaw, a case it fails and the reason it gives.
const FAILS: &[(Flaw, &str, &str)] = &[
    (
        Flaw::SeesNothing,
        READ,
        "an object put was not told to be there",
    ),
    (
        Flaw::ReadsShort,
        READ,
        "an object as large as the bound was not read back as it was put",
    ),
    (
        Flaw::ReadsPastItsBound,
        READ,
        "an object larger than the bound was not refused as too large",
    ),
    (
        Flaw::ReadsNoEmptyObject,
        READ,
        "an empty object was not read with a bound of nothing",
    ),
    (
        Flaw::AnswersForNothing,
        ABSENT,
        "an object never put was read",
    ),
    (
        Flaw::SeesWhatIsNotThere,
        ABSENT,
        "an object never put was told to be there",
    ),
    (
        Flaw::TellsATimeForNothing,
        ABSENT,
        "an object never put was told a time it was",
    ),
    (
        Flaw::DeletesNoNothing,
        ABSENT,
        "a delete of a key that holds nothing was refused",
    ),
    (
        Flaw::KeepsTheOld,
        REPLACED,
        "an object holds other bytes than the put that replaced it",
    ),
    (Flaw::KeepsTheDeleted, REPLACED, STILL_THERE),
    // Each alone answers for an object that is gone, one as it is read and
    // one as it is looked for: the case asks both.
    (Flaw::AnswersForNothing, REPLACED, STILL_THERE),
    (Flaw::SeesWhatIsNotThere, REPLACED, STILL_THERE),
    (
        Flaw::SeesWhatIsNotThere,
        SLASH,
        "a key that ends in a slash was there for an object below it",
    ),
    (Flaw::LosesWhatEndsInASlash, SLASH, NOT_THEIR_OWN),
    (Flaw::LosesWhatIsBelowASlash, SLASH, NOT_THEIR_OWN),
    (
        Flaw::DeletesBelowASlash,
        SLASH,
        "an object below a key that ends in a slash went with it",
    ),
    (Flaw::PutsOver, AT_ONCE, NOT_ONE),
    (Flaw::PutsNothingWhereAbsent, AT_ONCE, NOT_ONE),
    (
        Flaw::PutsAnEmptyWhereAbsent,
        AT_ONCE,
        "an object put at once holds other bytes than those of the one that put it",
    ),
    (
        Flaw::RefusesAPutItMade,
        AT_ONCE,
        "a put refused as unsupported put its object",
    ),
    (
        Flaw::TellsNoTime,
        MODIFIED,
        "an object was told no time it was put",
    ),
    (
        Flaw::TellsATimeThatGoesBack,
        MODIFIED,
        "an object put again was told an earlier time than before",
    ),
    (
        Flaw::NamesUnordered,
        NAMED,
        "a listing names other than every key below its prefix, in order",
    ),
    (
        Flaw::WidensThePrefix,
        NAMED,
        "a listing below a part of a name names other than the keys that begin with it",
    ),
    (
        Flaw::NamesTheKeyAfter,
        NAMED,
        "a listing after a key names other than the keys after it",
    ),
    (
        Flaw::StartsOverAfterNoKey,
        NAMED,
        "a listing after what is no key names other than the keys after it",
    ),
    (
        Flaw::NamesWhatIsNotThere,
        NAMED,
        "a listing of nothing names something",
    ),
    (
        Flaw::NamesAPrefixGoingDeep,
        NAMED,
        "a listing that goes deep names a prefix",
    ),
    (Flaw::NeverEnds, NAMED, "a listing did not end"),
    (
        Flaw::GoesDeepAlways,
        ROLLED,
        "a listing that does not go deep names other than the keys with no slash after its prefix",
    ),
    (
        Flaw::NamesNoPrefix,
        ROLLED,
        "a listing that does not go deep does not name once what the keys below a slash begin with",
    ),
    (
        Flaw::StartsOverAfterAPrefix,
        ROLLED,
        "a listing after a prefix names other than the keys after it",
    ),
    (Flaw::NamesThePrefixBelowItself, ROLLED, OTHER_BELOW),
    (Flaw::NamesNothingBelowAPrefix, ROLLED, OTHER_BELOW),
    (
        Flaw::TellsOfNothing,
        TOLD,
        "an object that is not there was told of",
    ),
    (Flaw::TellsOfNone, TOLD, "an object put was not told of"),
    (
        Flaw::TellsAnotherLength,
        TOLD,
        "an object was told to be of another length",
    ),
    (Flaw::TellsTwoTags, TOLD, "one object was told by two tags"),
    (
        Flaw::TellsOneTag,
        TOLD,
        "an object put in place of another was told by its tag",
    ),
    (
        Flaw::PiecesOfNothing,
        RANGE,
        "an object is read in pieces of nothing",
    ),
    (Flaw::PiecesShort, RANGE, OTHER_PIECE),
    (Flaw::PiecesLong, RANGE, OTHER_PIECE),
    (Flaw::PiecesFromTheStart, RANGE, OTHER_PIECE),
    (
        Flaw::PiecesOfAnyObject,
        CHANGED,
        "a range of an object that was replaced was not refused as changed",
    ),
    (
        Flaw::PiecesOfNoneAsRefused,
        CHANGED,
        "a range of an object that is gone was not refused as changed",
    ),
    (
        Flaw::ShowsAPart,
        JOINED,
        "parts were read before they were joined",
    ),
    (
        Flaw::JoinsNothing,
        JOINED,
        "parts joined are other than the parts in the order of their numbers",
    ),
    (
        Flaw::KeepsTheUpload,
        LET_GO,
        "an upload let go of took a part",
    ),
    (
        Flaw::JoinsInNameOnly,
        LET_GO,
        "an upload let go of was joined",
    ),
    (
        Flaw::LetsGoOfTheObject,
        LET_GO,
        "an upload let go of changed the object that was there",
    ),
    (
        Flaw::JoinsInNameOnly,
        MISTAGGED,
        "an upload was joined by a tag it never gave",
    ),
    (
        Flaw::LosesTheObjectOfARefusedJoin,
        MISTAGGED,
        "a join that was refused changed the object that was there",
    ),
    (Flaw::NamesNoUpload, UNFINISHED, NOT_NAMED),
    // Each alone names one of the two that tell an upload wrong.
    (Flaw::NamesAnUploadElsewhere, UNFINISHED, NOT_NAMED),
    (Flaw::NamesAnotherUpload, UNFINISHED, NOT_NAMED),
    (
        Flaw::NamesAnUploadAgain,
        UNFINISHED,
        "the uploads after one name it again",
    ),
    (
        Flaw::NamesAnUploadThatIsGone,
        UNFINISHED,
        "an upload let go of was named as unfinished",
    ),
];

#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    for (flaw, case, why) in FAILS {
        let told = failures(&Bent::new(*flaw));
        assert!(
            told.contains(&format!("\n- {case}: {why}")),
            "{flaw:?}: {told}"
        );
    }
}
