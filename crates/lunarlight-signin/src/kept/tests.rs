use std::future::{Future, ready};
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::SeqCst;

use lunarlight_store::{Current, Pair, StoreError};
use lunarlight_testkit::FakeKv;

use super::*;
use crate::testing::run;

#[test]
fn a_record_is_kept_under_the_hash_of_its_token_and_never_the_token() {
    let place = Place::new("auth", "session");
    let key = place.of_token("the-token");
    assert_eq!(key.len(), 3);
    assert_eq!(key[0], "auth");
    assert_eq!(key[1], "session");
    assert_eq!(key[2], Hash::of("the-token").hex());
    assert!(!key.iter().any(|part| part.contains("the-token")));
    assert_eq!(place.below("mine").of_token("the-token")[0], "mine");
    assert_eq!(place.below("mine").of_token("the-token")[1], "session");
    let several = place.of_each("the-token", &Hash::of("one"));
    assert_eq!(several[..3], key[..]);
    assert_eq!(several[3..], [Hash::of("one").hex()]);
    let session = place.of_session(&SessionKey::of("the-token"));
    assert_eq!(session[..2], key[..2]);
    assert_eq!(session[2], SessionKey::of("the-token").hex());
}

#[test]
fn a_record_is_put_where_nothing_is_and_never_over_another() {
    let kv = FakeKv::default();
    let key = Place::new("auth", "flow").of_token("t");
    run(put(&kv, &key, "{}".to_owned())).unwrap();
    assert_eq!(
        run(put(&kv, &key, "{}".to_owned())),
        Err(SignInRefusal::Unrandom)
    );
    assert_eq!(run(read(&kv, &key)).unwrap().unwrap().value, b"{}");
    assert!(
        run(read(&kv, &Place::new("auth", "flow").of_token("u")))
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_record_is_taken_once() {
    let kv = FakeKv::default();
    let key = Place::new("auth", "flow").of_token("t");
    run(put(&kv, &key, "{\"a\":1}".to_owned())).unwrap();
    assert_eq!(run(take(&kv, &key)), Ok(Some(b"{\"a\":1}".to_vec())));
    assert_eq!(run(take(&kv, &key)), Ok(None));
    assert!(run(read(&kv, &key)).unwrap().is_none());
}

#[test]
fn a_record_is_removed_whatever_it_holds_and_none_is_nothing_to_remove() {
    let kv = FakeKv::default();
    let key = Place::new("auth", "session").of_token("t");
    run(remove(&kv, &key)).unwrap();
    run(put(&kv, &key, "{}".to_owned())).unwrap();
    run(remove(&kv, &key)).unwrap();
    assert!(run(read(&kv, &key)).unwrap().is_none());
}

#[test]
fn a_store_that_does_not_answer_is_refused_by_its_side() {
    let kv = FakeKv::default();
    let key = Place::new("auth", "session").of_token("t");
    let unavailable = SignInRefusal::Store {
        failed: lunarlight_store::FailedKind::Unavailable,
    };
    kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(
        run(put(&kv, &key, "{}".to_owned())),
        Err(unavailable.clone())
    );
    kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(run(read(&kv, &key)).err(), Some(unavailable.clone()));
    kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(run(take(&kv, &key)), Err(unavailable.clone()));
    kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(run(remove(&kv, &key)), Err(unavailable.clone()));
    run(put(&kv, &key, "{}".to_owned())).unwrap();
    // The read answers, and the removal does not.
    let failing = Failing::after_reads(&kv, 1);
    assert_eq!(run(take(&failing, &key)), Err(unavailable.clone()));
    let failing = Failing::after_reads(&kv, 1);
    assert_eq!(run(remove(&failing, &key)), Err(unavailable));
}

#[test]
fn a_record_written_again_between_its_read_and_its_removal_is_read_again() {
    let kv = FakeKv::default();
    let key = Place::new("auth", "session").of_token("t");
    run(put(&kv, &key, "{}".to_owned())).unwrap();
    // Each read is followed by another request's write, twice, and the
    // third read is removed.
    let busy = Busy::writing(&kv, 2);
    run(remove(&busy, &key)).unwrap();
    assert!(run(read(&kv, &key)).unwrap().is_none());
    // Written again after every read, it is left to the next request.
    run(put(&kv, &key, "{}".to_owned())).unwrap();
    let busy = Busy::writing(&kv, MOST_TRIES);
    run(remove(&busy, &key)).unwrap();
    assert!(run(read(&kv, &key)).unwrap().is_some());
}

#[test]
fn a_record_that_is_still_there_is_never_said_to_be_gone() {
    let kv = FakeKv::default();
    let key = Place::new("auth", "flow").of_token("t");
    assert_eq!(run(gone(&kv, &key)), Ok(()));
    for (busy, holds) in [(MOST_TRIES - 1, true), (MOST_TRIES, false)] {
        run(put_over(&kv, &key, "{}")).unwrap();
        let answered = run(gone(&Busy::writing(&kv, busy), &key));
        assert_eq!(answered.err(), (!holds).then_some(CONTENDED), "{busy}");
        let read = run(read(&kv, &key)).unwrap();
        assert_eq!(read.is_none(), holds, "{busy}");
    }
}

#[test]
fn a_record_is_removed_as_it_was_read_and_never_as_it_was_written_since() {
    let kv = FakeKv::default();
    let key = Place::new("auth", "session").of_token("t");
    let read_as = run(put(&kv, &key, "{}".to_owned())).unwrap();
    run(put_over(&kv, &key, "1")).unwrap();
    assert_eq!(run(removed_as(&kv, &key, read_as)), Ok(false));
    let stamped = run(read(&kv, &key)).unwrap().unwrap();
    assert_eq!(stamped.value, b"1");
    assert_eq!(run(removed_as(&kv, &key, stamped.versionstamp)), Ok(true));
    assert!(run(read(&kv, &key)).unwrap().is_none());
}

#[test]
fn a_record_is_put_over_what_is_there_or_said_not_to_be() {
    let kv = FakeKv::default();
    let key = Place::new("auth", "flow").of_token("t");
    let value = || run(read(&kv, &key)).unwrap().unwrap().value;
    for text in ["1", "2"] {
        run(put_over(&kv, &key, text)).unwrap();
        assert_eq!(value(), text.as_bytes());
    }
    run(put_over(&Busy::writing(&kv, MOST_TRIES - 1), &key, "3")).unwrap();
    assert_eq!(value(), b"3");
    let lost = run(put_over(&Busy::writing(&kv, MOST_TRIES), &key, "4"));
    assert_eq!(lost, Err(CONTENDED));
    assert_eq!(value(), b"{}");
    // Only over what was read is it written.
    assert_eq!(run(written(&kv, &key, "5", None)), Ok(false));
    let stamp = run(read(&kv, &key)).unwrap().unwrap().versionstamp;
    assert_eq!(run(written(&kv, &key, "5", Some(stamp))), Ok(true));
    let down = run(written(&Failing::after_reads(&kv, 0), &key, "6", None));
    assert_eq!(down, Err(CONTENDED));
}

#[test]
fn a_record_is_read_as_one_object_with_each_key_once() {
    let text = r#"{"subject":"ada","created":1800000000,"ceremony":{"a":[1, 2]},"flag":true}"#;
    let record = Record::read(text).unwrap();
    assert_eq!(record.text("subject"), Some("ada"));
    assert_eq!(record.number("created"), Some(1_800_000_000));
    assert_eq!(record.raw("ceremony"), Some(r#"{"a":[1, 2]}"#));
    assert_eq!(record.text("created"), None, "a number is no text");
    assert_eq!(record.number("subject"), None, "a text is no number");
    assert_eq!(record.number("flag"), None);
    assert_eq!(record.text("missing"), None);
    assert_eq!(record.raw("missing"), None);
    assert!(
        Record::read(r#"{"a":1,"a":2}"#).is_none(),
        "a key given twice"
    );
    assert!(Record::read("[1]").is_none(), "no object");
    assert!(Record::read("{").is_none(), "no JSON");
    assert_eq!(
        Record::read(r#"{"n":1.5}"#).unwrap().number("n"),
        None,
        "no whole number"
    );
}

/// A store that answers its first `reads` reads from the store it wraps,
/// and fails everything after them.
struct Failing<'k> {
    kv: &'k FakeKv,
    reads: AtomicUsize,
}

impl<'k> Failing<'k> {
    fn after_reads(kv: &'k FakeKv, reads: usize) -> Self {
        Self {
            kv,
            reads: AtomicUsize::new(reads),
        }
    }
}

/// The failure of every write to a [`Failing`] store.
fn down<T>() -> Result<T, StoreError> {
    Err(StoreError::unavailable("down"))
}

impl Current for Failing<'_> {}

impl Kv for Failing<'_> {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        let left = self
            .reads
            .try_update(SeqCst, SeqCst, |left| left.checked_sub(1));
        async move {
            if left.is_err() {
                return down();
            }
            self.kv.get(key).await
        }
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        ready(down())
    }

    fn delete_if(
        &self,
        _: &[String],
        _: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        ready(down())
    }

    fn list(&self, _: &[String]) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        ready(down())
    }
}

/// A store beside which another request writes the record after each of
/// the first `writes` reads of it.
struct Busy<'k> {
    kv: &'k FakeKv,
    writes: AtomicUsize,
}

impl<'k> Busy<'k> {
    fn writing(kv: &'k FakeKv, writes: usize) -> Self {
        Self {
            kv,
            writes: AtomicUsize::new(writes),
        }
    }
}

impl Current for Busy<'_> {}

impl Kv for Busy<'_> {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        let writes = self
            .writes
            .try_update(SeqCst, SeqCst, |left| left.checked_sub(1));
        async move {
            let read = self.kv.get(key).await?;
            if let (Ok(_), Some(stamped)) = (writes, &read) {
                let stamp = Some(stamped.versionstamp.clone());
                self.kv.set_if(key, b"{}".to_vec(), stamp).await?;
            }
            Ok(read)
        }
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        self.kv.set_if(key, value, expected)
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.kv.delete_if(key, expected)
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.kv.list(prefix)
    }
}
