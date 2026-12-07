use std::collections::BTreeMap;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use lunarlight_rand::{RandomError, SystemRandom};
use lunarlight_store::FailedKind;
use lunarlight_testkit::conformance::kv_conformance;

use super::*;

/// A value, its metadata and its generation.
type Held = (Vec<u8>, String, u64);

/// What a write replaced, and how long it is kept.
type Wrote = (Option<u64>, Option<Duration>);

/// A store in memory, as lenient as Viceroy: a write that names a generation succeeds
/// where there is no item.
#[derive(Default)]
struct Memory {
    items: Mutex<BTreeMap<String, Held>>,
    written: Mutex<Vec<Wrote>>,
    /// Another writer, who comes between the next read and the write after it.
    between: Mutex<Option<&'static str>>,
}

impl Memory {
    fn put(&self, name: &str, value: &[u8], metadata: &str) {
        let generation = u64::try_from(self.written.lock().unwrap().len()).unwrap() + 1;
        let item = (value.to_vec(), metadata.to_owned(), generation);
        self.items.lock().unwrap().insert(name.to_owned(), item);
        self.written.lock().unwrap().push((None, None));
    }
}

impl Items for &Memory {
    fn read(&self, name: &str) -> Result<Option<Item>, StoreError> {
        let item = self.items.lock().unwrap().get(name).cloned();
        if let Some(metadata) = self.between.lock().unwrap().take() {
            self.put(name, b"theirs", metadata);
        }
        Ok(item.map(|(value, metadata, generation)| Item {
            value,
            metadata,
            generation,
        }))
    }

    fn write(&self, name: &str, write: Write) -> Result<bool, StoreError> {
        let there = self.items.lock().unwrap().get(name).map(|item| item.2);
        if there.is_some() && there != write.replaces {
            return Ok(false);
        }
        self.put(name, &write.value, &write.metadata);
        let last = (write.replaces, write.kept);
        *self.written.lock().unwrap().last_mut().unwrap() = last;
        Ok(true)
    }

    fn names(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        let items = self.items.lock().unwrap();
        let names = items.keys().filter(|name| name.starts_with(prefix));
        Ok(names.cloned().collect())
    }
}

fn over(memory: &Memory) -> FastlyKv<&Memory, SystemRandom> {
    FastlyKv::overwrite_protection_unproven(memory, SystemRandom)
}

/// What `future` answers. Every future of this store is done at once.
fn done<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("it waits for something"),
    }
}

fn key() -> Vec<String> {
    vec!["a".to_owned()]
}

#[test]
fn the_logic_passes_the_suite() {
    done(kv_conformance().run(&over(&Memory::default()))).unwrap();
}

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
#[test]
fn a_store_of_fastly_passes_the_suite() {
    let store = crate::Fastly::open("lunarlight-test").unwrap();
    let kv = FastlyKv::overwrite_protection_unproven(store, SystemRandom);
    done(kv_conformance().run(&kv)).unwrap();
    let made = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
    assert!(made.is_some());
    let all = done(kv.list(&[])).unwrap();
    assert!(all.iter().any(|pair| pair.key == key()));
    let long = vec!["a".repeat(2000)];
    let refused = done(kv.set_if(&long, Vec::new(), None)).unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
}

#[test]
fn a_writer_who_comes_between_the_read_and_the_write_wins() {
    let memory = Memory::default();
    let kv = over(&memory);
    let other = || *memory.between.lock().unwrap() = Some("their stamp");

    other();
    assert_eq!(done(kv.set_if(&key(), b"1".to_vec(), None)), Ok(None));

    let theirs = Versionstamp("their stamp".to_owned());
    other();
    let expected = Some(theirs.clone());
    assert_eq!(done(kv.set_if(&key(), b"2".to_vec(), expected)), Ok(None));
    other();
    assert_eq!(done(kv.delete_if(&key(), theirs)), Ok(false));
    let there = done(kv.get(&key())).unwrap().unwrap();
    assert_eq!(there.value, b"theirs");
}

#[test]
fn a_versionstamp_writes_nothing_where_there_is_no_item() {
    let memory = Memory::default();
    let kv = over(&memory);
    for stamp in ["0123", DELETED] {
        let stamp = Versionstamp(stamp.to_owned());
        let expected = Some(stamp.clone());
        assert_eq!(done(kv.set_if(&key(), b"1".to_vec(), expected)), Ok(None));
        assert_eq!(done(kv.delete_if(&key(), stamp)), Ok(false));
        memory.put("a~", b"", DELETED);
    }
    assert_eq!(memory.written.lock().unwrap().len(), 2);
}

#[test]
fn only_a_deleted_key_is_forgotten_after_a_while() {
    let memory = Memory::default();
    let kv = over(&memory);
    let stamp = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
    assert_eq!(done(kv.delete_if(&key(), stamp.unwrap())), Ok(true));
    assert_eq!(done(kv.list(&[])), Ok(Vec::new()));
    let again = done(kv.set_if(&key(), b"2".to_vec(), None)).unwrap();
    assert!(again.is_some());
    let day = Duration::from_hours(24);
    assert_eq!(
        *memory.written.lock().unwrap(),
        [(None, None), (Some(1), Some(day)), (Some(2), None)]
    );
}

#[test]
fn an_item_of_another_is_refused_or_left_out() {
    let memory = Memory::default();
    let kv = over(&memory);
    memory.put("not ours", b"", "");
    assert_eq!(done(kv.list(&[])), Ok(Vec::new()));
    memory.put("a~", b"", "");
    let refused = done(kv.get(&key())).unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert!(done(kv.set_if(&key(), Vec::new(), None)).is_err());
    assert!(done(kv.get(&[])).is_err());
}

#[test]
fn nothing_is_written_without_random_bytes() {
    struct Dry;
    impl Random for Dry {
        fn fill(&self, _: &mut [u8]) -> Result<(), RandomError> {
            let detail = "dry".to_owned();
            Err(RandomError::Unavailable { detail })
        }
    }
    let memory = Memory::default();
    let kv = FastlyKv::overwrite_protection_unproven(&memory, Dry);
    let error = done(kv.set_if(&key(), Vec::new(), None)).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert!(memory.written.lock().unwrap().is_empty());
    assert_eq!(format!("{kv:?}"), "FastlyKv { .. }");
}

#[test]
fn a_deleted_key_is_kept_as_long_as_the_store_is_told_and_a_second_at_least() {
    let deleted = |remembered: Duration| {
        let memory = Memory::default();
        let kv = over(&memory).remembering(remembered);
        let stamp = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
        assert_eq!(done(kv.delete_if(&key(), stamp.unwrap())), Ok(true));
        memory.written.lock().unwrap().last().unwrap().1
    };
    let hour = Duration::from_hours(1);
    assert_eq!(deleted(hour), Some(hour));
    assert_eq!(deleted(Duration::ZERO), Some(Duration::from_secs(1)));
    assert_eq!(
        deleted(Duration::from_millis(1_500)),
        Some(Duration::from_millis(1_500))
    );
    assert_eq!(
        FastlyKv::<&Memory, SystemRandom>::REMEMBERED,
        Duration::from_hours(24)
    );
}
