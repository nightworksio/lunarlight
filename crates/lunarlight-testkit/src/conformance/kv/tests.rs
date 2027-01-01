use lunarlight_store::{
    Cursor, MOST_KEY_BYTES, Page, PageSize, Together, Write, key_bytes, names, value_held,
};

use super::*;
use crate::FakeKv;
use crate::a_turn;
use crate::held::Held;
use crate::testing::finished;

/// One way a store is written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// It answers an empty value for a key it does not have.
    AnswersForNothing,
    /// It keeps a value as text.
    KeepsText,
    /// It makes a key that is there already.
    MakesAgain,
    /// It replaces a value whatever its versionstamp.
    ReplacesBlindly,
    /// It replaces no value at all.
    NeverReplaces,
    /// It says it replaced a value, and keeps the one it had.
    KeepsTheFirst,
    /// It deletes a key whatever its versionstamp.
    DeletesBlindly,
    /// It refuses a delete, and does it.
    DeletesAllTheSame,
    /// It deletes nothing at all.
    NeverDeletes,
    /// It counts the writes of each key from one.
    CountsAgain,
    /// It lists a key under itself.
    ListsThePrefix,
    /// It lists by the text of a key.
    ListsByText,
    /// It joins the parts of a key.
    Joins,
    /// It reads the keys of the whole store, whatever the prefix.
    KeysEverything,
    /// It reads the keys it lists in another order.
    KeysBackwards,
    /// It looks first and writes later.
    LooksFirst,
    /// It reads a page from its cursor's key, and not from after it.
    PagesItsCursorAgain,
    /// It leaves out the key after its cursor's.
    PagesPastAKey,
    /// It answers a key more than a page was asked for.
    PagesOneMore,
    /// Its listing has no last page.
    PagesWithoutEnd,
    /// It takes a cursor of any prefix.
    PagesFromAnyCursor,
    /// It looks for its cursor's key among the keys, and starts over where
    /// that is gone.
    PagesFromWhereItsKeyIs,
    /// It answers one page of a listing, and says that is all of it.
    PagesOnce,
    /// It answers a key under the prefix that was never made.
    PagesAKeyNeverMade,
    /// It keeps where its last page ended, and goes on from there whatever
    /// cursor it is asked with.
    PagesFromWhereItStopped,
    /// It fails a cursor of another prefix as a store that is not reached.
    BreaksOnAnotherPrefix,
    /// It refuses every cursor, one of the prefix it is asked under too.
    RefusesEveryCursor,
    /// It writes a batch a write at a time, and stops at the first whose key
    /// moved, with the writes before it kept.
    WritesInTurn,
    /// It writes a batch whatever its keys are at.
    WritesBlindly,
    /// It names the first write of a batch that moved, whichever moved.
    NamesTheFirst,
    /// It says it writes nothing together, and writes a batch in turn.
    FakesTogether,
    /// It writes a batch in turn, a key twice as well.
    TakesAKeyTwice,
    /// It says it writes two keys together.
    HoldsFewer,
    /// It says it writes five keys together, and writes as many as it is
    /// given.
    TakesMore,
    /// It answers no versionstamp for the sets of a batch.
    StampsNothing,
    /// It says it writes nothing together, writes a batch in turn, and
    /// refuses it after.
    KeepsARefusedBatch,
    /// It answers each set of a batch that replaced a value with the
    /// versionstamp the value had.
    StampsAsItWas,
    /// It says it writes three keys together, and writes a batch in turn.
    WritesThreeInTurn,
    /// It says it writes two keys together, and writes a batch whatever
    /// its keys are at.
    WritesTwoBlindly,
    /// It says it keeps a key a byte shorter than it does.
    KeepsLongerKeys,
    /// It says it keeps a key a byte longer than it does.
    RefusesTheLongest,
    /// It refuses a key longer than it keeps in words of its own.
    RefusesInItsOwnWords,
    /// It says it keeps a value of [`SMALL`] bytes, and keeps any.
    KeepsLargerValues,
    /// It says it keeps a value of [`SMALL`] bytes, and refuses one so large.
    RefusesTheLargest,
    /// It looks at the versionstamp before it holds a value to its bound.
    WeighsLast,
}

/// The value a store with a flaw of its values says it keeps.
const SMALL: usize = 16;

/// The key `cursor` stands after, whatever prefix it is of, as its text has
/// it.
fn place(cursor: &Cursor) -> Option<Vec<String>> {
    let text = cursor.expose();
    let (_, name) = text.split_once('.')?;
    names::read(name)
}

/// A store in memory with one flaw, and the key its last page ended at.
struct Flawed(FakeKv, Flaw, Held<Option<Vec<String>>>);

impl Flawed {
    fn new(flaw: Flaw) -> Self {
        Self(FakeKv::default(), flaw, Held::default())
    }

    fn is(&self, flaw: Flaw) -> bool {
        self.1 == flaw
    }

    /// Refuses a key longer than the store beneath keeps in words of its
    /// own, where that is its flaw.
    fn held(&self, key: &[String]) -> Result<(), StoreError> {
        if self.is(Flaw::RefusesInItsOwnWords) && key_bytes(key) > MOST_KEY_BYTES {
            return Err(StoreError::refused("the key is too long"));
        }
        Ok(())
    }

    fn key(&self, key: &[String]) -> Vec<String> {
        if self.is(Flaw::Joins) {
            return vec![key.join("/")];
        }
        key.to_vec()
    }

    /// The versionstamp the store will see `key` at, whatever the caller knows.
    async fn current(&self, key: &[String]) -> Result<Option<Versionstamp>, StoreError> {
        Ok(self.0.get(key).await?.map(|stamped| stamped.versionstamp))
    }

    /// The versionstamp the caller is told for the one the store has.
    fn told(&self, versionstamp: Versionstamp) -> Versionstamp {
        if self.is(Flaw::CountsAgain) {
            return Versionstamp("1".to_owned());
        }
        versionstamp
    }

    /// The key a page under `prefix` goes on after, for the cursor it is
    /// asked with, among `keys`.
    fn start(
        &self,
        prefix: &[String],
        after: Option<&Cursor>,
        keys: &[Vec<String>],
    ) -> Result<Option<Vec<String>>, StoreError> {
        let Some(cursor) = after else {
            return Ok(None);
        };
        if self.is(Flaw::RefusesEveryCursor) {
            return Err(StoreError::refused("no cursor is taken"));
        }
        let from = match cursor.under(prefix) {
            Ok(key) => Some(key.to_vec()),
            Err(_) if self.is(Flaw::PagesFromAnyCursor) => place(cursor),
            Err(_) if self.is(Flaw::BreaksOnAnotherPrefix) => {
                return Err(StoreError::unavailable("a cursor of another prefix"));
            }
            Err(refused) => return Err(refused),
        };
        if self.is(Flaw::PagesFromWhereItStopped) {
            return Ok(self.2.lock().clone());
        }
        Ok(from.filter(|from| !self.is(Flaw::PagesFromWhereItsKeyIs) || keys.contains(from)))
    }

    /// `writes` made one after another, up to the first whose key moved.
    async fn in_turn(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        let mut written = Vec::new();
        for (place, write) in writes.into_iter().enumerate() {
            let key = write.key().to_vec();
            let made = match write {
                Write::Set {
                    key,
                    value,
                    expected,
                } => self.0.set_if(&key, value, expected).await?.map(Some),
                Write::Delete { key, expected } => {
                    self.0.delete_if(&key, expected).await?.then_some(None)
                }
                Write::Check { key, expected } => {
                    (self.current(&key).await? == expected).then_some(None)
                }
            };
            match made {
                Some(versionstamp) => written.push(versionstamp),
                None => return Ok(Together::Moved { place, key }),
            }
        }
        Ok(Together::Written(written))
    }

    /// `writes`, each expecting what its key is at.
    async fn blind(&self, writes: Vec<Write>) -> Result<Vec<Write>, StoreError> {
        let mut blind = Vec::new();
        for write in writes {
            let current = self.current(write.key()).await?;
            blind.push(match write {
                Write::Set { key, value, .. } => Write::Set {
                    key,
                    value,
                    expected: current,
                },
                Write::Delete { key, expected } => Write::Delete {
                    key,
                    expected: current.unwrap_or(expected),
                },
                Write::Check { key, .. } => Write::Check {
                    key,
                    expected: current,
                },
            });
        }
        Ok(blind)
    }
}

impl Kv for Flawed {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.held(key)?;
        let stamped = self.0.get(&self.key(key)).await?;
        if stamped.is_none() && self.is(Flaw::AnswersForNothing) {
            return Ok(Some(Stamped {
                value: vec![],
                versionstamp: Versionstamp("0".to_owned()),
            }));
        }
        Ok(stamped.map(|stamped| Stamped {
            versionstamp: self.told(stamped.versionstamp),
            value: stamped.value,
        }))
    }

    async fn set_if(
        &self,
        key: &[String],
        mut value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.held(key)?;
        if self.is(Flaw::WeighsLast) && self.current(key).await? != expected {
            return Ok(None);
        }
        if self.is(Flaw::RefusesTheLargest) {
            value_held(&value, SMALL - 1)?;
        }
        if self.is(Flaw::WeighsLast) || self.is(Flaw::RefusesTheLargest) {
            value_held(&value, SMALL)?;
        }
        let key = self.key(key);
        if self.is(Flaw::NeverReplaces) && expected.is_some() {
            return Ok(None);
        }
        if self.is(Flaw::KeepsText) {
            value = String::from_utf8_lossy(&value).into_owned().into_bytes();
        }
        if let Some(stamped) = self.0.get(&key).await?
            && self.is(Flaw::KeepsTheFirst)
        {
            value = stamped.value;
        }
        let mut current = self.current(&key).await?;
        if self.is(Flaw::LooksFirst) {
            if current != expected {
                return Ok(None);
            }
            a_turn().await;
            current = self.current(&key).await?;
        }
        let blind = match expected {
            None => self.is(Flaw::MakesAgain),
            Some(_) => self.is(Flaw::ReplacesBlindly) || self.is(Flaw::CountsAgain),
        };
        let expected = if blind || self.is(Flaw::LooksFirst) {
            current
        } else {
            expected
        };
        let set = self.0.set_if(&key, value, expected).await?;
        Ok(set.map(|versionstamp| self.told(versionstamp)))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.held(key)?;
        let key = self.key(key);
        let current = self.current(&key).await?;
        if self.is(Flaw::LooksFirst) {
            if current != Some(expected) {
                return Ok(false);
            }
            a_turn().await;
            return Ok(true);
        }
        if self.is(Flaw::NeverDeletes) {
            return Ok(false);
        }
        if let Some(current) = current.clone()
            && self.is(Flaw::DeletesAllTheSame)
        {
            let deleted = self.0.delete_if(&key, current.clone()).await?;
            return Ok(deleted && current == expected);
        }
        let blind = self.is(Flaw::DeletesBlindly) || self.is(Flaw::CountsAgain);
        let expected = current.filter(|_| blind).unwrap_or(expected);
        self.0.delete_if(&key, expected).await
    }

    fn most_key(&self) -> usize {
        match self.1 {
            Flaw::KeepsLongerKeys => MOST_KEY_BYTES - 1,
            Flaw::RefusesTheLongest => MOST_KEY_BYTES + 1,
            _ => MOST_KEY_BYTES,
        }
    }

    fn most_value(&self) -> usize {
        match self.1 {
            Flaw::KeepsLargerValues | Flaw::RefusesTheLargest | Flaw::WeighsLast => SMALL,
            _ => self.0.most_value(),
        }
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        if !(self.is(Flaw::Joins) || self.is(Flaw::ListsByText) || self.is(Flaw::ListsThePrefix)) {
            return self.0.list(prefix).await;
        }
        let mut pairs = self.0.list(&[]).await?;
        let joined = prefix.join("/");
        pairs.retain(|pair| match self.1 {
            Flaw::ListsThePrefix => pair.key.starts_with(prefix),
            Flaw::ListsByText => pair.key != prefix && pair.key.join("/").starts_with(&joined),
            _ => pair.key.concat().starts_with(&format!("{joined}/")),
        });
        if self.is(Flaw::Joins) {
            for pair in &mut pairs {
                pair.key = pair.key.concat().split('/').map(str::to_owned).collect();
            }
        }
        Ok(pairs)
    }

    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        let read: &[String] = if self.is(Flaw::KeysEverything) {
            &[]
        } else {
            prefix
        };
        let pairs = self.list(read).await?;
        let keys = pairs.into_iter().map(|pair| pair.key);
        if self.is(Flaw::KeysBackwards) {
            return Ok(keys.rev().collect());
        }
        Ok(keys.collect())
    }

    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let mut keys = self.keys(prefix).await?;
        if self.is(Flaw::PagesAKeyNeverMade) {
            keys.push(under(prefix, &["\u{10FFFF}"]));
        }
        keys.sort();
        let from = self.start(prefix, after.as_ref(), &keys)?;
        let again = self.is(Flaw::PagesItsCursorAgain);
        let skipped = usize::from(self.is(Flaw::PagesPastAKey) && from.is_some());
        let left = keys
            .into_iter()
            .filter(|key| {
                from.as_ref()
                    .is_none_or(|from| key > from || (again && key == from))
            })
            .skip(skipped);
        let asked = if self.is(Flaw::PagesOneMore) {
            PageSize::new(size.get().saturating_add(1)).unwrap_or(size)
        } else {
            size
        };
        let mut page = Page::taken(prefix, left, asked)?;
        if self.is(Flaw::PagesWithoutEnd) && page.next.is_none() {
            let last = page.keys.last().map(|last| Cursor::after(prefix, last));
            page.next = last.transpose()?.or(after);
        }
        if self.is(Flaw::PagesOnce) {
            page.next = None;
        }
        if let Some(last) = page.keys.last() {
            *self.2.lock() = Some(last.clone());
        }
        Ok(page)
    }

    fn together(&self) -> usize {
        match self.1 {
            Flaw::FakesTogether | Flaw::KeepsARefusedBatch => 0,
            Flaw::HoldsFewer | Flaw::WritesTwoBlindly => 2,
            // More than two, so the case is held to a store past the least
            // it asks for and not only to one at it.
            Flaw::WritesThreeInTurn | Flaw::TakesAKeyTwice => 3,
            // The most a case gives one more write than, which a store that
            // says so is held to.
            Flaw::TakesMore => 1000,
            _ => self.0.together(),
        }
    }

    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        let first = writes.first().map(|write| write.key().to_vec());
        match self.1 {
            Flaw::WritesInTurn
            | Flaw::FakesTogether
            | Flaw::TakesAKeyTwice
            | Flaw::WritesThreeInTurn => self.in_turn(writes).await,
            Flaw::KeepsARefusedBatch => {
                self.in_turn(writes).await?;
                Err(StoreError::refused("no batch is written"))
            }
            Flaw::WritesBlindly | Flaw::WritesTwoBlindly => {
                self.0.write_together(self.blind(writes).await?).await
            }
            Flaw::StampsAsItWas => {
                let was: Vec<_> = writes
                    .iter()
                    .map(|write| write.expected().cloned())
                    .collect();
                match self.0.write_together(writes).await? {
                    Together::Written(written) => {
                        let told = written.into_iter().zip(was);
                        let told = told.map(|(now, was)| was.filter(|_| now.is_some()).or(now));
                        Ok(Together::Written(told.collect()))
                    }
                    moved @ Together::Moved { .. } => Ok(moved),
                }
            }
            Flaw::NamesTheFirst => match self.0.write_together(writes).await? {
                Together::Moved { .. } => Ok(Together::Moved {
                    place: 0,
                    key: first.unwrap_or_default(),
                }),
                written @ Together::Written(_) => Ok(written),
            },
            Flaw::StampsNothing => match self.0.write_together(writes).await? {
                Together::Written(written) => {
                    Ok(Together::Written(written.iter().map(|_| None).collect()))
                }
                moved @ Together::Moved { .. } => Ok(moved),
            },
            _ => self.0.write_together(writes).await,
        }
    }
}

/// A store in memory that answers a page as the port does where a store
/// has no way of its own: from all its keys.
struct Listing(FakeKv);

impl Kv for Listing {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    /// In the order of the keys backwards, so the pages are not in the
    /// order of the list.
    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let mut pairs = self.0.list(prefix).await?;
        pairs.reverse();
        Ok(pairs)
    }
}

/// The port's own pages, cut from all the keys, are held to the cases as a
/// store's own are.
#[test]
fn a_store_that_pages_from_all_its_keys_passes_as_one_that_reads_a_page_alone() {
    let listing = Listing(FakeKv::default());
    for _ in 0..2 {
        assert_eq!(finished(kv_conformance().run(&listing)), Ok(()));
    }
}

/// A store that outlives the run is run again as it is, and a store in use keeps
/// what it had.
#[test]
fn the_fake_store_passes_again_and_again_and_keeps_what_else_it_holds() {
    let kv = FakeKv::default();
    let notes = ["notes".to_owned()];
    finished(kv.set_if(&notes, b"kept".to_vec(), None)).unwrap();
    for _ in 0..2 {
        assert_eq!(finished(kv_conformance().run(&kv)), Ok(()));
    }
    assert_eq!(finished(value(&kv, &notes)).unwrap().unwrap(), b"kept");
}

/// Holds a store in memory with `flaw` to the suite, which fails each of
/// `cases` for it.
fn fails(flaw: Flaw, cases: &[&str]) {
    let flawed = Flawed::new(flaw);
    let failures = finished(kv_conformance().run(&flawed)).unwrap_err();
    for case in cases {
        assert!(
            failures.cases().any(|failed| failed == *case),
            "{flaw:?} did not fail \"{case}\": {failures}"
        );
    }
}

/// Each flaw, and the cases about it, which fail where a store has it.
const FLAWS: &[(Flaw, &[&str])] = &[
    (
        Flaw::AnswersForNothing,
        &["a key that was never set is absent"],
    ),
    (Flaw::KeepsText, &["a value is read back as it was set"]),
    (
        Flaw::MakesAgain,
        &[
            "a key is made only where there is none",
            "of writers making one key one wins",
        ],
    ),
    (
        Flaw::ReplacesBlindly,
        &[
            "a value is replaced only at its versionstamp",
            "of writers replacing one value one wins",
        ],
    ),
    (
        Flaw::NeverReplaces,
        &[
            "a value is replaced only at its versionstamp",
            "of writers replacing one value one wins",
        ],
    ),
    (
        Flaw::KeepsTheFirst,
        &[
            "a value is replaced only at its versionstamp",
            "of writers replacing one value one wins",
        ],
    ),
    (
        Flaw::DeletesAllTheSame,
        &["a key is deleted only at its versionstamp"],
    ),
    (
        Flaw::NeverDeletes,
        &["a key is deleted only at its versionstamp"],
    ),
    (
        Flaw::DeletesBlindly,
        &[
            "a key is deleted only at its versionstamp",
            "of a write and a delete at one versionstamp one wins",
        ],
    ),
    (
        Flaw::CountsAgain,
        &["a versionstamp is never given out again"],
    ),
    (
        Flaw::ListsThePrefix,
        &[
            "a prefix lists what lies under it and nothing else",
            "a prefix with nothing under it pages no key",
        ],
    ),
    (
        Flaw::ListsByText,
        &[
            "a prefix lists what lies under it and nothing else",
            "a page tells keys apart whatever bytes their parts hold",
        ],
    ),
    (
        Flaw::Joins,
        &[
            "a key is the list of its parts",
            "a key of no parts is refused",
        ],
    ),
    (
        Flaw::KeysEverything,
        &["the keys under a prefix are those it lists"],
    ),
    (
        Flaw::KeysBackwards,
        &["the keys under a prefix are those it lists"],
    ),
    (
        Flaw::LooksFirst,
        &[
            "of writers making one key one wins",
            "of writers replacing one value one wins",
            "of a write and a delete at one versionstamp one wins",
        ],
    ),
    (
        Flaw::WritesInTurn,
        &["a conflict on one key leaves every key of its batch untouched"],
    ),
    (
        Flaw::WritesBlindly,
        &["a conflict on one key leaves every key of its batch untouched"],
    ),
    (
        Flaw::NamesTheFirst,
        &["a conflict on one key leaves every key of its batch untouched"],
    ),
    (
        Flaw::FakesTogether,
        &["a store that writes nothing together refuses a batch and keeps none of it"],
    ),
    (Flaw::TakesAKeyTwice, &["a batch writes each key once"]),
    (Flaw::HoldsFewer, &["a batch is written whole"]),
    (
        Flaw::TakesMore,
        &["a batch of more writes than the store makes together is refused"],
    ),
    (Flaw::StampsNothing, &["a batch is written whole"]),
    (Flaw::KeepsARefusedBatch, &[REFUSED_WHOLE]),
    (Flaw::StampsAsItWas, &[WHOLE]),
    (
        Flaw::WritesThreeInTurn,
        &["a conflict on one key leaves every key of its batch untouched"],
    ),
    (
        Flaw::WritesTwoBlindly,
        &[WHOLE, "of batches that expect the same one is written"],
    ),
    (Flaw::KeepsLongerKeys, &[LONGEST, BATCH_HELD]),
    (Flaw::RefusesTheLongest, &[LONGEST]),
    (Flaw::RefusesInItsOwnWords, &[LONGEST]),
    (Flaw::KeepsLargerValues, &[LARGEST, BATCH_HELD]),
    (Flaw::RefusesTheLargest, &[LARGEST]),
    (Flaw::WeighsLast, &[LARGEST]),
];

const REFUSED_WHOLE: &str =
    "a store that writes nothing together refuses a batch and keeps none of it";
const WHOLE: &str = "a batch is written whole";
const BATCH_HELD: &str = "a batch is held to the most bytes of a key and of a value";

/// Each flaw of a batch whose case could fail for more than one reason, and
/// the reason it fails for.
const BATCHED: &[(Flaw, &str, &str)] = &[
    (
        Flaw::FakesTogether,
        REFUSED_WHOLE,
        "a store that writes nothing together did not refuse a batch",
    ),
    (
        Flaw::KeepsARefusedBatch,
        REFUSED_WHOLE,
        "a store that writes nothing together kept a write of a batch",
    ),
    (
        Flaw::StampsAsItWas,
        WHOLE,
        "a value replaced in a batch kept its versionstamp",
    ),
    (
        Flaw::HoldsFewer,
        WHOLE,
        "a store that writes keys together writes fewer than three",
    ),
];

#[test]
fn each_flaw_of_a_batch_fails_its_case_for_its_own_reason() {
    for &(flaw, case, why) in BATCHED {
        let failures = finished(kv_conformance().run(&Flawed::new(flaw))).unwrap_err();
        let told = failures.to_string();
        assert!(
            told.contains(&format!("\n- {case}: {why}")),
            "{flaw:?}: {told}"
        );
    }
}

/// A store that writes as many keys together as a case asks of it, and no
/// more, passes the cases of a batch at their edges.
#[test]
fn a_store_that_writes_three_together_writes_a_batch_whole() {
    let failures = finished(kv_conformance().run(&Flawed::new(Flaw::WritesThreeInTurn)));
    let failures = failures.unwrap_err();
    assert!(failures.cases().all(|case| case != WHOLE), "{failures}");
}

#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    for &(flaw, cases) in FLAWS {
        fails(flaw, cases);
    }
}

const LONGEST: &str = "a key of the most bytes is kept and a longer one refused";
const LARGEST: &str = "a value of the most bytes is kept and a larger one refused";

/// A store in memory that keeps a value of [`SMALL`] bytes, and says so.
struct Small(FakeKv);

impl Kv for Small {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        value_held(&value, SMALL)?;
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }

    fn most_value(&self) -> usize {
        SMALL
    }
}

/// A store that keeps a value as large as it says, and one so small the
/// suite writes it, passes.
#[test]
fn a_store_that_keeps_the_value_it_says_passes() {
    assert_eq!(
        finished(kv_conformance().run(&Small(FakeKv::default()))),
        Ok(())
    );
}

const EMPTY: &str = "a prefix with nothing under it pages no key";
const SIZES: &str = "the pages of a prefix hold each key under it once whatever their size";
const BETWEEN: &str = "a listing goes on whatever was deleted and made between its pages";
const TEXT: &str = "a cursor read back from its text goes on where it stood";
const APART: &str = "a cursor is refused under another prefix";
const BYTES: &str = "a page tells keys apart whatever bytes their parts hold";

const NO_END: &str = "a listing went on past every key it holds";
const TWICE: &str = "a key was answered on more than one page";
const ENDED: &str = "a listing ended before every key under the prefix was answered";
const STRAYED: &str = "a key was paged under a prefix it is not under, or left out of its own";

/// Each flaw that shows in a page, and the cases it fails, each with why.
/// Between them they give every reason a case about pages has.
const PAGED: &[(Flaw, &[(&str, &str)])] = &[
    (
        Flaw::ListsThePrefix,
        &[(EMPTY, "a prefix with nothing under it paged a key")],
    ),
    (Flaw::ListsByText, &[(BYTES, STRAYED)]),
    (
        Flaw::NeverDeletes,
        &[(
            BETWEEN,
            "a key was not deleted at the versionstamp it was made at",
        )],
    ),
    (
        Flaw::PagesItsCursorAgain,
        &[(SIZES, NO_END), (BETWEEN, TWICE), (TEXT, TWICE)],
    ),
    (
        Flaw::PagesPastAKey,
        &[
            (
                SIZES,
                "pages of one size follow another order than pages of another",
            ),
            (
                BETWEEN,
                "a key that was there all along was left out after a deletion",
            ),
            (
                TEXT,
                "the pages after a cursor are not the keys that come after it",
            ),
            (BYTES, STRAYED),
        ],
    ),
    (
        Flaw::PagesOneMore,
        &[(SIZES, "a page holds more keys than it was asked for")],
    ),
    (Flaw::PagesWithoutEnd, &[(SIZES, NO_END)]),
    (
        Flaw::PagesFromAnyCursor,
        &[(APART, "a cursor of another prefix was answered a page")],
    ),
    (
        Flaw::PagesFromWhereItsKeyIs,
        &[(BETWEEN, "a key was answered again after the page it was on")],
    ),
    (
        Flaw::PagesOnce,
        &[(BETWEEN, ENDED), (TEXT, ENDED), (APART, ENDED)],
    ),
    (
        Flaw::PagesAKeyNeverMade,
        &[
            (
                SIZES,
                "the pages of a prefix are not every key under it and nothing else",
            ),
            (BETWEEN, "a key that was never made was answered"),
        ],
    ),
    (
        Flaw::PagesFromWhereItStopped,
        &[(
            TEXT,
            "a listing went on from one place to other keys the second time",
        )],
    ),
    (
        Flaw::BreaksOnAnotherPrefix,
        &[(
            APART,
            "a cursor of another prefix failed as other than a refusal",
        )],
    ),
    (
        Flaw::RefusesEveryCursor,
        &[(APART, "the store refused: no cursor is taken")],
    ),
];

/// Each flaw fails the cases it is named with, and each for the reason it
/// is named with, so no reason a case gives is one no store is failed for.
#[test]
fn each_flaw_of_a_page_fails_the_case_that_is_about_it_and_says_why() {
    for &(flaw, fails) in PAGED {
        let failures = finished(kv_conformance().run(&Flawed::new(flaw))).unwrap_err();
        let told = failures.to_string();
        for (case, why) in fails {
            assert!(
                told.contains(&format!("\n- {case}: {why}")),
                "{flaw:?}: {told}"
            );
        }
    }
}

/// A store in memory that counts the keys it reads for a page: the page's
/// and one past it, or every key under the prefix.
struct Counted {
    kv: FakeKv,
    reads_all: bool,
    leaves_out: bool,
    read: Held<usize>,
}

impl Counted {
    fn new(reads_all: bool, leaves_out: bool) -> Self {
        Self {
            kv: FakeKv::default(),
            reads_all,
            leaves_out,
            read: Held::default(),
        }
    }
}

impl Kv for Counted {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.kv.list(prefix).await
    }

    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let under = self.kv.keys(prefix).await?.len();
        let mut page = self.kv.page(prefix, after, size).await?;
        let past = usize::from(page.next.is_some());
        let handed = if self.reads_all {
            under
        } else {
            page.keys.len().saturating_add(past)
        };
        let mut read = self.read.lock();
        *read = read.saturating_add(handed);
        drop(read);
        if self.leaves_out {
            page.keys.pop();
        }
        Ok(page)
    }
}

#[test]
fn a_store_that_reads_a_page_alone_is_told_from_one_that_reads_every_key() {
    let alone = |kv: &Counted| finished(reads_a_page_alone(kv, || *kv.read.lock()));
    let kv = Counted::new(false, false);
    for _ in 0..2 {
        assert_eq!(alone(&kv), Ok(()));
    }
    for (kv, why) in [
        (
            Counted::new(true, false),
            "a page read more keys than it may hold and one past them",
        ),
        (
            Counted::new(false, true),
            "the pages read alone are not every key under the prefix, once",
        ),
    ] {
        assert_eq!(alone(&kv).unwrap_err().to_string(), why);
    }
    let still = finished(reads_a_page_alone(&kv, || 7)).unwrap_err();
    assert_eq!(still.to_string(), "the count is not of what the store read");
}
