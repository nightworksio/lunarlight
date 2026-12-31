use std::future::ready;
use std::pin::pin;
use std::task::{Poll, Waker};

use lunarlight_testkit::{StillWaiting, a_turn, answered, poll_with};

use super::*;

/// What a host would hand a build: a name it reads.
struct Given {
    name: &'static str,
}

/// What a host built with it: the length of that name.
#[derive(Debug, PartialEq, Eq)]
struct Built(usize);

/// The build a host runs: `build`, whichever of the two it is, with `given`.
fn built<M, B: Build<Given, Built, M>>(
    build: &B,
    given: &Given,
) -> Result<Result<Built, B::Error>, StillWaiting> {
    answered(build.build(given))
}

fn at_once(given: &Given) -> Result<Built, &'static str> {
    if given.name.is_empty() {
        return Err("no name");
    }
    Ok(Built(given.name.len()))
}

async fn after_asking(given: &Given) -> Result<Built, &'static str> {
    // What it reads borrows what it was handed across the wait.
    let name = given.name;
    ready(()).await;
    if name.is_empty() {
        return Err("no name");
    }
    Ok(Built(name.len()))
}

#[test]
fn a_function_that_answers_at_once_builds() {
    let given = Given { name: "notes" };
    assert_eq!(built(&at_once, &given), Ok(Ok(Built(5))));
    assert_eq!(built(&at_once, &Given { name: "" }), Ok(Err("no name")));
}

#[test]
fn an_async_function_builds_with_what_it_was_handed() {
    let given = Given { name: "notes" };
    assert_eq!(built(&after_asking, &given), Ok(Ok(Built(5))));
    assert_eq!(
        built(&after_asking, &Given { name: "" }),
        Ok(Err("no name"))
    );
}

#[test]
fn closures_of_either_kind_build() {
    let given = Given { name: "abc" };
    let now = |given: &Given| Ok::<_, ()>(Built(given.name.len()));
    assert_eq!(built(&now, &given), Ok(Ok(Built(3))));
    let waits = async |given: &Given| Ok::<_, ()>(Built(given.name.len()));
    assert_eq!(built(&waits, &given), Ok(Ok(Built(3))));
}

#[test]
fn a_build_that_waits_is_built_once_its_wait_is_over() {
    let waiting = async |given: &Given| {
        a_turn().await;
        Ok::<_, ()>(Built(given.name.len()))
    };
    let given = Given { name: "abcd" };
    let mut building = pin!(Build::<Given, Built, _>::build(&waiting, &given));
    assert_eq!(poll_with(building.as_mut(), Waker::noop()), Poll::Pending);
    assert_eq!(
        poll_with(building, Waker::noop()),
        Poll::Ready(Ok(Built(4)))
    );
}

#[test]
fn a_build_held_with_its_types_builds_as_the_function_it_holds() {
    let erased = Erased::<_, Built, Now<&'static str>>::new(at_once);
    let given = Given { name: "notes" };
    assert_eq!(built(erased.build(), &given), Ok(Ok(Built(5))));
}
