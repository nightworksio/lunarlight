use std::collections::BTreeMap;
use std::sync::Mutex;

use lunarlight_rand::{RandomError, SystemRandom};
use lunarlight_store::FailedKind;
use lunarlight_testkit::conformance::{
    kv_conformance, lease_conformance, limit_conformance, reads_a_page_alone,
};

use super::*;
use crate::layout::Names;

/// A value, its metadata and its generation.
type Held = (Vec<u8>, String, u64);

/// What a write replaced, and how long it is kept.
type Wrote = (Option<u64>, Option<Duration>);

/// A store in memory, as lenient as Viceroy: a write that names a generation succeeds
/// where there is no item. It takes the names Fastly does, and no other is asked of it.
#[derive(Default)]
struct Memory {
    items: Mutex<BTreeMap<String, Held>>,
    written: Mutex<Vec<Wrote>>,
    /// Another writer, who comes between the next read and the write after it.
    between: Mutex<Option<&'static str>>,
    /// Another writer, who writes this value right after the next write.
    after: Mutex<Option<&'static [u8]>>,
    /// How many times an item was read.
    reads: Mutex<usize>,
}

impl Memory {
    fn put(&self, name: &str, value: &[u8], metadata: &str) {
        let mut written = self.written.lock().unwrap();
        written.push((None, None));
        let generation = u64::try_from(written.len()).unwrap();
        drop(written);
        let item = (value.to_vec(), metadata.to_owned(), generation);
        self.items.lock().unwrap().insert(name.to_owned(), item);
    }
}

/// That Fastly takes `name`, of an item or the start of one: no more than 1024
/// bytes, none of the characters it refuses, and no `.` at its start.
fn takes(name: &str) {
    let refused = ['#', ';', '?', '^', '|', '\n', '\r'];
    let taken = name.len() <= 1024 && !name.contains(refused) && !name.starts_with('.');
    assert!(taken, "{name}");
}

impl Items for &Memory {
    fn name(&self) -> &'static str {
        "memory"
    }

    fn read(&self, name: &str) -> Result<Option<Item>, StoreError> {
        takes(name);
        let mut reads = self.reads.lock().unwrap();
        *reads = reads.saturating_add(1);
        drop(reads);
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
        takes(name);
        let there = self.items.lock().unwrap().get(name).map(|item| item.2);
        if there.is_some() && there != write.replaces {
            return Ok(false);
        }
        self.put(name, &write.value, &write.metadata);
        let last = (write.replaces, write.kept);
        *self.written.lock().unwrap().last_mut().unwrap() = last;
        if let Some(value) = self.after.lock().unwrap().take() {
            self.put(name, value, "");
        }
        Ok(true)
    }

    fn names(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        takes(prefix);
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
    lunarlight_testkit::answered(future).unwrap()
}

fn key() -> Vec<String> {
    vec!["a".to_owned()]
}

#[test]
fn the_logic_passes_the_suite() {
    done(kv_conformance().run(&over(&Memory::default()))).unwrap();
}

/// The name is held to Fastly's 1024 bytes, not the key to a third of them.
#[test]
fn a_key_is_kept_wherever_its_name_fits_and_refused_in_every_store_s_words_past_it() {
    let memory = Memory::default();
    for kv in [over(&memory), laid_out(&memory)] {
        assert_eq!(kv.most_key(), 341);
        let longest = vec!["k".repeat(1023)];
        assert_eq!(kv.keeps(&longest), Ok(()));
        let made = done(kv.set_if(&longest, b"1".to_vec(), None)).unwrap();
        assert!(done(kv.get(&longest)).unwrap().is_some());
        assert_eq!(done(kv.delete_if(&longest, made.unwrap())), Ok(true));
        let longer = vec!["k".repeat(1025)];
        let refused = key_held(&longer, 341).err();
        assert_eq!(kv.keeps(&longer).err(), refused);
        assert_eq!(done(kv.set_if(&longer, Vec::new(), None)).err(), refused);
        let stamp = Versionstamp("1".to_owned());
        assert_eq!(done(kv.get(&longer)), Ok(None));
        assert_eq!(done(kv.delete_if(&longer, stamp)), Ok(false));
        assert_eq!(done(kv.list(&longer)), Ok(Vec::new()));
        assert_eq!(done(kv.keys(&longer)), Ok(Vec::new()));
    }
}

/// An empty part joined to the prefix adds nothing to it, so an item may have
/// the prefix itself for its name, 1024 bytes long.
#[test]
fn a_prefix_as_long_as_a_name_may_be_is_the_name_of_the_key_it_ends() {
    let memory = Memory::default();
    let kv = laid_out(&memory);
    let prefix = vec!["k".repeat(1023)];
    let under = vec![prefix[0].clone(), String::new()];
    done(kv.set_if(&under, b"1".to_vec(), None))
        .unwrap()
        .unwrap();
    assert_eq!(done(kv.keys(&prefix)), Ok(vec![under]));
}

/// Fastly has no item of no name, which one empty part joined to none has.
#[test]
fn a_key_whose_parts_are_joined_to_no_name_is_refused_where_it_is_written() {
    let memory = Memory::default();
    let kv = laid_out(&memory);
    let empty = vec![String::new()];
    let refused = done(kv.set_if(&empty, Vec::new(), None)).unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert_eq!(
        refused.reason(),
        "a key whose first part is empty is given no name Fastly has an item of"
    );
    assert_eq!(done(kv.get(&empty)), Ok(None));
    assert!(done(over(&memory).set_if(&empty, Vec::new(), None)).is_ok());
}

/// What Fastly refuses in a name is escaped in every layout, as the store in
/// memory holds each name to.
#[test]
fn a_key_of_what_fastly_refuses_in_a_name_is_kept_in_every_layout() {
    let memory = Memory::default();
    for kv in [over(&memory), laid_out(&memory)] {
        for part in ["#;?^|\r\n", ".", "..", ".well-known/acme-challenge/a", "a."] {
            let key = vec![part.to_owned(), part.to_owned()];
            let made = done(kv.set_if(&key, b"1".to_vec(), None)).unwrap();
            let under = done(kv.keys(&key[..1])).unwrap();
            assert_eq!(under, std::slice::from_ref(&key), "{part}");
            assert_eq!(done(kv.delete_if(&key, made.unwrap())), Ok(true));
        }
    }
}

#[test]
fn it_never_says_that_one_of_several_writers_wins() {
    assert!(!over(&Memory::default()).one_wins());
}

#[test]
fn a_lease_over_the_logic_passes_its_suite() {
    done(lease_conformance().run(&over(&Memory::default()))).unwrap();
}

#[test]
fn limits_over_the_logic_pass_their_suite() {
    done(limit_conformance().run(&over(&Memory::default()))).unwrap();
}

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
#[test]
fn a_store_of_fastly_passes_the_suite() {
    let store = crate::Fastly::open("lunarlight-test").unwrap();
    let kv = FastlyKv::overwrite_protection_unproven(store, SystemRandom);
    done(kv_conformance().run(&kv)).unwrap();
    done(lease_conformance().run(&kv)).unwrap();
    done(limit_conformance().run(&kv)).unwrap();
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
    for stamp in ["0123", Layout::TOMBSTONE] {
        let stamp = Versionstamp(stamp.to_owned());
        let expected = Some(stamp.clone());
        assert_eq!(done(kv.set_if(&key(), b"1".to_vec(), expected)), Ok(None));
        assert_eq!(done(kv.delete_if(&key(), stamp)), Ok(false));
        memory.put("a~", b"", Layout::TOMBSTONE);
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
fn a_deleted_key_is_kept_as_long_as_asked_and_a_second_at_least() {
    for (asked, kept) in [
        (Duration::from_mins(5), Duration::from_mins(5)),
        (Duration::from_millis(10), Duration::from_secs(1)),
    ] {
        let memory = Memory::default();
        let kv = over(&memory).remembering(asked);
        let stamp = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
        assert_eq!(done(kv.delete_if(&key(), stamp.unwrap())), Ok(true));
        let last = *memory.written.lock().unwrap().last().unwrap();
        assert_eq!(last, (Some(1), Some(kept)));
    }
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
            Err(RandomError::unavailable("dry"))
        }
    }
    let memory = Memory::default();
    let kv = FastlyKv::overwrite_protection_unproven(&memory, Dry);
    let error = done(kv.set_if(&key(), Vec::new(), None)).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert!(memory.written.lock().unwrap().is_empty());
    assert_eq!(format!("{kv:?}"), "FastlyKv { .. }");
}

/// The layout of a store another program writes: names joined by `/`, Fastly's
/// generation as the versionstamp, and its own tombstone.
fn theirs() -> Layout {
    Layout {
        names: Names::Joined('/'),
        stamps: Stamps::Generation,
        tombstone: "test:gone".to_owned(),
    }
}

fn laid_out(memory: &Memory) -> FastlyKv<&Memory, SystemRandom> {
    over(memory).laid_out(theirs()).unwrap()
}

#[test]
fn the_logic_passes_the_suite_in_another_layout() {
    done(kv_conformance().run(&laid_out(&Memory::default()))).unwrap();
    done(lease_conformance().run(&laid_out(&Memory::default()))).unwrap();
    done(limit_conformance().run(&laid_out(&Memory::default()))).unwrap();
}

#[test]
fn a_store_written_in_another_layout_reads_as_it_was_written() {
    let memory = Memory::default();
    memory.put("records/a", b"1", "");
    memory.put("records/b", b"", "test:gone");
    memory.put("records/c/d", b"2", "theirs");
    let kv = laid_out(&memory);
    let records = || vec!["records".to_owned()];
    let at = |part: &str| [records(), vec![part.to_owned()]].concat();
    let found = done(kv.get(&at("a"))).unwrap().unwrap();
    assert_eq!(found.value, b"1");
    assert_eq!(found.versionstamp, Versionstamp("1".to_owned()));
    assert_eq!(done(kv.get(&at("b"))), Ok(None));
    let mut listed = done(kv.list(&records())).unwrap();
    listed.sort_by(|one, other| one.key.cmp(&other.key));
    let keys: Vec<Vec<String>> = listed.into_iter().map(|pair| pair.key).collect();
    assert_eq!(keys, [at("a"), [at("c"), vec!["d".to_owned()]].concat()]);

    // A write keeps no metadata, and answers the generation it made.
    let stale = Some(Versionstamp("2".to_owned()));
    assert_eq!(done(kv.set_if(&at("a"), b"x".to_vec(), stale)), Ok(None));
    let set = done(kv.set_if(&at("a"), b"3".to_vec(), Some(found.versionstamp)));
    assert_eq!(set, Ok(Some(Versionstamp("4".to_owned()))));
    let held = memory.items.lock().unwrap().get("records/a").cloned();
    assert_eq!(held, Some((b"3".to_vec(), String::new(), 4)));
    // A deleted key is made again over its tombstone, at its generation.
    let made = done(kv.set_if(&at("b"), b"5".to_vec(), None)).unwrap();
    assert_eq!(made, Some(Versionstamp("5".to_owned())));
    assert_eq!(
        memory.written.lock().unwrap().last(),
        Some(&(Some(2), None))
    );
    // A delete leaves the tombstone the layout names.
    assert_eq!(
        done(kv.delete_if(&at("a"), Versionstamp("4".to_owned()))),
        Ok(true)
    );
    let held = memory.items.lock().unwrap().get("records/a").cloned();
    assert_eq!(held, Some((Vec::new(), "test:gone".to_owned(), 6)));
}

#[test]
fn a_write_whose_key_was_deleted_since_answers_a_stamp_nothing_holds() {
    let memory = Memory::default();
    let kv = laid_out(&memory);
    memory.put("a", b"", "test:gone");
    let none = Versionstamp(String::new());
    assert_eq!(kv.made("a", b""), Ok(none.clone()));
    assert_eq!(kv.made("b", b""), Ok(none.clone()));
    memory.put("a", b"1", "");
    assert_eq!(kv.made("a", b"1"), Ok(Versionstamp("2".to_owned())));
    assert_eq!(kv.made("a", b"2"), Ok(none.clone()));
    assert_eq!(done(kv.delete_if(&key(), none)), Ok(false));
}

#[test]
fn a_write_another_came_after_answers_a_stamp_nothing_holds() {
    let memory = Memory::default();
    let kv = laid_out(&memory);
    // Theirs is written between ours and its read back, and its generation is no
    // versionstamp of ours: a write at it would lose theirs, which was never read.
    *memory.after.lock().unwrap() = Some(b"theirs");
    let none = Versionstamp(String::new());
    let made = done(kv.set_if(&key(), b"ours".to_vec(), None));
    assert_eq!(made, Ok(Some(none.clone())));
    assert_eq!(
        done(kv.set_if(&key(), b"lost".to_vec(), Some(none))),
        Ok(None)
    );
    let there = done(kv.get(&key())).unwrap().unwrap();
    assert_eq!(there.value, b"theirs");
    // The same value, written after ours, is what the caller wrote: its
    // generation is answered.
    *memory.after.lock().unwrap() = Some(b"same");
    let expected = Some(there.versionstamp);
    let made = done(kv.set_if(&key(), b"same".to_vec(), expected));
    assert_eq!(made, Ok(Some(Versionstamp("4".to_owned()))));
}

#[test]
fn every_error_names_the_store() {
    let memory = Memory::default();
    let kv = over(&memory);
    let error = done(kv.get(&[])).unwrap_err();
    assert_eq!(
        error.reason(),
        "the KV store memory: a key has at least one part"
    );
    memory.put("a~", b"", "");
    for error in [
        done(kv.get(&key())).unwrap_err(),
        done(kv.set_if(&key(), Vec::new(), None)).unwrap_err(),
        done(kv.delete_if(&key(), Versionstamp("s".to_owned()))).unwrap_err(),
        done(kv.list(&[])).unwrap_err(),
    ] {
        assert!(
            error.reason().starts_with("the KV store memory: "),
            "{error}"
        );
    }
    let unread = Layout {
        tombstone: String::new(),
        ..Layout::default()
    };
    let refused = over(&memory).laid_out(unread).err().unwrap();
    assert!(
        refused
            .reason()
            .starts_with("the KV store memory: the layout: "),
        "{refused}"
    );
}

fn by_generation(memory: &Memory) -> FastlyKv<&Memory, Undrawn> {
    FastlyKv::generations_overwrite_protection_unproven(memory)
}

#[test]
fn a_store_of_generations_needs_no_generator_and_passes_the_suite() {
    done(kv_conformance().run(&by_generation(&Memory::default()))).unwrap();
    done(lease_conformance().run(&by_generation(&Memory::default()))).unwrap();
    done(limit_conformance().run(&by_generation(&Memory::default()))).unwrap();
    let theirs = |memory| by_generation(memory).laid_out(theirs()).unwrap();
    done(kv_conformance().run(&theirs(&Memory::default()))).unwrap();
}

#[test]
fn a_store_of_generations_keeps_its_names_and_tombstone_and_no_metadata() {
    let memory = Memory::default();
    let kv = by_generation(&memory);
    let made = done(kv.set_if(&key(), b"1".to_vec(), None)).unwrap();
    assert_eq!(made, Some(Versionstamp("1".to_owned())));
    let items = memory.items.lock().unwrap().clone();
    assert_eq!(items.get("a~"), Some(&(b"1".to_vec(), String::new(), 1)));
    drop(items);
    let gone = done(kv.delete_if(&key(), Versionstamp("1".to_owned())));
    assert_eq!(gone, Ok(true));
    let items = memory.items.lock().unwrap();
    assert_eq!(items.get("a~").map(|item| item.1.as_str()), Some("deleted"));
}

#[test]
fn a_store_of_generations_takes_no_layout_whose_stamps_are_drawn() {
    let memory = Memory::default();
    let drawn = Layout {
        tombstone: "test:gone".to_owned(),
        ..Layout::default()
    };
    let refused = by_generation(&memory)
        .laid_out(drawn.clone())
        .err()
        .unwrap();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert_eq!(
        refused.reason(),
        "the KV store memory: the layout: versionstamps are drawn, and this store has nothing to draw them from"
    );
    // One with a generator takes it.
    assert!(over(&memory).laid_out(drawn).is_ok());
}

/// Fastly answers names, and of what they name a page reads the items of its own
/// keys and no other, in either layout.
#[test]
fn a_page_reads_the_items_of_its_own_keys_alone() {
    let memory = Memory::default();
    let reads = || *memory.reads.lock().unwrap();
    done(reads_a_page_alone(&over(&memory), reads)).unwrap();
    let memory = Memory::default();
    let reads = || *memory.reads.lock().unwrap();
    done(reads_a_page_alone(&laid_out(&memory), reads)).unwrap();
}

/// A deleted key keeps its item for a while, and its place on the page, so a run
/// of them is read a page at a time too.
#[test]
fn a_page_of_deleted_keys_holds_none_and_goes_on() {
    let memory = Memory::default();
    let kv = over(&memory);
    let prefix = ["n".to_owned()];
    let at = |name: &str| vec!["n".to_owned(), name.to_owned()];
    memory.put("n~a~", b"", Layout::TOMBSTONE);
    memory.put("n~b~", b"", Layout::TOMBSTONE);
    memory.put("n~c~", b"1", "a stamp");
    let two = PageSize::new(2).unwrap();
    let first = done(kv.page(&prefix, None, two)).unwrap();
    assert_eq!(first.keys, Vec::<Vec<String>>::new());
    assert_eq!(first.next, Cursor::after(&prefix, &at("b")).ok());
    assert_eq!(*memory.reads.lock().unwrap(), 2);
    let last = done(kv.page(&prefix, first.next, two)).unwrap();
    assert_eq!((last.keys, last.next), (vec![at("c")], None));
    let elsewhere = Cursor::after(&["m".to_owned()], &["m".to_owned(), "a".to_owned()]).unwrap();
    let refused = done(kv.page(&prefix, Some(elsewhere), two)).unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert!(
        refused.reason().starts_with("the KV store memory: "),
        "{refused}"
    );
}
