use std::cell::{Cell, RefCell};
use std::fmt;

use super::*;
use crate::a_turn;
use crate::testing::finished;

/// Holds that `ran`, a suite's run over what is `flawed`, failed exactly the
/// cases of `fails`, and each for the reason it is named with.
#[cfg(feature = "files")]
pub(super) fn fails_exactly(ran: Result<(), FailedCases>, flawed: &str, fails: &[(&str, &str)]) {
    let failures = ran.unwrap_err();
    let cases: Vec<&str> = fails.iter().map(|(case, _)| *case).collect();
    assert_eq!(
        failures.cases().collect::<Vec<_>>(),
        cases,
        "{flawed}: {failures}"
    );
    let told = failures.to_string();
    for (case, why) in fails {
        assert!(
            told.contains(&format!("\n- {case}: {why}")),
            "{flawed}: {told}"
        );
    }
}

/// The error of the port below: a case's `?` turns any error into its
/// failure, so it is one of the test's own, and no component's.
#[derive(Debug)]
struct NoAnswer;

impl fmt::Display for NoAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no answer")
    }
}

impl std::error::Error for NoAnswer {}

/// A port of one method, as a suite is declared over any trait.
trait Doubles {
    async fn double(&self, number: i32) -> Result<i32, NoAnswer>;
}

crate::suite! {
    /// What doubles a number does.
    fn doubles<D: Doubles>:
        zero_stays_zero,
        one_becomes_two,
}

async fn zero_stays_zero<D: Doubles>(doubles: &D) -> Result<(), Failure> {
    ensure(doubles.double(0).await? == 0, "it did not")
}

async fn one_becomes_two<D: Doubles>(doubles: &D) -> Result<(), Failure> {
    ensure(doubles.double(1).await? == 2, "it became another number")
}

/// What it adds to a number, or no answer at all where there is nothing to add.
struct Adds(Option<i32>);

impl Doubles for Adds {
    async fn double(&self, number: i32) -> Result<i32, NoAnswer> {
        a_turn().await;
        let Some(added) = self.0 else {
            return Err(NoAnswer);
        };
        Ok(number
            .saturating_add(added.saturating_mul(number.min(1)))
            .saturating_add(i32::from(added > 1)))
    }
}

#[test]
fn an_implementation_that_passes_every_case_passes_the_suite() {
    assert_eq!(finished(doubles().run(&Adds(Some(1)))), Ok(()));
}

#[test]
fn every_case_that_fails_is_named_with_why() {
    let failures = finished(doubles().run(&Adds(Some(0)))).unwrap_err();
    assert_eq!(failures.cases().collect::<Vec<_>>(), ["one becomes two"]);
    let said = "doubles: 1 of 2 cases failed\n- one becomes two: it became another number";
    assert_eq!(failures.to_string(), said);
    assert_eq!(format!("{failures:?}"), said);

    let failures = finished(doubles().run(&Adds(Some(2)))).unwrap_err();
    assert_eq!(failures.kind(), "failed_cases");
    assert_eq!(
        failures.cases().collect::<Vec<_>>(),
        ["zero stays zero", "one becomes two"],
        "a case that fails does not keep the next from running"
    );
}

/// Panics where it is asked to double one, after a turn.
struct Panics;

impl Doubles for Panics {
    async fn double(&self, number: i32) -> Result<i32, NoAnswer> {
        a_turn().await;
        assert_ne!(number, 1, "it cannot double one");
        Ok(number.saturating_mul(2))
    }
}

#[test]
fn a_case_that_panics_has_failed_and_the_next_still_runs() {
    crate::suite! {
        /// What doubles a number does, the case that panics first.
        fn panicking<D: Doubles>:
            one_becomes_two,
            zero_stays_zero,
    }
    let failures = finished(panicking().run(&Panics)).unwrap_err();
    assert_eq!(failures.cases().collect::<Vec<_>>(), ["one becomes two"]);
    let told = failures.to_string();
    assert!(
        told.starts_with("panicking: 1 of 2 cases failed\n- one becomes two: panicked: "),
        "{told}"
    );
    assert!(told.contains("it cannot double one"), "{told}");
}

#[test]
fn a_port_that_fails_has_failed_the_case() {
    let failures = finished(doubles().run(&Adds(None))).unwrap_err();
    assert_eq!(
        failures.to_string(),
        "doubles: 2 of 2 cases failed\n\
         - zero stays zero: no answer\n\
         - one becomes two: no answer"
    );
}

#[test]
fn a_failure_is_shown_as_it_reads() {
    let failure = Failure::new("it did not");
    assert_eq!(failure.to_string(), "it did not");
    assert_eq!(format!("{failure:?}"), "it did not");
    assert_eq!(ensure(false, "it did not"), Err(failure));
    assert_eq!(ensure(true, "it did not"), Ok(()));
}

#[test]
fn futures_run_together_take_turns_and_answer_in_their_order() {
    let turns = RefCell::new(Vec::new());
    let running = Cell::new(0);
    let most = Cell::new(0);
    let answers = finished(together([3, 1, 2].map(|waits| {
        let (turns, running, most) = (&turns, &running, &most);
        async move {
            running.set(running.get() + 1);
            for _ in 0..waits {
                most.set(most.get().max(running.get()));
                a_turn().await;
            }
            running.set(running.get() - 1);
            turns.borrow_mut().push(waits);
            waits * 10
        }
    })));
    assert_eq!(answers, [30, 10, 20]);
    assert_eq!(*turns.borrow(), [1, 2, 3]);
    assert_eq!(most.get(), 3);
}
