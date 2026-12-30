use lunarlight_clock::Timestamp;
use lunarlight_testkit::StoppedClock;

use super::*;
use crate::ast::{Operator, Set};
use crate::limits::Limits;
use crate::parse::parse;

fn fixed(query: &str) -> bool {
    is_fixed(&parse(query, Limits::new()).unwrap().root)
}

#[test]
fn what_no_step_changes_is_told_from_what_one_does() {
    for query in [
        "1",
        "a @ 1",
        "a[5m] @ 1",
        "a[5m:] @ 1",
        "-(a @ 1)",
        "a @ 1 + 2",
        "sum(a @ 1)",
        "topk(1, a @ 1)",
        "rate(a[5m] @ 1)",
        "timestamp(a @ 1)",
        "pi()",
    ] {
        assert!(fixed(query), "{query}");
    }
    for query in [
        "a",
        "a[5m]",
        "a[5m:]",
        "a @ 1 + a",
        "a + a @ 1",
        "topk(scalar(a), a @ 1)",
        "topk(1, a)",
        "time()",
        "hour()",
        "hour(a @ 1)",
        "timestamp(a)",
        "timestamp(abs(a @ 1))",
        "predict_linear(a[5m] @ 1, 5)",
        "clamp_max(a @ 1, scalar(a))",
    ] {
        assert!(!fixed(query), "{query}");
    }
}

#[test]
fn samples_between_two_moments_leave_out_the_first() {
    let samples: Vec<Sample> = (0..5).map(|at| Sample { at, value: 0.0 }).collect();
    let found = |from, to| {
        let within = between(&samples, from, to);
        (within.first().map(|it| it.at), within.len())
    };
    assert_eq!(found(1, 3), (Some(2), 2));
    assert_eq!(found(-1, 9), (Some(0), 5));
    assert_eq!(found(3, 1), (None, 0));
}

#[test]
fn a_range_is_no_value_and_a_value_is_no_range() {
    let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
    let mut evaluator = Evaluator {
        frame: Frame {
            start: 0,
            end: 0,
            step: 0,
            lookback: 1,
            every: 1,
        },
        delayed: false,
        fetched: &[],
        meter: Meter::new(&clock, Limits::new()),
        notes: Notes::default(),
    };
    let root = |query| parse(query, Limits::new()).unwrap().root;
    for query in ["a[5m]", "a[5m:]", "\"a\""] {
        let refused = evaluator.value(&root(query), &[0]).map(|_| ());
        assert_eq!(refused, Err((Kind::Type, 0)), "{query}");
    }
    let refused = evaluator.ranged(&root("a"), &[0]).map(|_| ());
    assert_eq!(refused, Err((Kind::Type, 0)));
    // A subquery that no step asks has nothing to say.
    let asked = evaluator.ranged(&root("a[5m:]"), &[]);
    assert_eq!(asked.map(|ranged| ranged.rows.len()), Ok(0));
}

#[test]
fn an_operator_of_whole_series_makes_no_number_of_two() {
    for operator in [Operator::Set(Set::And), Operator::Trim("</")] {
        assert_eq!(operator.made(1.0, 1.0, 1.0, true), None, "{operator:?}");
    }
    assert_eq!(call::text(None), "");
}
