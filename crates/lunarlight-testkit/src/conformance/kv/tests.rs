use super::*;
use crate::FakeKv;
use crate::testing::{a_turn, finished};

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
}

/// A store in memory with one flaw.
struct Flawed(FakeKv, Flaw);

impl Flawed {
    fn is(&self, flaw: Flaw) -> bool {
        self.1 == flaw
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
}

impl Kv for Flawed {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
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

#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    for (flaw, fails) in [
        (
            Flaw::AnswersForNothing,
            &["a key that was never set is absent"][..],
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
            &["a prefix lists what lies under it and nothing else"],
        ),
        (
            Flaw::ListsByText,
            &["a prefix lists what lies under it and nothing else"],
        ),
        (Flaw::Joins, &["a key is the list of its parts"]),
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
    ] {
        let flawed = Flawed(FakeKv::default(), flaw);
        let failures = finished(kv_conformance().run(&flawed)).unwrap_err();
        for case in fails {
            assert!(
                failures.cases().any(|failed| failed == *case),
                "{flaw:?} did not fail \"{case}\": {failures}"
            );
        }
    }
}
