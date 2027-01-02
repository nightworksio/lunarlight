//! An instance another version of the application wrote: one this version
//! cannot read waits for one that can, however long; no work of its steps is
//! done again meanwhile; and one that ends beside records of steps its version
//! has not names them.

use lunarlight_store::{Record, Unfit};

use super::*;

/// A receipt as the version before reads one: none that the new one writes.
pub(super) struct Older;

impl Record for Older {
    fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
        Ok(Vec::new())
    }

    fn from_bytes(_: &[u8]) -> Result<Self, Unfit> {
        Err(Unfit::new("it has a member `currency`"))
    }
}

/// The tests' workflow as the version before has it, which charges as well,
/// logged as `older`, and cannot read the new one's receipt.
fn older(log: &Log) -> Workflows {
    let log = Arc::clone(log);
    let body = move |steps: Steps, _: String| {
        let log = Arc::clone(&log);
        async move {
            let charge = move |_: Attempt| {
                log.lock().unwrap().push("older".to_owned());
                std::future::ready(Ok::<Older, WorkError>(Older))
            };
            steps.run("charge", TRIES, charge).await?;
            Ok(())
        }
    };
    Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap()
}

/// What a pass of `workflows` came to, and what it said.
pub(super) fn passed(
    engine: &Engine<Arc<FakeKv>, StoppedClock, FakeRandom>,
    workflows: &Workflows,
) -> (Ran, Vec<String>) {
    let told = Mutex::new(Vec::new());
    let say = |said: &str| told.lock().unwrap().push(said.to_owned());
    let ran = answered(engine.run_due_saying(workflows, &say)).unwrap();
    (ran.unwrap(), told.into_inner().unwrap())
}

/// What is said of the charge of `o-1`, which `pass` passes could not read.
pub(super) fn waits(pass: u32) -> String {
    format!(
        "the instance `o-1` of `orders` waits for a version that reads its step `charge`, after pass {pass}"
    )
}

/// One instance that could not be read.
pub(super) fn one_unread() -> Ran {
    Ran {
        unread: 1,
        ..Ran::default()
    }
}

#[test]
fn a_receipt_the_version_before_cannot_read_waits_for_the_one_that_wrote_it() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let newer = workflows(&log, Duration::from_mins(30), None);
    assert_eq!(passed(&engine, &newer).0.asleep, 1);
    // The version before is handed it once its sleep is over, twice.
    shared.clock.advance(Duration::from_mins(30));
    let older = older(&log);
    assert_eq!(passed(&engine, &older), (one_unread(), vec![waits(1)]));
    assert_eq!(status(&engine, "o-1"), Some(Status::Waiting));
    // It is left alone until its wait is over, and the next wait is longer.
    assert_eq!(passed(&engine, &older), (Ran::default(), Vec::new()));
    shared.clock.advance(Duration::from_mins(1));
    assert_eq!(passed(&engine, &older), (one_unread(), vec![waits(2)]));
    shared.clock.advance(Duration::from_mins(1));
    assert_eq!(passed(&engine, &newer), (Ran::default(), Vec::new()));
    shared.clock.advance(Duration::from_mins(1));
    // The new one goes on from what it recorded: it charges nobody again.
    assert_eq!(passed(&engine, &newer).0.done, 1);
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
}

#[test]
fn a_receipt_no_version_reads_waits_without_an_end_and_is_kept_for_one_that_does() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let newer = workflows(&log, Duration::from_mins(30), None);
    assert_eq!(passed(&engine, &newer).0.asleep, 1);
    let older = older(&log);
    for pass in 1..=40 {
        shared.clock.advance(Duration::from_hours(6));
        assert_eq!(passed(&engine, &older), (one_unread(), vec![waits(pass)]));
    }
    assert_eq!(status(&engine, "o-1"), Some(Status::Waiting));
    // Ten days on, a version that reads it ends it, and charges nobody again.
    shared.clock.advance(Duration::from_hours(6));
    assert_eq!(passed(&engine, &newer).0.done, 1);
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

#[test]
fn the_passes_are_counted_from_the_first_again_once_a_version_read_the_instance() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let (older, charged) = (older(&log), Arc::clone(&log));
    // The new version naps an hour, three times.
    let body = move |steps: Steps, _: String| {
        let charge = logged(&charged, "charge", None);
        async move {
            steps.run("charge", TRIES, charge).await?;
            for _ in 0..3 {
                steps.sleep("nap", Duration::from_hours(1)).await?;
            }
            Ok(())
        }
    };
    let newer = Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap();
    for _ in 0..2 {
        assert_eq!(passed(&engine, &newer).0.asleep, 1);
        shared.clock.advance(Duration::from_hours(1));
        for (pass, wait) in [(1, 1), (2, 2), (3, 4)] {
            assert_eq!(passed(&engine, &older), (one_unread(), vec![waits(pass)]));
            shared.clock.advance(Duration::from_mins(wait));
        }
    }
    assert_eq!(*log.lock().unwrap(), ["charge 1"]);
}

#[test]
fn an_instance_that_ends_beside_records_nobody_asked_for_names_their_steps() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let newer = workflows(&log, Duration::from_mins(30), None);
    assert_eq!(passed(&engine, &newer).0.asleep, 1);
    let unasked = || {
        answered(engine.unasked(&name(), &id("o-1")))
            .unwrap()
            .unwrap()
    };
    assert_eq!(unasked(), Vec::<String>::new());
    // The version that ends it charges nobody, and sleeps under no name.
    shared.clock.advance(Duration::from_mins(30));
    let (ran, told) = passed(&engine, &at_once(|| Ok(())));
    assert_eq!(ran.done, 1);
    let said = "the instance `o-1` of `orders` came to its end, and this version asked for none of the steps recorded as `charge-1`, `nap-1`";
    assert_eq!(told, [said]);
    assert_eq!(unasked(), ["charge-1", "nap-1"]);
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
    // What it is forgotten by is its start alone.
    let forgot = answered(engine.forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot, Ok(true));
    assert_eq!(unasked(), Vec::<String>::new());
}

#[test]
fn an_instance_whose_every_record_was_asked_for_says_nothing_at_its_end() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let busy: fn() -> WorkError = || WorkError::after("busy", Duration::from_secs(90));
    let workflows = workflows(&log, Duration::from_mins(1), Some(busy));
    assert_eq!(passed(&engine, &workflows).0.asleep, 1);
    shared.clock.advance(Duration::from_secs(90));
    assert_eq!(passed(&engine, &workflows).0.asleep, 1);
    shared.clock.advance(Duration::from_mins(1));
    let (ran, told) = passed(&engine, &workflows);
    assert_eq!((ran.done, told), (1, Vec::new()));
}

#[test]
fn an_input_this_version_cannot_read_waits_too() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    let torn = answered(engine.create(&name(), &id("o-1"), b"\xff".to_vec())).unwrap();
    assert_eq!(torn, Ok(Started::Created));
    let (ran, told) = passed(&engine, &workflows(&log, Duration::ZERO, None));
    assert_eq!(ran, one_unread());
    let said =
        "the instance `o-1` of `orders` waits for a version that reads its input, after pass 1";
    assert_eq!(told, [said]);
    assert_eq!(*log.lock().unwrap(), Vec::<String>::new());
}

/// Keeps `value` at `key` in place of what is there, which it answers.
fn replaced(kv: &FakeKv, key: &[String], value: &[u8]) -> Vec<u8> {
    let found = kept_at(kv, key).unwrap();
    let written = answered(kv.set_if(key, value.to_vec(), Some(found.versionstamp)));
    assert!(written.unwrap().unwrap().is_some());
    found.value
}

#[test]
fn a_sleep_whose_record_this_version_cannot_read_waits_too_and_is_not_over() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let workflows = workflows(&log, Duration::from_mins(30), None);
    assert_eq!(passed(&engine, &workflows).0.asleep, 1);
    let kept = answered(shared.kv.list(&[])).unwrap().unwrap();
    let naps = |key: &Vec<String>| key.last().is_some_and(|step| step == "nap-1");
    let nap = kept.into_iter().map(|pair| pair.key).find(naps).unwrap();
    let until = replaced(&shared.kv, &nap, b"soon");
    shared.clock.advance(Duration::from_mins(30));
    // Neither a word nor bytes that are no text are an instant.
    for (pass, next) in [(1, b"\xff".as_slice()), (2, until.as_slice())] {
        let said = format!(
            "the instance `o-1` of `orders` waits for a version that reads its step `nap`, after pass {pass}"
        );
        assert_eq!(passed(&engine, &workflows), (one_unread(), vec![said]));
        assert_eq!(*log.lock().unwrap(), ["charge 1"]);
        replaced(&shared.kv, &nap, next);
        shared.clock.advance(Duration::from_mins(pass));
    }
    // Once it is read, the sleep is over, and nobody is charged again.
    assert_eq!(passed(&engine, &workflows).0.done, 1);
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

/// What a pass that was given `has` says of one instance of `workflow` that is
/// due, where it was not given that workflow.
fn one_unknown(workflow: &str, has: &str) -> String {
    format!(
        "1 due of workflows that only an application which has them runs: `{workflow}` 1; this one has {has}"
    )
}

#[test]
fn only_the_workflows_a_pass_was_not_given_are_told_of() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let refunds = WorkflowName::new("refunds").unwrap();
    let created = answered(engine.create(&refunds, &id("r-1"), b"input".to_vec()));
    assert_eq!(created.unwrap(), Ok(Started::Created));
    let (ran, told) = passed(&engine, &workflows(&log, Duration::ZERO, None));
    assert_eq!(
        (ran.done, told),
        (1, vec![one_unknown("refunds", "`orders`")])
    );
}

#[test]
fn of_runners_that_count_at_once_the_one_that_wrote_first_tells() {
    let shared = Shared::new();
    started(&shared.engine("a"), "o-1");
    let told = Mutex::new(Vec::new());
    let say = |said: &str| told.lock().unwrap().push(said.to_owned());
    // Another counted between this one's reading of the name and its writing.
    let counted = |kv: &FakeKv| {
        let at = ["lunarlight-workflow", "_workflows", "orders"].map(str::to_owned);
        let found = kept_at(kv, &at).unwrap();
        let written = answered(kv.set_if(&at, b"0".to_vec(), Some(found.versionstamp)));
        assert!(written.unwrap().unwrap().is_some());
    };
    let overtaken = Meddling::new(&shared.kv, "orders", counted).engine(&shared.clock);
    let none = Workflows::new();
    let ran = answered(overtaken.run_due_saying(&none, &say)).unwrap();
    assert_eq!(ran, Ok(Ran::default()));
    assert!(told.lock().unwrap().is_empty());
    // One alone tells.
    let (_, said) = passed(&shared.engine("b"), &none);
    assert_eq!(said, [one_unknown("orders", "none")]);
}

#[test]
fn a_runner_whose_clock_is_ahead_silences_no_other_for_longer_than_an_hour() {
    let shared = Shared::new();
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let ahead = Shared {
        kv: Arc::clone(&shared.kv),
        clock: StoppedClock::default(),
    };
    ahead.clock.advance(Duration::from_hours(24));
    let none = Workflows::new();
    let said = [one_unknown("orders", "none")];
    assert_eq!(passed(&ahead.engine("b"), &none).1, said);
    assert_eq!(passed(&engine, &none).1, said);
    // What this one wrote holds for its hour.
    assert_eq!(passed(&engine, &none).1, Vec::<String>::new());
}
