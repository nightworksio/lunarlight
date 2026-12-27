//! The steps over a journal in memory, which records each step once and
//! sleeps only where the test lets it: a step replayed from its record, a
//! step of one name in a loop, a try that waits and the next, and each
//! way a step stops.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use lunarlight_backoff::Backoff;
use lunarlight_rand::Undrawn;
use lunarlight_store::{Record, Unfit};
use lunarlight_testkit::{answered, sendable};

use super::*;
use crate::journal::Journal;
use crate::stop::StopKind;

/// A journal in memory: each record by its key, each sleep asked for,
/// whether a sleep is over, and whether what is told of an instance is lost.
#[derive(Default)]
struct Notebook {
    records: Mutex<BTreeMap<String, Vec<u8>>>,
    slept: Mutex<Vec<(String, Duration)>>,
    noted: Mutex<Vec<(String, String)>>,
    awake: AtomicBool,
    lost: AtomicBool,
}

impl Notebook {
    fn keys(&self) -> Vec<String> {
        self.records.lock().unwrap().keys().cloned().collect()
    }

    fn keep(&self, step: &str, record: Vec<u8>) {
        self.records.lock().unwrap().insert(step.to_owned(), record);
    }
}

impl Journal for Notebook {
    fn start(&self) -> &'static str {
        "s1"
    }

    async fn record(&self, step: &str, work: Work) -> Result<Vec<u8>, Stop> {
        let found = self.records.lock().unwrap().get(step).cloned();
        if let Some(found) = found {
            return Ok(found);
        }
        let record = work.done().await;
        self.keep(step, record.clone());
        Ok(record)
    }

    fn sleep(&self, step: &str, wait: Duration) -> impl Future<Output = Result<(), Stop>> + Send {
        self.slept.lock().unwrap().push((step.to_owned(), wait));
        std::future::ready(if self.awake.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(Stop::asleep(SystemTime::UNIX_EPOCH))
        })
    }

    fn note(&self, step: &str, said: &str) -> impl Future<Output = Result<(), Stop>> + Send {
        let noted = (step.to_owned(), said.to_owned());
        self.noted.lock().unwrap().push(noted);
        std::future::ready(if self.lost.load(Ordering::SeqCst) {
            Err(Stop::lost())
        } else {
            Ok(())
        })
    }
}

/// The steps of the instance `o-1` of `orders`, over `notebook`.
fn steps(notebook: &Arc<Notebook>) -> Steps {
    let workflow = WorkflowName::new("orders").unwrap();
    let instance = InstanceId::new("o-1").unwrap();
    Steps::new(&workflow, &instance, Arc::clone(notebook), Undrawn, UNREAD)
}

/// Three tries, ten seconds apart and then twenty, unspread.
const TRIES: Tries = Tries {
    attempts: 3,
    backoff: Backoff {
        first: Duration::from_secs(10),
        longest: Duration::from_mins(1),
        jitter: false,
    },
    ..Tries::STANDARD
};

/// Three passes over what cannot be read, a minute apart and then two.
const UNREAD: Tries = Tries {
    attempts: 3,
    ..Tries::UNREAD
};

/// Work that counts its tries in `tries`, and answers each try's key.
fn counted(
    tries: &Arc<AtomicU32>,
) -> impl Fn(Attempt) -> std::future::Ready<Result<String, Failure>> + Send + Sync + 'static {
    let tries = Arc::clone(tries);
    move |attempt: Attempt| {
        tries.fetch_add(1, Ordering::SeqCst);
        std::future::ready(Ok(attempt.key().to_owned()))
    }
}

#[test]
fn a_step_does_its_work_once_and_a_replay_reads_its_record_back() {
    let notebook = Arc::new(Notebook::default());
    let tries = Arc::new(AtomicU32::new(0));
    let first = steps(&notebook);
    let value: String = answered(first.run("fetch", TRIES, counted(&tries)))
        .unwrap()
        .unwrap();
    assert_eq!(value, "orders/o-1/s1/fetch-1/1");
    let replayed = steps(&notebook);
    let again: String = answered(replayed.run("fetch", TRIES, counted(&tries)))
        .unwrap()
        .unwrap();
    assert_eq!((again, tries.load(Ordering::SeqCst)), (value, 1));
    assert_eq!(notebook.keys(), ["fetch-1/1"]);
}

#[test]
fn each_step_of_one_name_in_a_loop_is_a_step_of_its_own() {
    let notebook = Arc::new(Notebook::default());
    let tries = Arc::new(AtomicU32::new(0));
    let steps = steps(&notebook);
    let keys: Vec<String> = (0..3)
        .map(|_| {
            answered(steps.run("item", TRIES, counted(&tries)))
                .unwrap()
                .unwrap()
        })
        .collect();
    let last: String = answered(steps.run("other", TRIES, counted(&tries)))
        .unwrap()
        .unwrap();
    assert_eq!(
        keys,
        [
            "orders/o-1/s1/item-1/1",
            "orders/o-1/s1/item-2/1",
            "orders/o-1/s1/item-3/1"
        ]
    );
    assert_eq!(last, "orders/o-1/s1/other-1/1");
    assert_eq!(tries.load(Ordering::SeqCst), 4);
}

#[test]
fn a_record_nothing_asks_for_is_passed_over_and_a_renamed_step_does_its_work_again() {
    let notebook = Arc::new(Notebook::default());
    let tries = Arc::new(AtomicU32::new(0));
    for body in [["charge", "wrap"], ["charge", "pack"]] {
        let steps = steps(&notebook);
        for step in body {
            let key: String = answered(steps.run(step, TRIES, counted(&tries)))
                .unwrap()
                .unwrap();
            assert_eq!(key, format!("orders/o-1/s1/{step}-1/1"));
        }
    }
    // The charge was made once, and what was the wrapping twice.
    assert_eq!(tries.load(Ordering::SeqCst), 3);
    assert_eq!(notebook.keys(), ["charge-1/1", "pack-1/1", "wrap-1/1"]);
}

#[test]
fn a_try_that_may_pass_sleeps_its_wait_and_the_next_run_tries_again() {
    let notebook = Arc::new(Notebook::default());
    let tries = Arc::new(AtomicU32::new(0));
    let work = {
        let tries = Arc::clone(&tries);
        move |attempt: Attempt| {
            tries.fetch_add(1, Ordering::SeqCst);
            std::future::ready(match attempt.number() {
                1 => Err(Failure::after("busy", Duration::from_secs(30))),
                _ => Ok(String::from("paid")),
            })
        }
    };
    let work = Arc::new(work);
    let asked = |steps: Steps| {
        let work = Arc::clone(&work);
        async move {
            steps
                .run("pay", TRIES, move |attempt| (*work)(attempt))
                .await
        }
    };
    let slept = answered(asked(steps(&notebook))).unwrap().unwrap_err();
    assert_eq!(slept.reason(), StopKind::Asleep);
    let wait = (String::from("pay-1/1/wait"), Duration::from_secs(30));
    assert_eq!(*notebook.slept.lock().unwrap(), [wait]);
    notebook.awake.store(true, Ordering::SeqCst);
    let paid = answered(asked(steps(&notebook))).unwrap().unwrap();
    assert_eq!((paid.as_str(), tries.load(Ordering::SeqCst)), ("paid", 2));
    assert_eq!(notebook.keys(), ["pay-1/1", "pay-1/2"]);
}

#[test]
fn a_step_tried_as_often_as_it_may_fails_its_instance_with_its_last_reason() {
    let notebook = Arc::new(Notebook::default());
    notebook.awake.store(true, Ordering::SeqCst);
    let steps = steps(&notebook);
    let down = |_: Attempt| std::future::ready(Err::<String, _>(Failure::again("down")));
    let stopped = answered(steps.run("pay", TRIES, down))
        .unwrap()
        .unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Failed);
    let said = "the step `pay` failed: its last try, 3 of 3, failed: down";
    assert_eq!(stopped.said(), said);
    let waits: Vec<Duration> = notebook
        .slept
        .lock()
        .unwrap()
        .iter()
        .map(|(_, wait)| *wait)
        .collect();
    assert_eq!(waits, [Duration::from_secs(10), Duration::from_secs(20)]);
}

#[test]
fn a_step_that_never_passes_fails_its_instance_at_once() {
    let notebook = Arc::new(Notebook::default());
    let steps = steps(&notebook);
    let refused = |_: Attempt| std::future::ready(Err::<String, _>(Failure::never("refused")));
    let stopped = answered(steps.run("pay", TRIES, refused))
        .unwrap()
        .unwrap_err();
    assert_eq!(stopped.said(), "the step `pay` failed: refused");
    assert!(notebook.slept.lock().unwrap().is_empty());
}

/// A value that cannot be written.
#[derive(Debug)]
struct Unwritable;

impl Record for Unwritable {
    fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
        Err(Unfit::new("it holds a cycle"))
    }

    fn from_bytes(_: &[u8]) -> Result<Self, Unfit> {
        Ok(Self)
    }
}

#[test]
fn a_value_that_cannot_be_written_fails_its_step_for_good() {
    let notebook = Arc::new(Notebook::default());
    let steps = steps(&notebook);
    let work = |_: Attempt| std::future::ready(Ok(Unwritable));
    let stopped = answered(steps.run("keep", TRIES, work))
        .unwrap()
        .unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Failed);
    assert!(
        stopped.said().contains("its value cannot be written: "),
        "{}",
        stopped.said()
    );
}

#[test]
fn a_record_that_cannot_be_read_back_stops_the_run_as_unreadable() {
    let notebook = Arc::new(Notebook::default());
    notebook.awake.store(true, Ordering::SeqCst);
    notebook.keep("text-1/1", b"d\xff".to_vec());
    notebook.keep("other-1/1", b"?".to_vec());
    let steps = steps(&notebook);
    let work = |_: Attempt| std::future::ready(Ok(String::new()));
    let text = answered(steps.run("text", TRIES, work))
        .unwrap()
        .unwrap_err();
    assert_eq!(text.reason(), StopKind::Unreadable);
    assert!(
        text.said().starts_with("the value of the step `text`: "),
        "{}",
        text.said()
    );
    let other = answered(steps.run("other", TRIES, work))
        .unwrap()
        .unwrap_err();
    let said = "the record of the step `other` is not one this version writes, on pass 3 of 3";
    assert_eq!((other.reason(), other.said()), (StopKind::Unreadable, said));
}

#[test]
fn what_cannot_be_read_is_come_back_to_and_its_work_is_not_done_again() {
    let notebook = Arc::new(Notebook::default());
    let tries = Arc::new(AtomicU32::new(0));
    // A later version charged, and wrote what came of it as this one cannot
    // read it.
    notebook.keep("charge-1/1", b"d\xff".to_vec());
    let charge =
        || answered(steps(&notebook).run::<String, _, _>("charge", TRIES, counted(&tries)));
    let stopped = charge().unwrap().unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Asleep);
    let pass = |pass: u32, wait: u64| {
        let waited = format!("charge-1/unread/{pass}/wait");
        (waited, Duration::from_mins(wait))
    };
    assert_eq!(*notebook.slept.lock().unwrap(), [pass(1, 1)]);
    let said = "the instance `o-1` of `orders` waits for a version that reads its step `charge`, after pass 1 of 3";
    let noted = [("charge-1/unread/1".to_owned(), said.to_owned())];
    assert_eq!(*notebook.noted.lock().unwrap(), noted);
    // Both waits over, no version read it: the last pass fails.
    notebook.awake.store(true, Ordering::SeqCst);
    notebook.slept.lock().unwrap().clear();
    let stopped = charge().unwrap().unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unreadable);
    assert!(stopped.said().ends_with(", on pass 3 of 3"), "{stopped}");
    assert_eq!(*notebook.slept.lock().unwrap(), [pass(1, 1), pass(2, 2)]);
    // The charge is as it was, for the version that reads it.
    assert_eq!(tries.load(Ordering::SeqCst), 0);
    assert_eq!(notebook.keys(), ["charge-1/1"]);
}

#[test]
fn a_run_that_cannot_tell_of_what_it_cannot_read_stops_before_it_waits() {
    let notebook = Arc::new(Notebook::default());
    notebook.lost.store(true, Ordering::SeqCst);
    notebook.keep("charge-1/1", b"d\xff".to_vec());
    let work = |_: Attempt| std::future::ready(Ok(String::new()));
    let stopped = answered(steps(&notebook).run("charge", TRIES, work));
    assert_eq!(stopped.unwrap().unwrap_err().reason(), StopKind::Lost);
    assert!(notebook.slept.lock().unwrap().is_empty());
}

#[test]
fn a_step_whose_name_is_no_steps_stops_the_run() {
    let notebook = Arc::new(Notebook::default());
    let steps = steps(&notebook);
    let work = |_: Attempt| std::future::ready(Ok(String::new()));
    let stopped = answered(steps.run("a/b", TRIES, work))
        .unwrap()
        .unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Misnamed);
    let slept = answered(steps.sleep("", Duration::from_secs(1)))
        .unwrap()
        .unwrap_err();
    assert_eq!(slept.reason(), StopKind::Misnamed);
    assert_eq!(notebook.keys(), Vec::<String>::new());
}

#[test]
fn a_sleep_is_a_step_of_its_own_that_answers_once_its_wait_is_over() {
    let notebook = Arc::new(Notebook::default());
    let steps = steps(&notebook);
    let minute = Duration::from_mins(1);
    let asleep = answered(steps.sleep("cool off", minute))
        .unwrap()
        .unwrap_err();
    assert_eq!(asleep.reason(), StopKind::Asleep);
    notebook.awake.store(true, Ordering::SeqCst);
    answered(steps.sleep("cool off", minute)).unwrap().unwrap();
    let slept: Vec<String> = notebook
        .slept
        .lock()
        .unwrap()
        .iter()
        .map(|(key, _)| key.clone())
        .collect();
    assert_eq!(slept, ["cool off-1", "cool off-2"]);
}

#[test]
fn the_steps_show_their_instance_and_nothing_else_and_can_be_sent() {
    let notebook = Arc::new(Notebook::default());
    let steps = steps(&notebook);
    assert_eq!(
        (steps.workflow().as_str(), steps.instance().as_str()),
        ("orders", "o-1")
    );
    let shown = format!("{steps:?}");
    assert_eq!(
        shown,
        r#"Steps { workflow: WorkflowName("orders"), instance: InstanceId("o-1"), .. }"#
    );
    let work = |_: Attempt| std::future::ready(Ok(String::new()));
    drop(sendable(steps.run("send", TRIES, work)));
    let attempt = Attempt {
        number: 2,
        key: String::from("k"),
    };
    assert_eq!((attempt.number(), attempt.key()), (2, "k"));
}
