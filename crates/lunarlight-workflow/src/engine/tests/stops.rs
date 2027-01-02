//! Steps asked for at once, over a store whose every write waits a turn: a run
//! ends once every branch of the body sleeps, none of its work cut off, and the
//! next is due at the earliest instant; one that failed waits for the work beside
//! it and for no sleep. And what a body answers in a run in which a step waits,
//! which ends no instance.

use std::future::poll_fn;
use std::task::Poll;

use lunarlight_port::Boxed;
use lunarlight_testkit::conformance::together;
use lunarlight_testkit::{StoppedTimer, a_turn};

use super::leases::Yielding;
use super::unread::{Older, one_unread, passed, waits};
use super::*;

/// A branch of a body.
type Branch = Boxed<'static, Result<(), StopError>>;

/// Whether all of `branches` came to their end, asked for at once: the first
/// that stops has the others let go of.
async fn all<const N: usize>(branches: [Branch; N]) -> Result<(), StopError> {
    let mut branches = branches.map(Some);
    poll_fn(move |context| {
        for one in &mut branches {
            let Some(branch) = one else { continue };
            if let Poll::Ready(came) = branch.as_mut().poll(context) {
                came?;
                *one = None;
            }
        }
        if branches.iter().all(Option::is_none) {
            Poll::Ready(Ok(()))
        } else {
            Poll::Pending
        }
    })
    .await
}

/// The branch that takes each of `names` in turn, each step's work logged.
fn working(steps: &Steps, log: &Log, names: &'static [&'static str]) -> Branch {
    let (steps, log) = (steps.clone(), Arc::clone(log));
    Box::pin(async move {
        for name in names {
            steps.run(name, TRIES, logged(&log, name, None)).await?;
        }
        Ok(())
    })
}

/// The branch that sleeps `minutes`.
fn sleeping(steps: &Steps, name: &'static str, minutes: u64) -> Branch {
    let steps = steps.clone();
    Box::pin(async move { steps.sleep(name, Duration::from_mins(minutes)).await })
}

/// The tests' workflow of the body `body`.
fn of<F>(body: F) -> Workflows
where
    F: Fn(Steps, String) -> Branch + Send + Sync + 'static,
{
    Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap()
}

/// What a pass of `workflows` comes to over the shared store, each write of
/// which waits a turn.
fn turned(shared: &Shared, workflows: &Workflows) -> Ran {
    let (store, random) = (Yielding(Arc::clone(&shared.kv)), FakeRandom::seeded(1));
    let engine = Engine::new(store, shared.clock.clone(), random, "y", LEASE).unwrap();
    let ran = StoppedTimer::default().ran(engine.run_due(workflows));
    ran.expect("no run hangs").unwrap()
}

/// One instance that sleeps.
fn one_asleep() -> Ran {
    Ran {
        asleep: 1,
        ..Ran::default()
    }
}

#[test]
fn a_branch_goes_on_to_its_end_while_another_sleeps_and_does_each_step_once() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let kept = Arc::clone(&log);
    let workflows = of(move |steps, _| {
        let work = working(&steps, &kept, &["pick", "pack", "ship"]);
        Box::pin(all([sleeping(&steps, "nap", 5), work]))
    });
    assert_eq!(turned(&shared, &workflows), one_asleep());
    assert_eq!(*log.lock().unwrap(), ["pick 1", "pack 1", "ship 1"]);
    shared.clock.advance(Duration::from_mins(5));
    assert_eq!(turned(&shared, &workflows).done, 1);
    assert_eq!(log.lock().unwrap().len(), 3);
}

#[test]
fn an_instance_is_due_at_the_earliest_instant_whichever_stop_is_handed_on() {
    const MONTH: u64 = 30 * 24 * 60;
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let kept = Arc::clone(&log);
    let workflows = of(move |steps, _| {
        let (minute, ship) = (
            sleeping(&steps, "minute", 1),
            working(&steps, &kept, &["ship"]),
        );
        let short: Branch = Box::pin(async move {
            minute.await?;
            ship.await
        });
        Box::pin(all([sleeping(&steps, "month", MONTH), short]))
    });
    assert_eq!(turned(&shared, &workflows), one_asleep());
    shared.clock.advance(Duration::from_mins(1));
    assert_eq!(turned(&shared, &workflows), one_asleep());
    assert_eq!(*log.lock().unwrap(), ["ship 1"]);
    // What is left is the month's, and it is as long as when it was asked for.
    shared.clock.advance(Duration::from_mins(MONTH - 2));
    assert_eq!(turned(&shared, &workflows), Ran::default());
    shared.clock.advance(Duration::from_mins(1));
    assert_eq!(turned(&shared, &workflows).done, 1);
}

#[test]
fn branches_let_go_of_as_they_wait_for_the_lease_s_gate_hang_nothing() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let kept = Arc::clone(&log);
    let workflows = of(move |steps, _| {
        let one = working(&steps, &kept, &["one", "three", "five"]);
        let two = working(&steps, &kept, &["two", "four", "six"]);
        let inner: Branch = Box::pin(all([one, two, refused(&steps, "refused")]));
        let outer = [inner, sleeping(&steps, "nap", 5)];
        Box::pin(async move {
            let came = together(outer).await;
            came.into_iter().collect::<Result<(), StopError>>()
        })
    });
    // The nap was handed to the body, so the instance is open until it is over.
    assert_eq!(turned(&shared, &workflows), one_asleep());
    // All the work that was begun beside the failure is recorded.
    let (begun, kept) = (log.lock().unwrap().clone(), shared.keys());
    assert_ne!(begun, Vec::<String>::new());
    for work in &begun {
        let record = format!("|{}-1/1", work.trim_end_matches(" 1"));
        assert!(
            kept.iter().any(|key| key.ends_with(&record)),
            "{work}: {kept:?}"
        );
    }
    shared.clock.advance(Duration::from_mins(5));
    assert_eq!(turned(&shared, &workflows).failed, 1);
    assert_eq!(
        why(&shared),
        "the run stopped, failed: the step `refused` failed: refused"
    );
    // And none of it is done again.
    let mut done = log.lock().unwrap().clone();
    done.sort();
    let all = done.len();
    done.dedup();
    assert_eq!(done.len(), all);
}

/// Why the instance failed.
fn why(shared: &Shared) -> String {
    let Some(Status::Failed(why)) = status(&shared.engine("a"), "o-1") else {
        panic!("the instance failed");
    };
    why.as_str().to_owned()
}

/// The branch whose step `name` is refused for good.
fn refused(steps: &Steps, name: &'static str) -> Branch {
    let steps = steps.clone();
    Box::pin(async move {
        let refused =
            |_: Attempt| std::future::ready(Err::<String, _>(WorkError::never("refused")));
        steps.run(name, TRIES, refused).await.map(drop)
    })
}

/// The branch that refunds, busy at its first try and done at its second,
/// ninety seconds later.
fn refunding(steps: &Steps, log: &Log) -> Branch {
    let steps = steps.clone();
    let busy: fn() -> WorkError = || WorkError::after("busy", Duration::from_secs(90));
    let refund = logged(log, "refund", Some(busy));
    Box::pin(async move { steps.run("refund", TRIES, refund).await.map(drop) })
}

#[test]
fn a_charge_under_way_beside_a_step_that_fails_is_recorded_before_the_instance_fails() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let kept = Arc::clone(&log);
    let workflows = of(move |steps, _| {
        let (charging, log) = (steps.clone(), Arc::clone(&kept));
        let charge = move |_: Attempt| {
            let log = Arc::clone(&log);
            async move {
                log.lock().unwrap().push("asked".to_owned());
                for _ in 0..9 {
                    a_turn().await;
                }
                log.lock().unwrap().push("charged".to_owned());
                Ok::<String, WorkError>(String::new())
            }
        };
        let charge: Branch =
            Box::pin(async move { charging.run("charge", TRIES, charge).await.map(drop) });
        Box::pin(all([charge, refused(&steps, "check")]))
    });
    assert_eq!(turned(&shared, &workflows).failed, 1);
    assert_eq!(*log.lock().unwrap(), ["asked", "charged"]);
    let kept = shared.keys();
    let recorded = |step: &str| kept.iter().any(|key| key.ends_with(step));
    assert!(
        recorded("|charge-1/1") && recorded("|check-1/1"),
        "{kept:?}"
    );
}

#[test]
fn a_failure_beside_a_month_s_sleep_ends_the_instance_at_once() {
    for sleep_first in [true, false] {
        let shared = Shared::new();
        started(&shared.engine("a"), "o-1");
        let workflows = of(move |steps, _| {
            let month = sleeping(&steps, "month", 30 * 24 * 60);
            let check = refused(&steps, "check");
            Box::pin(all(if sleep_first {
                [month, check]
            } else {
                [check, month]
            }))
        });
        assert_eq!(turned(&shared, &workflows).failed, 1, "{sleep_first}");
    }
}

#[test]
fn a_refund_that_is_to_be_tried_again_keeps_the_instance_whose_charge_failed_open() {
    for at_once in [false, true] {
        let (shared, log) = (Shared::new(), Log::default());
        let engine = shared.engine("a");
        started(&engine, "o-1");
        let kept = Arc::clone(&log);
        let workflows = of(move |steps, _| {
            let (charge, refund) = (refused(&steps, "charge"), refunding(&steps, &kept));
            Box::pin(async move {
                let Err(failed) = charge.await else {
                    return Ok(());
                };
                // Alone, or in a branch beside another.
                if at_once {
                    together([refund, sleeping(&steps, "nap", 1)]).await;
                } else {
                    refund.await.ok();
                }
                Err(failed)
            })
        });
        // What the body answers is the charge's own failure: nothing is told.
        assert_eq!(passed(&engine, &workflows), (one_asleep(), Vec::new()));
        shared.clock.advance(Duration::from_secs(90));
        assert_eq!(passed(&engine, &workflows).0.failed, 1);
        assert_eq!(*log.lock().unwrap(), ["refund 1", "refund 2"]);
        assert_eq!(
            why(&shared),
            "the run stopped, failed: the step `charge` failed: refused"
        );
    }
}

#[test]
fn a_refund_is_made_while_another_branch_sleeps_a_month() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let kept = Arc::clone(&log);
    let workflows = of(move |steps, _| {
        let (charge, refund) = (refused(&steps, "charge"), refunding(&steps, &kept));
        let paying: Branch = Box::pin(async move {
            if charge.await.is_err() {
                refund.await?;
            }
            Ok(())
        });
        let month = sleeping(&steps, "month", 30 * 24 * 60);
        Box::pin(async move { together([month, paying]).await.into_iter().collect() })
    });
    assert_eq!(turned(&shared, &workflows), one_asleep());
    shared.clock.advance(Duration::from_secs(90));
    assert_eq!(turned(&shared, &workflows), one_asleep());
    assert_eq!(*log.lock().unwrap(), ["refund 1", "refund 2"]);
}

#[test]
fn a_body_that_refunds_a_charge_that_waits_is_stopped_before_it_does() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let newer = workflows(&log, Duration::from_mins(30), None);
    assert_eq!(passed(&engine, &newer).0.asleep, 1);
    shared.clock.advance(Duration::from_mins(30));
    // The version before cannot read the charge, takes it for one that
    // failed, and refunds it.
    let kept = Arc::clone(&log);
    let refunding = of(move |steps, _| {
        let refund = working(&steps, &kept, &["refund"]);
        Box::pin(async move {
            let charge = |_: Attempt| std::future::ready(Ok::<Older, WorkError>(Older));
            if steps.run("charge", TRIES, charge).await.is_err() {
                refund.await.ok();
                return Err(StopError::failed("the charge was refunded"));
            }
            Ok(())
        })
    });
    let said = "the body of `orders` ended its instance `o-1` in a run in which its step `charge` waits, so the instance goes on once that wait is over";
    let (ran, told) = passed(&engine, &refunding);
    assert_eq!((ran, told), (one_unread(), vec![waits(1), said.to_owned()]));
    assert_eq!(status(&engine, "o-1"), Some(Status::Waiting));
    // The new one goes on from the charge it made.
    shared.clock.advance(Duration::from_mins(1));
    assert_eq!(passed(&engine, &newer).0.done, 1);
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

#[test]
fn a_body_that_ends_past_a_stop_ends_nothing_and_one_that_hands_it_on_is_not_told_of() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let busy: fn() -> WorkError = || WorkError::after("busy", Duration::from_secs(90));
    let kept = Arc::clone(&log);
    let past = of(move |steps, _| {
        let charge = logged(&kept, "charge", Some(busy));
        Box::pin(async move {
            steps.run("charge", TRIES, charge).await.ok();
            Ok(())
        })
    });
    let (ran, told) = passed(&engine, &past);
    assert_eq!((ran, told.len()), (one_asleep(), 1));
    shared.clock.advance(Duration::from_secs(90));
    // The charge is made at its second try, and the same body ends it.
    let (ran, told) = passed(&engine, &past);
    assert_eq!((ran.done, told), (1, Vec::new()));
    assert_eq!(*log.lock().unwrap(), ["charge 1", "charge 2"]);
}

#[test]
fn a_run_due_for_another_step_is_no_pass_over_what_cannot_be_read() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let newer = workflows(&log, Duration::from_mins(30), None);
    assert_eq!(passed(&engine, &newer).0.asleep, 1);
    shared.clock.advance(Duration::from_mins(30));
    // It naps half a minute, five times, beside a charge it cannot read.
    let older = of(|steps, _| {
        let napping = steps.clone();
        let naps: Branch = Box::pin(async move {
            for _ in 0..5 {
                napping.sleep("doze", Duration::from_secs(30)).await?;
            }
            Ok(())
        });
        let charge: Branch = Box::pin(async move {
            let charge = |_: Attempt| std::future::ready(Ok::<Older, WorkError>(Older));
            steps.run("charge", TRIES, charge).await.map(drop)
        });
        Box::pin(all([naps, charge]))
    });
    let mut told = Vec::new();
    for _ in 0..5 {
        let (ran, said) = passed(&engine, &older);
        assert_eq!(ran, one_unread());
        told.extend(said);
        shared.clock.advance(Duration::from_secs(30));
    }
    // At once, a minute after, and two minutes after that no more.
    assert_eq!(told, [waits(1), waits(2)]);
}

#[test]
fn a_step_asked_for_by_another_s_work_fails_and_names_both() {
    let shared = Shared::new();
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let nested = of(|steps, _| {
        Box::pin(async move {
            let inner = steps.clone();
            let charge = move |_: Attempt| {
                let steps = inner.clone();
                async move {
                    let card = |_: Attempt| std::future::ready(Ok(String::new()));
                    let card = steps.run("card", TRIES, card).await;
                    card.map_err(WorkError::never)
                }
            };
            steps.run("charge", TRIES, charge).await.map(drop)
        })
    });
    assert_eq!(passed(&engine, &nested).0.failed, 1);
    let Some(Status::Failed(why)) = status(&engine, "o-1") else {
        panic!("the instance failed");
    };
    let said = "the step `card` was asked for by the work of the step `charge`, and a step's work asks for none";
    assert!(why.as_str().ends_with(said), "{why}");
}
