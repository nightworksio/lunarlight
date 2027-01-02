//! The steps over a journal in memory, which records each step once and
//! sleeps only where the test lets it: a step replayed from its record, a
//! step of one name in a loop, a try that waits and the next, and each
//! way a step stops.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use lunarlight_backoff::Backoff;
use lunarlight_port::poll_once;
use lunarlight_rand::Undrawn;
use lunarlight_store::{Record, Unfit};
use lunarlight_testkit::{StillWaiting, StoppedTimer, a_turn, sendable};

use super::*;
use crate::STANDARD_TRIES;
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
    /// How many sleeps are over before one lasts, where it is not awake.
    dawns: AtomicU32,
    lost: AtomicBool,
    /// The step whose record is out of reach.
    away: Mutex<Option<&'static str>>,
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

    async fn record(&self, step: &str, work: Work) -> Result<Vec<u8>, StopError> {
        if *self.away.lock().unwrap() == Some(step) {
            return Err(StopError::unreached("the store went away"));
        }
        let found = self.records.lock().unwrap().get(step).cloned();
        if let Some(found) = found {
            return Ok(found);
        }
        let record = work.done().await;
        self.keep(step, record.clone());
        Ok(record)
    }

    fn sleep(
        &self,
        step: &str,
        wait: Duration,
    ) -> impl Future<Output = Result<(), StopError>> + Send {
        self.slept.lock().unwrap().push((step.to_owned(), wait));
        let dawns = self.dawns.load(Ordering::SeqCst);
        self.dawns.store(dawns.saturating_sub(1), Ordering::SeqCst);
        std::future::ready(if self.awake.load(Ordering::SeqCst) || dawns > 0 {
            Ok(())
        } else {
            Err(StopError::asleep(SystemTime::UNIX_EPOCH))
        })
    }

    fn note(&self, step: &str, said: &str) -> impl Future<Output = Result<(), StopError>> + Send {
        let noted = (step.to_owned(), said.to_owned());
        self.noted.lock().unwrap().push(noted);
        std::future::ready(if self.lost.load(Ordering::SeqCst) {
            Err(StopError::lost())
        } else {
            Ok(())
        })
    }
}

/// What `asked` answers, given the turns it asks for: a step that sleeps gives
/// the other branches of its body one.
fn answered<F: Future>(asked: F) -> Result<F::Output, StillWaiting> {
    StoppedTimer::default().ran(asked)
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
    ..STANDARD_TRIES
};

/// Passes over what cannot be read, a minute apart, then two, then four.
const UNREAD: Backoff = Backoff::new(Duration::from_mins(1), Duration::from_mins(4));

/// Work that counts its tries in `tries`, and answers each try's key.
fn counted(
    tries: &Arc<AtomicU32>,
) -> impl Fn(Attempt) -> std::future::Ready<Result<String, WorkError>> + Send + Sync + 'static {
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
                1 => Err(WorkError::after("busy", Duration::from_secs(30))),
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
    let down = |_: Attempt| std::future::ready(Err::<String, _>(WorkError::again("down")));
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
    let refused = |_: Attempt| std::future::ready(Err::<String, _>(WorkError::never("refused")));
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
fn a_record_that_cannot_be_read_back_is_waited_for_whichever_part_of_it_is_unread() {
    let notebook = Arc::new(Notebook::default());
    notebook.keep("text-1/1", b"d\xff".to_vec());
    notebook.keep("other-1/1", b"?".to_vec());
    let work = |_: Attempt| std::future::ready(Ok(String::new()));
    for step in ["text", "other"] {
        let stopped = answered(steps(&notebook).run(step, TRIES, work)).unwrap();
        assert_eq!(stopped.unwrap_err().reason(), StopKind::Asleep);
        let (at, said) = notebook.noted.lock().unwrap().pop().unwrap();
        assert_eq!(at, format!("{step}-1/unread/1"));
        assert_eq!(
            said,
            format!(
                "the instance `o-1` of `orders` waits for a version that reads its step `{step}`, after pass 1"
            )
        );
    }
}

#[test]
fn what_no_version_reads_is_come_back_to_without_an_end_and_its_work_is_not_done_again() {
    let notebook = Arc::new(Notebook::default());
    let tries = Arc::new(AtomicU32::new(0));
    // A later version charged, and wrote what came of it as this one cannot
    // read it. This run stays in memory over forty waits.
    notebook.keep("charge-1/1", b"d\xff".to_vec());
    notebook.dawns.store(40, Ordering::SeqCst);
    let charging = steps(&notebook);
    let charge = charging.run::<String, _, _>("charge", TRIES, counted(&tries));
    let stopped = answered(charge).unwrap().unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Asleep);
    let slept = notebook.slept.lock().unwrap();
    let wait = |pass: usize, minutes: u64| {
        let waited = format!("charge-1/unread/{pass}/wait");
        (waited, Duration::from_mins(minutes))
    };
    let first: Vec<_> = slept.iter().take(3).cloned().collect();
    assert_eq!(first, [wait(1, 1), wait(2, 2), wait(3, 4)]);
    assert_eq!(slept.last(), Some(&wait(41, 4)));
    assert_eq!(
        (slept.len(), notebook.noted.lock().unwrap().len()),
        (41, 41)
    );
    // The charge is as it was, for the version that reads it.
    assert_eq!(tries.load(Ordering::SeqCst), 0);
    assert_eq!(notebook.keys(), ["charge-1/1"]);
}

#[test]
fn a_store_that_does_not_answer_beside_a_charge_is_told_once_the_charge_is_recorded() {
    let notebook = Arc::new(Notebook::default());
    *notebook.away.lock().unwrap() = Some("check-1/1");
    let steps = steps(&notebook);
    let charge = |_: Attempt| async {
        for _ in 0..9 {
            a_turn().await;
        }
        Ok::<String, WorkError>(String::new())
    };
    let check = |_: Attempt| std::future::ready(Ok::<String, WorkError>(String::new()));
    let mut charging = Box::pin(steps.run("charge", TRIES, charge));
    assert!(poll_once(charging.as_mut()).is_pending());
    // The body lets go of the charge as the check stops the run.
    let stopped = answered(steps.run("check", TRIES, check)).unwrap();
    drop(charging);
    assert_eq!(stopped.unwrap_err().reason(), StopKind::Unreached);
    assert_eq!(notebook.keys(), ["charge-1/1"]);
}

#[test]
fn a_run_that_lost_the_instance_waits_for_no_work() {
    let notebook = Arc::new(Notebook::default());
    notebook.keep("check-1/1", b"?".to_vec());
    notebook.lost.store(true, Ordering::SeqCst);
    let steps = steps(&notebook);
    let work = |_: Attempt| std::future::pending::<Result<String, WorkError>>();
    let mut charging = Box::pin(steps.run("charge", TRIES, work));
    assert!(poll_once(charging.as_mut()).is_pending());
    let stopped = answered(steps.run("check", TRIES, work)).unwrap();
    assert_eq!(stopped.unwrap_err().reason(), StopKind::Lost);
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
    let minute = Duration::from_mins(1);
    let stopping = steps(&notebook);
    let asleep = answered(stopping.sleep("cool off", minute)).unwrap();
    let asleep = asleep.unwrap_err();
    assert_eq!(asleep.reason(), StopKind::Asleep);
    // The run is stopped: no step of it begins after.
    let after = answered(stopping.sleep("nap", minute)).unwrap();
    assert_eq!(after, Err(asleep));
    notebook.awake.store(true, Ordering::SeqCst);
    let again = steps(&notebook);
    for _ in 0..2 {
        answered(again.sleep("cool off", minute)).unwrap().unwrap();
    }
    let slept = notebook.slept.lock().unwrap();
    let slept: Vec<&str> = slept.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(slept, ["cool off-1", "cool off-1", "cool off-2"]);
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
