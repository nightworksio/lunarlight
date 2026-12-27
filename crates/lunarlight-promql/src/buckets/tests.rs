use super::*;

fn buckets(of: &[(f64, f64)]) -> Vec<Bucket> {
    of.iter()
        .map(|(bound, count)| Bucket {
            bound: *bound,
            count: *count,
        })
        .collect()
}

const ENDLESS: f64 = f64::INFINITY;

#[test]
fn buckets_are_put_in_order_and_those_of_one_bound_added() {
    let held = buckets(&[(ENDLESS, 4.0), (2.0, 1.0), (1.0, 1.0), (2.0, 2.0)]);
    let wanted = buckets(&[(1.0, 1.0), (2.0, 3.0), (ENDLESS, 4.0)]);
    assert_eq!(ordered(held), Some(wanted));
    assert_eq!(ordered(buckets(&[(1.0, 1.0)])), None);
    assert_eq!(ordered(Vec::new()), None);
}

#[test]
fn a_count_that_goes_down_is_raised_and_told_but_for_rounding() {
    let mut held = buckets(&[
        (1.0, 5.0),
        (2.0, 3.0),
        (4.0, 9.0),
        (8.0, 8.0),
        (ENDLESS, 9.0),
    ]);
    let fixed = raised(&mut held);
    let counts: Vec<f64> = held.iter().map(|bucket| bucket.count).collect();
    assert_eq!(Some(counts), Some(vec![5.0, 5.0, 9.0, 9.0, 9.0]));
    let told = Fixed {
        lowest: 2.0,
        highest: 8.0,
        by: 2.0,
    };
    assert_eq!(fixed, Some(told));

    // The most it was raised by is told, wherever that was.
    let mut later = buckets(&[(1.0, 5.0), (2.0, 4.0), (4.0, 9.0), (ENDLESS, 3.0)]);
    let told = raised(&mut later).map(|fixed| fixed.by);
    assert_eq!(told, Some(6.0));

    let mut near = buckets(&[(1.0, 5.0), (2.0, 5.0 - 1e-13), (ENDLESS, 5.0 + 1e-13)]);
    assert_eq!(raised(&mut near), None);
    assert!(near.iter().all(|bucket| same(bucket.count, 5.0)));
    assert_eq!(raised(&mut []), None);
}

#[test]
fn two_counts_are_alike_where_rounding_may_part_them() {
    assert!(alike(1.0, 1.0 + 1e-12) && alike(f64::NAN, f64::NAN));
    assert!(!alike(1.0, 1.0 + 1e-11) && !alike(0.0, 1e-300));
    assert!(!alike(1.0, f64::NAN) && !alike(f64::MAX, 1.0));
    // Below the smallest double of full precision, by that one's rounding.
    let least = f64::from_bits;
    assert!(alike(least(2_000), least(2_001)) && alike(0.0, least(4_000)));
    assert!(!alike(least(2_000), least(9_000)) && !alike(0.0, least(5_000)));
    // These two are that part of their sum apart to the last bit.
    let (one, other) = (0.421_995_771_659_6_f64, 0.421_995_771_660_444_f64);
    let part = (one - other).abs() / (one + other);
    assert_eq!(part.to_bits(), ROUNDED.to_bits());
    assert!(!alike(one, other));
}

#[test]
fn a_quantile_is_drawn_in_its_bucket() {
    let found = |rank| quantile(rank, buckets(&[(2.0, 4.0), (4.0, 8.0), (ENDLESS, 10.0)])).0;
    for (rank, value) in [(0.2, 1.0), (0.4, 2.0), (0.6, 3.0), (0.8, 4.0), (0.9, 4.0)] {
        assert!((found(rank) - value).abs() < 1e-12, "{rank}");
    }
}

#[test]
fn a_fraction_lies_between_two_bounds() {
    let held = [(2.0, 4.0), (4.0, 8.0), (ENDLESS, 10.0)];
    let found = |lower, upper| fraction(lower, upper, buckets(&held));
    for (lower, upper, part) in [
        (0.0, 2.0, 0.4),
        (1.0, 3.0, 0.4),
        (-5.0, 0.0, 0.0),
        (4.0, ENDLESS, 0.2),
        (3.0, 3.0, 0.0),
    ] {
        assert!(
            (found(lower, upper) - part).abs() < 1e-12,
            "{lower} {upper}"
        );
    }
    assert!(found(f64::NAN, 1.0).is_nan() && fraction(0.0, 1.0, Vec::new()).is_nan());
}
