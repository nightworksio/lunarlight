//! The index a pass finds what is due by: the entry of each instance as it
//! is started, sleeps and comes to its end, one that was left behind, an
//! instance that has none, and how much a pass asks of its store.

use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_store::due;
use lunarlight_store::{Cursor, Page, PageSize};

use super::*;

/// The entries kept, each its instant and its id.
fn entries(kv: &FakeKv) -> Vec<(i64, String)> {
    let under = ["lunarlight-workflow", "orders", "due"].map(str::to_owned);
    let keys = answered(kv.keys(&under)).unwrap().unwrap();
    let mut entries: Vec<(i64, String)> = keys
        .iter()
        .map(|key| (due::instant(&key[3]).unwrap(), key[4].clone()))
        .collect();
    entries.sort();
    entries
}

/// Keeps something at `key`, where nothing is.
fn put(kv: &FakeKv, key: &[String], value: &[u8]) {
    let put = answered(kv.set_if(key, value.to_vec(), None)).unwrap();
    assert!(put.unwrap().is_some());
}

/// The record of an open instance of the start `s`, due at `wake`.
fn open(wake: i64) -> Kept {
    Kept {
        failed: None,
        wake,
        start: String::from("s"),
        unread: None,
        input: b"input".to_vec(),
    }
}

#[test]
fn an_instance_has_one_entry_where_it_is_due_and_none_once_it_ended() {
    let refused: fn() -> WorkError = || WorkError::never("refused");
    for (apart, first) in [
        (false, None),
        (true, None),
        (false, Some(refused)),
        (true, Some(refused)),
    ] {
        let (shared, log) = (Shared::new(), Log::default());
        let nap = workflows(&log, Duration::from_hours(1), None);
        let end = workflows(&log, Duration::ZERO, first);
        // Over a store that makes writes together, and one that does not.
        let (one, other) = (
            shared.engine("a"),
            Meddling::new(&shared.kv, "none", |_| ()).engine(&shared.clock),
        );
        let run = |workflows: &Workflows| {
            let (name, id) = (name(), id("o-1"));
            if apart {
                answered(other.run(workflows, &name, &id)).unwrap()
            } else {
                answered(one.run(workflows, &name, &id)).unwrap()
            }
        };
        shared.clock.advance(Duration::from_secs(5));
        let created = if apart {
            answered(other.create(&name(), &id("o-1"), b"input".to_vec()))
        } else {
            answered(one.create(&name(), &id("o-1"), b"input".to_vec()))
        };
        assert_eq!(created.unwrap(), Ok(Started::Created));
        assert_eq!(entries(&shared.kv), [(5_000, "o-1".to_owned())]);
        if first.is_none() {
            assert_eq!(run(&nap), Ok(Came::Asleep));
            assert_eq!(entries(&shared.kv), [(3_605_000, "o-1".to_owned())]);
            shared.clock.advance(Duration::from_hours(1));
        }
        let came = run(&end).unwrap();
        let wanted = first.map_or(Came::Done, |_| Came::Failed);
        assert_eq!(came, wanted, "{apart}");
        assert_eq!(entries(&shared.kv), Vec::new());
    }
}

#[test]
fn an_instance_with_no_entry_is_found_as_a_pass_looks_it_over() {
    let (shared, log) = (Shared::new(), Log::default());
    // A runner that stopped once it had written the record left no entry.
    for n in 0..25 {
        let at = key("orders", "instances", &format!("o-{n:02}"));
        put(&shared.kv, &at, &open(60_000).written());
    }
    let engine = shared.engine("a");
    let workflows = workflows(&log, Duration::ZERO, None);
    // Ten are looked over by each pass, each after those before.
    for found in [10, 20, 25] {
        let ran = answered(engine.run_due(&workflows)).unwrap();
        assert_eq!(ran, Ok(Ran::default()));
        assert_eq!(entries(&shared.kv).len(), found);
    }
    shared.clock.advance(Duration::from_mins(1));
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(ran.done, 25);
    // One that is due runs in the pass that finds it.
    put(
        &shared.kv,
        &key("orders", "instances", "z-1"),
        &open(0).written(),
    );
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(ran.done, 1);
}

#[test]
fn an_entry_that_leads_to_no_instance_due_under_it_is_let_go_of() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    let kept = open(60_000);
    put(
        &shared.kv,
        &key("orders", "instances", "o-1"),
        &kept.written(),
    );
    put(&shared.kv, &entry("orders", "o-1", &kept), b"1");
    // Of an instant it was due at before, of a start before, of an instance
    // that is gone, of no instance's id, and no entry at all.
    let before = open(0);
    let other = Kept {
        start: String::from("r"),
        ..open(0)
    };
    let mut longer = entry("orders", "o-1", &before);
    longer.push("x".to_owned());
    for left in [
        entry("orders", "o-1", &before),
        entry("orders", "o-1", &other),
        entry("orders", "gone", &before),
        entry("orders", "no id", &before),
        longer,
    ] {
        put(&shared.kv, &left, b"1");
    }
    let workflows = workflows(&log, Duration::ZERO, None);
    let ran = answered(engine.run_due(&workflows)).unwrap();
    assert_eq!(ran, Ok(Ran::default()));
    assert_eq!(entries(&shared.kv), [(60_000, "o-1".to_owned())]);
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn an_entry_of_a_record_no_version_reads_is_told_of_at_each_pass() {
    let (shared, log) = (Shared::new(), Log::default());
    // Ten others stand before it, so that the first look does not reach it.
    for n in 0..10 {
        let at = key("orders", "instances", &format!("a-{n}"));
        put(&shared.kv, &at, &open(60_000).written());
    }
    let at = key("orders", "instances", "o-1");
    put(&shared.kv, &at, b"something else");
    put(&shared.kv, &entry("orders", "o-1", &open(0)), b"1");
    let engine = shared.engine("a");
    let workflows = workflows(&log, Duration::ZERO, None);
    for _ in 0..2 {
        let stopped = answered(engine.run_due(&workflows)).unwrap();
        assert_eq!(stopped.unwrap_err().reason(), StopKind::Unreadable);
    }
    assert_eq!(entries(&shared.kv).first(), Some(&(0, "o-1".to_owned())));
}

#[test]
fn a_store_that_fails_as_the_index_is_read_fails_the_pass() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    // The last thing a look asks for is the entry of what it looks over.
    let failing = |kv: &FakeKv| kv.fail_next(away());
    let engine = Meddling::new(&shared.kv, "due", failing).engine(&shared.clock);
    let workflows = workflows(&log, Duration::ZERO, None);
    let stopped = answered(engine.run_due(&workflows)).unwrap();
    assert_eq!(stopped.unwrap_err().reason(), StopKind::Unreached);
    assert!(log.lock().unwrap().is_empty());
    let ran = answered(engine.run_due(&workflows)).unwrap();
    assert_eq!(ran.map(|ran| ran.done), Ok(1));
}

#[test]
fn what_has_been_due_longest_runs_first() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    for of in ["c", "a", "b"] {
        let (name, id) = (name(), id(of));
        let created = engine.create(&name, &id, of.as_bytes().to_vec());
        assert_eq!(answered(created).unwrap(), Ok(Started::Created));
        shared.clock.advance(Duration::from_secs(1));
    }
    let ran = Arc::clone(&log);
    let body = move |_: Steps, of: String| {
        ran.lock().unwrap().push(of);
        std::future::ready(Ok::<(), StopError>(()))
    };
    let workflows = Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap();
    assert_eq!(
        answered(engine.run_due(&workflows)).unwrap().unwrap().done,
        3
    );
    assert_eq!(*log.lock().unwrap(), ["c", "a", "b"]);
}

/// A store that counts the calls it is asked for, and never lists a value.
struct Counting {
    kv: Arc<FakeKv>,
    asked: Arc<AtomicUsize>,
}

impl Counting {
    fn asked(&self) -> &FakeKv {
        self.asked.fetch_add(1, Ordering::Relaxed);
        &self.kv
    }
}

impl Current for Counting {}

impl Kv for Counting {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.asked().get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.asked().set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.asked().delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        // The names of the workflows, and nothing of an instance.
        assert!(prefix.get(1).is_some_and(|part| part == "_workflows"));
        self.asked().list(prefix).await
    }

    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        self.asked().keys(prefix).await
    }

    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        self.asked().page(prefix, after, size).await
    }
}

#[test]
fn a_pass_asks_as_much_of_its_store_however_many_instances_sleep() {
    let asked = |asleep: usize| {
        let (shared, log) = (Shared::new(), Log::default());
        for n in 0..asleep {
            let (id, kept) = (format!("o-{n:04}"), open(3_600_000));
            put(
                &shared.kv,
                &key("orders", "instances", &id),
                &kept.written(),
            );
            put(&shared.kv, &entry("orders", &id, &kept), b"1");
        }
        started(&shared.engine("a"), "a-1");
        let asked = Arc::new(AtomicUsize::new(0));
        let store = Counting {
            kv: Arc::clone(&shared.kv),
            asked: Arc::clone(&asked),
        };
        let random = FakeRandom::seeded(1);
        let engine = Engine::new(store, shared.clock.clone(), random, "b", LEASE).unwrap();
        let workflows = workflows(&log, Duration::ZERO, None);
        let ran = answered(engine.run_due(&workflows)).unwrap();
        assert_eq!(ran.map(|ran| ran.done), Ok(1));
        asked.load(Ordering::Relaxed)
    };
    assert_eq!(asked(20), asked(300));
}

#[test]
fn an_instance_of_more_steps_than_a_page_is_let_go_of_whole() {
    let shared = Shared::new();
    let engine = shared.engine("a");
    put(&shared.kv, &key("orders", "done", "o-1"), b"s");
    for n in 0..250 {
        let mut step = steps("orders", "o-1", "s");
        step.push(format!("item-{n}/1"));
        put(&shared.kv, &step, b"d");
    }
    let forgot = answered(engine.forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot, Ok(true));
    assert_eq!(shared.keys(), Vec::<String>::new());
}

#[test]
fn a_pass_runs_no_more_of_a_workflow_than_it_is_told_and_the_next_goes_on() {
    let (shared, log) = (Shared::new(), Log::default());
    for of in ["o-1", "o-2", "o-3", "o-4"] {
        started(&shared.engine("a"), of);
        shared.clock.advance(Duration::from_secs(1));
    }
    // The first is no instance, and another runner holds the second: neither
    // takes the turn of one that runs.
    let first = key("orders", "instances", "o-1");
    let held = kept_at(&shared.kv, &first).unwrap();
    let over = shared
        .kv
        .set_if(&first, b"something else".to_vec(), Some(held.versionstamp));
    assert!(answered(over).unwrap().unwrap().is_some());
    let leases = Arc::clone(&shared.engine("b").leases);
    let taken = answered(leases.lease("orders/o-2").take("b/0")).unwrap();
    assert!(matches!(taken, Ok(Taken::Held(_))));
    let workflows = workflows(&log, Duration::ZERO, None);
    // None is taken for one, which is the least.
    let engine = shared.engine("a").most_runs(0);
    for (third, fourth) in [
        (Status::Done, Status::Running),
        (Status::Done, Status::Done),
    ] {
        let stopped = answered(engine.run_due(&workflows)).unwrap();
        assert_eq!(stopped.unwrap_err().reason(), StopKind::Unreadable);
        assert_eq!(status(&engine, "o-3"), Some(third));
        assert_eq!(status(&engine, "o-4"), Some(fourth));
    }
    assert_eq!(status(&engine, "o-2"), Some(Status::Running));
}

#[test]
fn an_instance_that_ran_is_counted_whatever_became_of_the_store() {
    let (shared, log) = (Shared::new(), Log::default());
    for of in ["o-1", "o-2"] {
        started(&shared.engine("a"), of);
        shared.clock.advance(Duration::from_secs(1));
    }
    let (kv, ran) = (Arc::clone(&shared.kv), Arc::clone(&log));
    let body = move |_: Steps, _: String| {
        ran.lock().unwrap().push("ran".to_owned());
        kv.fail_next(away());
        std::future::ready(Ok::<(), StopError>(()))
    };
    let workflows = Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap();
    let engine = shared.engine("a").most_runs(1);
    let stopped = answered(engine.run_due(&workflows)).unwrap();
    assert_eq!(stopped.unwrap_err().reason(), StopKind::Unreached);
    assert_eq!(*log.lock().unwrap(), ["ran"]);
}

#[test]
fn a_look_passes_over_a_key_that_is_no_record_and_a_record_that_is_gone() {
    let (shared, log) = (Shared::new(), Log::default());
    let (gone, kept) = (open(60_000), open(120_000));
    let first = key("orders", "instances", "o-1");
    put(&shared.kv, &first, &gone.written());
    let mut deeper = key("orders", "instances", "o-2");
    deeper.push("more".to_owned());
    put(&shared.kv, &deeper, &gone.written());
    let last = key("orders", "instances", "o-3");
    put(&shared.kv, &last, &kept.written());
    // The first is let go of once the look was told of its key.
    let let_go = move |kv: &FakeKv| {
        let there = kept_at(kv, &first).unwrap();
        let deleted = answered(kv.delete_if(&first, there.versionstamp)).unwrap();
        assert_eq!(deleted, Ok(true));
    };
    let engine = Meddling::new(&shared.kv, "instances", let_go)
        .before()
        .engine(&shared.clock);
    let workflows = workflows(&log, Duration::ZERO, None);
    let ran = answered(engine.run_due(&workflows)).unwrap();
    assert_eq!(ran, Ok(Ran::default()));
    // The one that is there is given its entry all the same, and alone.
    assert_eq!(entries(&shared.kv), [(120_000, "o-3".to_owned())]);
    assert!(kept_at(&shared.kv, &deeper).is_some());
}
