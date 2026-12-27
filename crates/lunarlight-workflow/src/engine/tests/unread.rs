//! An instance another version of the application wrote: one this version
//! cannot read waits for one that can, and fails only once it waited its
//! passes; no work of its steps is done again meanwhile; and one that ends
//! beside records of steps its version has not names them.

use lunarlight_store::{Record, Unfit};

use super::*;

/// A receipt as the version before reads one: none that the new one writes.
struct Older;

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
                std::future::ready(Ok::<Older, Failure>(Older))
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
fn passed(
    engine: &Engine<Arc<FakeKv>, FakeClock, FakeRandom>,
    workflows: &Workflows,
) -> (Ran, Vec<String>) {
    let told = Mutex::new(Vec::new());
    let say = |said: &str| told.lock().unwrap().push(said.to_owned());
    let ran = answered(engine.run_due_saying(workflows, &say)).unwrap();
    (ran.unwrap(), told.into_inner().unwrap())
}

/// One instance that could not be read.
fn one_unread() -> Ran {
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
    let said = |pass: u32| {
        format!(
            "the instance `o-1` of `orders` waits for a version that reads its step `charge`, after pass {pass} of 10"
        )
    };
    assert_eq!(passed(&engine, &older), (one_unread(), vec![said(1)]));
    assert_eq!(status(&engine, "o-1"), Some(Status::Waiting));
    // It is left alone until its wait is over, and the next wait is longer.
    assert_eq!(passed(&engine, &older), (Ran::default(), Vec::new()));
    shared.clock.advance(Duration::from_mins(1));
    assert_eq!(passed(&engine, &older), (one_unread(), vec![said(2)]));
    shared.clock.advance(Duration::from_mins(1));
    assert_eq!(passed(&engine, &newer), (Ran::default(), Vec::new()));
    shared.clock.advance(Duration::from_mins(1));
    // The new one goes on from what it recorded: it charges nobody again.
    assert_eq!(passed(&engine, &newer).0.done, 1);
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
}

#[test]
fn a_receipt_no_version_reads_fails_its_instance_in_the_end_and_is_kept() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let older = older(&log);
    for _ in 1..Tries::UNREAD.most() {
        assert_eq!(passed(&engine, &older).0, one_unread());
        shared.clock.advance(Duration::from_hours(1));
    }
    let (ran, told) = passed(&engine, &older);
    assert_eq!((ran.failed, ran.unread), (1, 0));
    assert_eq!(told, Vec::<String>::new());
    let Some(Status::Failed(reason)) = status(&engine, "o-1") else {
        panic!("the instance failed");
    };
    let said = "the run stopped, unreadable: the value of the step `charge`: it has a member `currency`, on pass 10 of 10";
    assert_eq!(reason.as_str(), said);
    // Its charge was made once, and its record is kept with the failure.
    assert_eq!(*log.lock().unwrap(), ["older"]);
    let kept = shared.keys();
    assert!(
        kept.iter().any(|key| key.ends_with("|charge-1/1")),
        "{kept:?}"
    );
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
    let busy: fn() -> Failure = || Failure::after("busy", Duration::from_secs(90));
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
    let said = "the instance `o-1` of `orders` waits for a version that reads its input, after pass 1 of 10";
    assert_eq!(told, [said]);
    assert_eq!(*log.lock().unwrap(), Vec::<String>::new());
}
