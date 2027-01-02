use std::thread;

use lunarlight_said::Says as _;

use super::*;

#[test]
fn a_unit_names_one_of_it_and_many() {
    for (unit, one, many) in [
        (Currency::REQUESTS, "request", "requests"),
        (Currency::BYTES, "byte", "bytes"),
        (Currency::TOKENS, "token", "tokens"),
        (Currency::CHARACTERS, "character", "characters"),
        (Currency::new("credit", "credits"), "credit", "credits"),
    ] {
        assert_eq!((unit.one(), unit.many()), (one, many));
        assert_eq!(unit.of(1), one);
        assert_eq!(unit.of(0), many);
        assert_eq!(unit.of(2), many);
        assert_eq!(unit.of(u64::MAX), many);
    }
}

#[test]
fn a_new_allowance_has_spent_and_held_nothing() {
    let allowance = Allowance::new(Currency::TOKENS, 1_000);
    assert_eq!(allowance.unit(), Currency::TOKENS);
    assert_eq!(allowance.most(), 1_000);
    assert_eq!(
        (allowance.spent(), allowance.held(), allowance.left()),
        (0, 0, 1_000)
    );
}

#[test]
fn a_reservation_holds_its_estimate_until_it_is_settled() {
    let allowance = Allowance::new(Currency::TOKENS, 1_000);
    let reserved = allowance.reserve(600).unwrap();
    assert_eq!(reserved.held(), 600);
    assert_eq!(
        (allowance.spent(), allowance.held(), allowance.left()),
        (0, 600, 400)
    );
    reserved.settle(450);
    assert_eq!(
        (allowance.spent(), allowance.held(), allowance.left()),
        (450, 0, 550)
    );
}

#[test]
fn what_is_left_may_be_reserved_to_the_last_unit_and_no_further() {
    let allowance = Allowance::new(Currency::TOKENS, 1_000);
    let first = allowance.reserve(600).unwrap();
    let refused = allowance.reserve(401).unwrap_err();
    assert_eq!(
        (
            refused.unit(),
            refused.most(),
            refused.asked(),
            refused.left()
        ),
        (Currency::TOKENS, 1_000, 401, 400)
    );
    assert_eq!(allowance.held(), 600, "a refusal holds nothing");
    let last = allowance.reserve(400).unwrap();
    assert_eq!(allowance.left(), 0);
    assert!(allowance.reserve(1).is_err());
    first.settle(600);
    last.settle(400);
    assert_eq!((allowance.spent(), allowance.left()), (1_000, 0));
}

#[test]
fn work_that_came_to_more_than_its_estimate_is_counted_past_the_most() {
    let allowance = Allowance::new(Currency::TOKENS, 1_000);
    allowance.reserve(900).unwrap().settle(1_200);
    assert_eq!(
        (allowance.spent(), allowance.held(), allowance.left()),
        (1_200, 0, 0)
    );
    let refused = allowance.reserve(1).unwrap_err();
    assert_eq!(refused.left(), 0);
    // Nothing costs nothing, spent or not.
    allowance.reserve(0).unwrap().settle(0);
    assert_eq!(allowance.spent(), 1_200);
}

#[test]
fn a_released_reservation_costs_nothing() {
    let allowance = Allowance::new(Currency::REQUESTS, 10);
    allowance.reserve(4).unwrap().release();
    assert_eq!(
        (allowance.spent(), allowance.held(), allowance.left()),
        (0, 0, 10)
    );
}

#[test]
fn a_reservation_dropped_unsettled_counts_its_estimate() {
    let allowance = Allowance::new(Currency::REQUESTS, 10);
    drop(allowance.reserve(4).unwrap());
    assert_eq!(
        (allowance.spent(), allowance.held(), allowance.left()),
        (4, 0, 6)
    );
}

#[test]
fn spending_at_once_is_refused_where_too_little_is_left() {
    let allowance = Allowance::new(Currency::CHARACTERS, 100);
    assert_eq!(allowance.spend(60), Ok(()));
    assert_eq!((allowance.spent(), allowance.held()), (60, 0));
    let refused = allowance.spend(41).unwrap_err();
    assert_eq!((refused.asked(), refused.left()), (41, 40));
    assert_eq!(allowance.spent(), 60);
    assert_eq!(allowance.spend(40), Ok(()));
    assert_eq!(allowance.left(), 0);
}

#[test]
fn what_is_counted_is_spent_whatever_is_left() {
    let allowance = Allowance::new(Currency::BYTES, 100);
    allowance.count(70);
    allowance.count(70);
    assert_eq!((allowance.spent(), allowance.left()), (140, 0));
    allowance.count(u64::MAX);
    assert_eq!(allowance.spent(), u64::MAX);
    assert_eq!(allowance.reserve(1).unwrap_err().left(), 0);
}

#[test]
fn reservations_out_at_once_hold_no_more_than_is_left() {
    let allowance = Allowance::new(Currency::REQUESTS, u64::MAX);
    let first = allowance.reserve(u64::MAX).unwrap();
    assert!(allowance.reserve(1).is_err());
    first.release();
    assert_eq!(allowance.left(), u64::MAX);
}

#[test]
fn tasks_that_reserve_together_never_reserve_more_than_the_most() {
    let allowance = Allowance::new(Currency::REQUESTS, 100);
    let granted: usize = thread::scope(|scope| {
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    (0..50)
                        .filter_map(|_| allowance.reserve(1).ok())
                        .map(|reserved| reserved.settle(1))
                        .count()
                })
            })
            .collect();
        tasks.into_iter().map(|task| task.join().unwrap()).sum()
    });
    assert_eq!(granted, 100);
    assert_eq!((allowance.spent(), allowance.left()), (100, 0));
}

#[test]
fn a_refusal_names_the_unit_and_the_numbers_alone() {
    let refusal = |unit, most, asked, left| Overdrawn {
        unit,
        most,
        asked,
        left,
    };
    for (overdrawn, shown) in [
        (
            refusal(Currency::TOKENS, 1_000, 600, 400),
            "the allowance of 1000 tokens cannot pay for 600 more tokens: 400 are left",
        ),
        (
            refusal(Currency::REQUESTS, 1, 1, 0),
            "the allowance of 1 request cannot pay for 1 more request: 0 are left",
        ),
        (
            refusal(Currency::BYTES, 2, 2, 1),
            "the allowance of 2 bytes cannot pay for 2 more bytes: 1 is left",
        ),
        (
            refusal(Currency::BYTES, 1, 2, 1),
            "the allowance of 1 byte cannot pay for 2 more bytes: 1 is left",
        ),
    ] {
        assert_eq!(overdrawn.to_string(), shown);
        assert_eq!(overdrawn.said().id(), "pace.allowance.overdrawn");
        assert_eq!(overdrawn.kind(), "overdrawn");
    }
}
