use super::*;
use crate::ast::Arithmetic;
use crate::limits::Limits;
use crate::parse::parse;

const FRAME: Frame = Frame {
    start: 100_000,
    end: 160_000,
    step: 20_000,
    lookback: 300_000,
    every: 60_000,
};

/// What each selector of `query` asks for.
fn asked(query: &str) -> Vec<(usize, i64, i64, bool)> {
    let tree = parse(query, Limits::new()).unwrap();
    let mut asks = Vec::new();
    FRAME
        .plan(&tree.root, FRAME.start, FRAME.end, &mut asks)
        .unwrap();
    asks.into_iter()
        .map(|ask| (ask.id, ask.from, ask.to, ask.ends))
        .collect()
}

#[test]
fn a_selector_asks_for_what_any_step_looks_at_and_no_more() {
    for (query, from, to, ends) in [
        ("a", -199_999, 160_000, true),
        ("a offset 10s", -209_999, 150_000, true),
        ("a @ 50", -249_999, 50_000, true),
        ("a @ end() offset 10s", -149_999, 150_000, true),
        ("a @ start()", -199_999, 100_000, true),
        ("a[30s]", 70_001, 160_000, false),
        ("a[30s] anchored", -229_999, 160_000, false),
        ("a[30s] smoothed", -229_999, 460_000, false),
        ("a smoothed", -199_999, 460_000, false),
        ("a[30s:7s]", -222_999, 160_000, true),
        ("a[1ms:]", -179_999, 160_000, true),
        ("abs(-(a))", -199_999, 160_000, true),
    ] {
        assert_eq!(asked(query), [(0, from, to, ends)], "{query}");
    }
}

#[test]
fn every_selector_of_a_query_asks() {
    let ids = |query| asked(query).iter().map(|ask| ask.0).collect::<Vec<_>>();
    assert_eq!(ids("a + b"), [0, 1]);
    assert_eq!(ids("topk(scalar(a), b)"), [0, 1]);
    assert_eq!(ids("clamp(a, scalar(b), scalar(c))"), [0, 1, 2]);
    // Between no two whole minutes there is nothing to ask for.
    assert_eq!(ids("sum_over_time(a[1s:1h])"), [] as [usize; 0]);
}

#[test]
fn a_grid_starts_after_its_range_does_on_a_multiple_of_its_step() {
    let grid = |first, last, step| Grid { first, last, step };
    assert_eq!(grid(0, 20, 10).moments(), [0, 10, 20]);
    assert_eq!(grid(0, 19, 10).moments(), [0, 10]);
    assert_eq!(grid(5, 5, 10).moments(), [5]);
    assert_eq!(grid(6, 5, 10).moments(), [] as [i64; 0]);
    assert_eq!(grid(6, 5, 10).count(), 0);

    let tree = parse("a[20s:10s]", Limits::new()).unwrap();
    let Node::Subquery(subquery) = &tree.root.node else {
        panic!("a subquery")
    };
    for (at, first) in [
        (25_000, 10_000),
        (30_000, 20_000),
        (-25_000, -40_000),
        (-15_000, -30_000),
    ] {
        let (grid, range) = FRAME.grid(subquery, 0, at, at).unwrap();
        assert_eq!((grid.first, grid.last, range), (first, at, 20_000), "{at}");
    }
    // A step below a millisecond is none.
    let tree = parse("a[20s:0.0001]", Limits::new()).unwrap();
    let Node::Subquery(subquery) = &tree.root.node else {
        panic!("a subquery")
    };
    let refused = FRAME.grid(subquery, 7, 0, 0).map(|_| ());
    assert_eq!(refused, Err((Kind::Duration, 7)));
}

#[test]
fn a_length_is_worked_out_from_the_step_and_the_range() {
    let seconds = |seconds| Box::new(Length::Seconds(seconds));
    let refused = Err((Kind::Duration, 7));
    let both = |by, one, other| Length::Both(by, seconds(one), seconds(other));
    for (length, signed, wanted) in [
        (Length::Seconds(1.5), false, Ok(1_500)),
        (Length::Seconds(-0.000_9), true, Ok(0)),
        (Length::Seconds(0.001), false, Ok(1)),
        (Length::Seconds(1.000_999_999_9), false, Ok(1_001)),
        (Length::Step, false, Ok(20_000)),
        (Length::Range, false, Ok(60_000)),
        (Length::Negative(Box::new(Length::Step)), true, Ok(-20_000)),
        (Length::Negative(Box::new(Length::Step)), false, refused),
        (Length::Paren(seconds(0.0)), false, refused),
        (Length::Paren(seconds(0.0)), true, Ok(0)),
        (Length::Paren(seconds(1.000_9)), true, Ok(1_000)),
        (
            Length::Pick(true, seconds(1.0), seconds(2.0)),
            false,
            Ok(2_000),
        ),
        (
            Length::Pick(false, seconds(1.0), seconds(2.0)),
            false,
            Ok(1_000),
        ),
        (both(Arithmetic::Divide, 1.0, 0.0), true, refused),
        (both(Arithmetic::Remainder, 1.0, 0.0), true, refused),
        (both(Arithmetic::Subtract, 1.0, 0.0), true, Ok(1_000)),
        (both(Arithmetic::Power, 10.0, 300.0), true, refused),
        (both(Arithmetic::Power, -1.0, 0.5), true, refused),
    ] {
        assert_eq!(FRAME.length(&length, signed, 7), wanted, "{length:?}");
    }
}
