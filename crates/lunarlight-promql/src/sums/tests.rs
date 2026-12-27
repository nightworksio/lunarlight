use super::*;

fn bit(value: f64) -> u64 {
    value.to_bits()
}

#[test]
fn a_sum_keeps_what_each_addition_rounds_off() {
    assert_eq!(bit(added([1.0, 1e100, 1.0, -1e100]).value()), bit(2.0));
    assert_eq!(bit(added([-0.0]).value()), bit(0.0));
    let infinite = added([f64::MAX, f64::MAX, 1.0]);
    assert_eq!(bit(infinite.bounded()), bit(f64::INFINITY));
    assert_eq!(bit(added([]).value()), bit(0.0));
}

#[test]
fn a_mean_does_not_pass_the_largest_double() {
    assert!(mean([]).is_nan());
    assert_eq!(bit(mean([1.0, 2.0, 6.0])), bit(3.0));
    assert_eq!(bit(mean([1e308, 1e308, 1e308])), bit(1e308));
    assert_eq!(bit(mean([f64::MAX, f64::MAX])), bit(f64::MAX));
    // What the second addition rounds off counts in what is left of it.
    let rounded = mean([1e308, 1e292, 1e308]);
    assert_eq!(bit(rounded), bit(6.666_666_666_666_666e307));
}

#[test]
fn an_extreme_passes_over_what_is_no_number() {
    let values = [f64::NAN, 2.0, f64::NAN, 1.0, 3.0];
    assert_eq!(bit(extreme(values, false)), bit(1.0));
    assert_eq!(bit(extreme(values, true)), bit(3.0));
    assert!(extreme([f64::NAN], true).is_nan());
    // Of two that are the same, the first is held.
    for falling in [true, false] {
        assert_eq!(bit(extreme([0.0, -0.0], falling)), bit(0.0));
        assert_eq!(bit(extreme([-0.0, 0.0], falling)), bit(-0.0));
    }
}

#[test]
fn what_is_no_number_is_ranked_last_either_way() {
    assert_eq!(ranked(1.0, 2.0, false), Ordering::Less);
    assert_eq!(ranked(1.0, 2.0, true), Ordering::Greater);
    for falling in [true, false] {
        assert_eq!(ranked(f64::NAN, 2.0, falling), Ordering::Greater);
        assert_eq!(ranked(2.0, f64::NAN, falling), Ordering::Less);
        assert_eq!(ranked(f64::NAN, f64::NAN, falling), Ordering::Equal);
    }
}

#[test]
fn the_larger_and_the_smaller_are_gos() {
    let (most, least) = (f64::INFINITY, f64::NEG_INFINITY);
    for (one, other, high, low) in [
        (1.0, 2.0, 2.0, 1.0),
        (f64::NAN, most, most, f64::NAN),
        (least, f64::NAN, f64::NAN, least),
        (f64::NAN, 1.0, f64::NAN, f64::NAN),
    ] {
        assert!(same(larger(one, other), high) && same(larger(other, one), high));
        assert!(same(smaller(one, other), low) && same(smaller(other, one), low));
    }
}

#[test]
fn a_quantile_lies_between_the_two_nearest_values() {
    let of = |rank: f64, values: &[f64]| quantile(rank, &mut values.to_vec());
    let values = [4.0, 1.0, 3.0, 2.0];
    assert_eq!(bit(of(0.0, &values)), bit(1.0));
    assert_eq!(bit(of(0.5, &values)), bit(2.5));
    assert_eq!(bit(of(1.0, &values)), bit(4.0));
    assert_eq!(bit(of(-0.1, &values)), bit(f64::NEG_INFINITY));
    assert_eq!(bit(of(1.1, &values)), bit(f64::INFINITY));
    assert!(of(f64::NAN, &values).is_nan() && of(0.5, &[]).is_nan());
    // What is no number comes before the smallest one that is.
    assert!(of(0.0, &[1.0, f64::NAN]).is_nan());
    assert_eq!(bit(of(1.0, &[f64::NAN, 1.0])), bit(1.0));
    // Between two that are the same nothing is drawn, which infinity shows.
    let endless = [f64::INFINITY, f64::INFINITY];
    assert_eq!(bit(of(0.5, &endless)), bit(f64::INFINITY));
}

#[test]
fn two_numbers_are_the_same_or_neither_is_one() {
    assert!(same(0.0, -0.0) && same(f64::NAN, -f64::NAN));
    assert!(!same(1.0, 2.0) && !same(1.0, f64::NAN));
}

#[test]
fn bits_are_those_of_whole_numbers_a_double_holds() {
    let and = |one, other| arithmetic(Arithmetic::And, one, other);
    assert_eq!(bit(and(6.0, 3.0)), bit(2.0));
    assert_eq!(bit(and(9_007_199_254_740_991.0, 1.0)), bit(1.0));
    for wrong in [9_007_199_254_740_992.0, -1.0, 0.5, f64::NAN, f64::INFINITY] {
        assert!(and(wrong, 1.0).is_nan() && and(1.0, wrong).is_nan());
    }
}
