use std::future::{Future, ready};
use std::sync::{Arc, Mutex};

use lunarlight_testkit::{key, sendable};

use super::*;
use crate::current::{Current, CurrentKv};
use crate::testing::{a_credential, now};

/// A store that notes what it was asked, and answers each question its own way.
#[derive(Default)]
struct Noted(Mutex<Vec<String>>);

impl Noted {
    fn note(&self, asked: String) {
        self.0.lock().unwrap().push(asked);
    }

    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

impl Current for Noted {}

impl Kv for Noted {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        self.note(format!("get {key:?}"));
        ready(Ok(Some(Stamped {
            value: b"got".to_vec(),
            versionstamp: Versionstamp("1".to_owned()),
        })))
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        self.note(format!("set {key:?} {value:?} {expected:?}"));
        ready(Ok(Some(Versionstamp("2".to_owned()))))
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.note(format!("delete {key:?} {expected:?}"));
        ready(Ok(true))
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.note(format!("list {prefix:?}"));
        ready(Ok(vec![Pair {
            key: prefix.to_vec(),
            value: b"listed".to_vec(),
        }]))
    }
}

/// Asks `kv` each question once, as a component generic over the port does.
async fn all_four(kv: impl Kv) -> Result<(), StoreError> {
    let key = ["notes".to_owned(), "1".to_owned()];
    let stamped = kv.get(&key).await?.expect("the store has an answer");
    assert_eq!(stamped.value, b"got");
    let next = kv
        .set_if(&key, b"new".to_vec(), Some(stamped.versionstamp))
        .await?;
    assert_eq!(next, Some(Versionstamp("2".to_owned())));
    assert!(kv.delete_if(&key, Versionstamp("2".to_owned())).await?);
    let listed = kv.list(&key).await?;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].key, key);
    assert_eq!(listed[0].value, b"listed");
    Ok(())
}

const ASKED: [&str; 4] = [
    r#"get ["notes", "1"]"#,
    r#"set ["notes", "1"] [110, 101, 119] Some(Versionstamp("1"))"#,
    r#"delete ["notes", "1"] Versionstamp("2")"#,
    r#"list ["notes", "1"]"#,
];

#[test]
fn a_store_answers_the_same_however_it_is_held() {
    let kv = Noted::default();
    now(all_four(&kv)).unwrap();
    assert_eq!(kv.asked(), ASKED);
    let erased: &dyn DynKv = &kv;
    now(all_four(erased)).unwrap();
    assert_eq!(kv.asked(), ASKED);
    let boxed: Box<dyn DynKv + '_> = Box::new(&kv);
    now(all_four(boxed)).unwrap();
    assert_eq!(kv.asked(), ASKED);
    let sendable: Box<dyn DynKv + Send + '_> = Box::new(&kv);
    now(all_four(sendable)).unwrap();
    assert_eq!(kv.asked(), ASKED);
    let kv = Arc::new(kv);
    now(all_four(Arc::clone(&kv))).unwrap();
    assert_eq!(kv.asked(), ASKED);
    now(all_four(CurrentKv::new(Arc::clone(&kv)))).unwrap();
    assert_eq!(kv.asked(), ASKED);
}

/// A store that reads its keys and its pages in a way of its own.
struct Apart(Arc<Noted>);

impl Current for Apart {}

impl Kv for Apart {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        self.0.get(key)
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        self.0.set_if(key, value, expected)
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.0.delete_if(key, expected)
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.0.list(prefix)
    }

    fn keys(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Vec<String>>, StoreError>> + Send {
        self.0.note(format!("keys {prefix:?}"));
        ready(Ok(vec![prefix.to_vec()]))
    }

    fn page(
        &self,
        prefix: &[String],
        _: Option<Cursor>,
        _: PageSize,
    ) -> impl Future<Output = Result<Page, StoreError>> + Send {
        self.0.note(format!("page {prefix:?}"));
        ready(Ok(Page {
            keys: vec![prefix.to_vec()],
            next: None,
        }))
    }

    fn one_wins(&self) -> bool {
        false
    }

    fn keeps(&self, key: &[String]) -> Result<(), StoreError> {
        Err(StoreError::refused(format!("keeps {key:?}")))
    }
}

#[test]
fn a_current_store_whose_type_is_forgotten_is_asked_as_it_answers() {
    let noted = Arc::new(Noted::default());
    let kv = CurrentKv::new(Apart(Arc::clone(&noted)));
    let prefix = ["notes".to_owned()];
    assert_eq!(now(kv.keys(&prefix)).unwrap(), [prefix.to_vec()]);
    let size = PageSize::new(1).unwrap();
    let page = now(sendable(kv.page(&prefix, None, size))).unwrap();
    assert_eq!(page.keys, [prefix.to_vec()]);
    assert_eq!(noted.asked(), [r#"keys ["notes"]"#, r#"page ["notes"]"#]);
    assert!(!kv.one_wins());
    assert!(CurrentKv::new(Noted::default()).one_wins());
    let unkept = StoreError::refused(r#"keeps ["notes"]"#);
    assert_eq!(kv.keeps(&prefix), Err(unkept));
    assert_eq!(format!("{kv:?}"), "CurrentKv { .. }");
}

#[test]
fn a_store_that_reads_no_keys_alone_answers_those_it_lists() {
    let kv = Noted::default();
    let prefix = ["notes".to_owned()];
    assert_eq!(now(kv.keys(&prefix)).unwrap(), [prefix.to_vec()]);
    let erased: Box<dyn DynKv + Send + '_> = Box::new(&kv);
    let keys = now(sendable(erased.keys(&prefix))).unwrap();
    assert_eq!(keys, [prefix.to_vec()]);
    assert_eq!(kv.asked(), [r#"list ["notes"]"#; 2]);
}

/// A store of keys alone, which lists them in the order it was given them.
struct Shelf(Vec<Vec<String>>);

impl Kv for Shelf {
    fn get(
        &self,
        _: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        ready(Ok(None))
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        ready(Ok(None))
    }

    fn delete_if(
        &self,
        _: &[String],
        _: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        ready(Ok(false))
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        let under = self
            .0
            .iter()
            .filter(|key| key.starts_with(prefix) && key.len() > prefix.len());
        let pairs = under.map(|key| Pair {
            key: key.clone(),
            value: Vec::new(),
        });
        ready(Ok(pairs.collect()))
    }
}

#[test]
fn a_store_that_reads_all_its_keys_pages_them_in_the_order_of_their_parts() {
    let notes = key(&["notes"]);
    let kv = Shelf(vec![
        key(&["notes", "c"]),
        key(&["drafts", "a"]),
        key(&["notes", "a"]),
        key(&["notes", "b"]),
    ]);
    let two = PageSize::new(2).unwrap();
    let first = now(kv.page(&notes, None, two)).unwrap();
    assert_eq!(first.keys, [key(&["notes", "a"]), key(&["notes", "b"])]);
    assert_eq!(
        first.next,
        Cursor::after(&notes, &key(&["notes", "b"])).ok()
    );
    assert!(first.next.is_some());
    let erased: Box<dyn DynKv + Send + '_> = Box::new(&kv);
    let last = now(sendable(erased.page(&notes, first.next, two))).unwrap();
    assert_eq!(last.keys, [key(&["notes", "c"])]);
    assert_eq!(last.next, None);
    let whole = now(kv.page(&[], None, PageSize::new(4).unwrap())).unwrap();
    assert_eq!(whole.keys.first(), Some(&key(&["drafts", "a"])));
    assert_eq!(whole.keys.len(), 4);
    assert_eq!(whole.next, None);
}

/// A store whose host promises no single winner.
struct Unproven(crate::MemoryKv);

impl Kv for Unproven {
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

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }

    fn one_wins(&self) -> bool {
        false
    }
}

#[test]
fn a_store_says_whether_one_of_several_writers_wins_through_whatever_holds_it() {
    assert!(Noted::default().one_wins());
    let unproven = Unproven(crate::MemoryKv::new());
    let erased: Box<dyn DynKv + Send + '_> = Box::new(&unproven);
    assert!(!erased.one_wins());
    drop(erased);
    assert!(!Arc::new(unproven).one_wins());
}

#[test]
fn a_store_that_reads_all_its_keys_refuses_a_cursor_of_another_prefix() {
    let kv = Shelf(vec![key(&["notes", "a"]), key(&["drafts", "a"])]);
    let one = PageSize::new(1).unwrap();
    let cursor = Cursor::after(&key(&["notes"]), &key(&["notes", "a"])).unwrap();
    let refused = now(kv.page(&key(&["drafts"]), Some(cursor), one)).unwrap_err();
    assert_eq!(refused.failed(), crate::FailedKind::Refused);
    assert_eq!(
        refused.reason(),
        "a cursor is asked of the prefix it was answered for"
    );
}

#[test]
fn a_question_is_a_future_another_thread_may_take() {
    let shared: Arc<dyn DynKv + Send> = Arc::new(Noted::default());
    now(sendable(async move { shared.list(&[]).await })).unwrap();
}

#[test]
fn neither_a_key_nor_a_value_is_printed() {
    let credential = a_credential();
    let stamped = Stamped {
        value: credential.clone().into_bytes(),
        versionstamp: Versionstamp("7".to_owned()),
    };
    assert_eq!(
        format!("{stamped:?}"),
        r#"Stamped { value: [REDACTED], versionstamp: Versionstamp("7") }"#
    );
    let pair = Pair {
        key: vec!["sessions".to_owned(), credential.clone()],
        value: credential.into_bytes(),
    };
    assert_eq!(
        format!("{pair:?}"),
        "Pair { key: [REDACTED], value: [REDACTED] }"
    );
}

/// A batch of one write, which makes `["notes", "1"]`.
fn one_made() -> Vec<crate::Write> {
    vec![crate::Write::Set {
        key: key(&["notes", "1"]),
        value: b"one".to_vec(),
        expected: None,
    }]
}

#[test]
fn a_store_that_writes_nothing_together_refuses_every_batch_that_holds_a_write() {
    let kv = Noted::default();
    assert_eq!(kv.together(), 0);
    let refused = now(kv.write_together(one_made())).unwrap_err();
    assert_eq!(refused.failed(), crate::FailedKind::Refused);
    assert_eq!(refused.reason(), "the store writes no keys together");
    let erased: Box<dyn DynKv + Send + '_> = Box::new(&kv);
    assert_eq!(erased.together(), 0);
    assert!(now(sendable(erased.write_together(one_made()))).is_err());
    let none = now(kv.write_together(Vec::new())).unwrap();
    assert_eq!(none, crate::Together::Written(Vec::new()));
    assert!(kv.asked().is_empty(), "a store was asked to write");
}

#[test]
fn a_store_writes_together_through_whatever_holds_it() {
    let memory = Arc::new(crate::MemoryKv::new());
    let erased: Box<dyn DynKv + Send + '_> = Box::new(Arc::clone(&memory));
    assert_eq!(erased.together(), usize::MAX);
    let written = now(sendable(erased.write_together(one_made()))).unwrap();
    let crate::Together::Written(stamps) = written else {
        panic!("the batch was not written: {written:?}");
    };
    let made = now(memory.get(&key(&["notes", "1"]))).unwrap().unwrap();
    assert_eq!(stamps, [Some(made.versionstamp)]);
    let current = CurrentKv::new(Arc::clone(&memory));
    assert_eq!(current.together(), usize::MAX);
    let again = now(current.write_together(one_made())).unwrap();
    assert_eq!(again, crate::Together::moved(&one_made(), 0).unwrap());
}

#[test]
fn a_key_is_as_long_as_its_parts_and_a_byte_for_each() {
    assert_eq!(key_bytes(&key(&[])), 0);
    assert_eq!(key_bytes(&key(&["", "ab", "ü"])), 1 + 3 + 3);
    let part = "p".repeat(511);
    assert!(key_held(&key(&[&part]), MOST_KEY_BYTES).is_ok());
    let longer = key_held(&key(&[&part, ""]), MOST_KEY_BYTES).unwrap_err();
    assert_eq!(longer.failed(), crate::FailedKind::Refused);
    assert_eq!(
        longer.reason(),
        "the key is longer than the 512 bytes the store keeps, its parts' and one for each part"
    );
}

#[test]
fn a_value_is_held_to_the_bytes_a_store_keeps() {
    assert!(value_held(&[0; 4], 4).is_ok());
    let larger = value_held(&[0; 5], 4).unwrap_err();
    assert_eq!(larger.failed(), crate::FailedKind::Refused);
    assert_eq!(
        larger.reason(),
        "the value is larger than the 4 bytes the store keeps"
    );
}

#[test]
fn a_store_that_names_no_bound_keeps_the_portable_key_and_any_value() {
    let noted = Noted::default();
    assert_eq!(noted.most_key(), MOST_KEY_BYTES);
    assert_eq!(noted.most_value(), usize::MAX);
    let held = crate::MemoryKv::holding(7);
    let erased: Box<dyn DynKv + Send + '_> = Box::new(&held);
    assert_eq!(erased.most_key(), MOST_KEY_BYTES);
    assert_eq!(erased.most_value(), 7);
    drop(erased);
    let held = Arc::new(held);
    assert_eq!(held.most_value(), 7);
    let forgotten = CurrentKv::new(crate::MemoryKv::holding(7));
    assert_eq!(
        (forgotten.most_key(), forgotten.most_value()),
        (MOST_KEY_BYTES, 7)
    );
    let forgotten = CurrentKv::new(Shorter);
    assert_eq!(forgotten.most_key(), 100);
}

/// A store that keeps a key of 100 bytes.
struct Shorter;

impl Current for Shorter {}

impl Kv for Shorter {
    fn get(
        &self,
        _: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        ready(Ok(None))
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        ready(Ok(None))
    }

    fn delete_if(
        &self,
        _: &[String],
        _: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        ready(Ok(false))
    }

    fn list(&self, _: &[String]) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        ready(Ok(Vec::new()))
    }

    fn most_key(&self) -> usize {
        100
    }
}
