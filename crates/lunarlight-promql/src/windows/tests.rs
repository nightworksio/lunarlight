use super::*;

fn samples(of: &[(i64, f64)]) -> Vec<Sample> {
    of.iter()
        .map(|(at, value)| Sample {
            at: *at,
            value: *value,
        })
        .collect()
}

fn window(from: i64, to: i64) -> Window {
    Window {
        from,
        to,
        step: to,
        extended: None,
        parameter: 0.0,
    }
}

#[test]
fn a_range_with_nothing_in_it_answers_nothing() {
    for by in [Over::Rate, Over::Sum, Over::Present, Over::Resets] {
        assert_eq!(over(by, &[], window(0, 10)), None);
    }
}

#[test]
fn growth_is_drawn_to_an_end_only_where_it_is_near() {
    // Three samples ten seconds apart: up to eleven is near.
    let held = samples(&[(20_000, 100.0), (30_000, 110.0), (40_000, 120.0)]);
    for (from, to, grown) in [
        (20_000, 40_000, 20.0),
        (10_000, 40_000, 30.0),
        (9_000, 40_000, 25.0),
        (9_001, 40_000, 30.999),
        (20_000, 50_999, 30.999),
        (20_000, 51_000, 25.0),
    ] {
        let found = over(Over::Increase, &held, window(from, to)).unwrap();
        assert!((found - grown).abs() < 1e-9, "{from} {to} {found}");
    }
}

#[test]
fn a_counter_is_not_drawn_back_past_none() {
    let held = samples(&[(20_000, 2.0), (30_000, 12.0)]);
    let found = |by| over(by, &held, window(10_000, 30_000)).unwrap();
    // It was none two seconds before the first of the samples.
    assert!((found(Over::Increase) - 12.0).abs() < 1e-9);
    assert!((found(Over::Delta) - 20.0).abs() < 1e-9);
    assert!((found(Over::Rate) - 0.6).abs() < 1e-9);
}

#[test]
fn samples_of_one_moment_say_nothing_of_growth() {
    let held = samples(&[(5_000, 1.0), (5_000, 3.0)]);
    assert_eq!(over(Over::InstantRate, &held, window(0, 5_000)), None);
    assert_eq!(over(Over::InstantDelta, &held, window(0, 5_000)), None);
    assert_eq!(over(Over::Delta, &held, window(0, 5_000)), Some(2.0));
}

#[test]
fn a_range_on_its_own_has_a_value_at_each_end() {
    let held = samples(&[(0, 0.0), (10_000, 10.0), (20_000, 0.0)]);
    let bounded = |extended, from, to| {
        let window = Window {
            extended: Some(extended),
            ..window(from, to)
        };
        // No sample after the range is read for one that is anchored.
        let read = held.partition_point(|sample| extended == Extended::Smoothed || sample.at <= to);
        bounded(&held[..read], window)
            .into_iter()
            .map(|sample| (sample.at, sample.value))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        bounded(Extended::Smoothed, 5_000, 15_000),
        [(5_000, 5.0), (10_000, 10.0), (15_000, 5.0)]
    );
    assert_eq!(
        bounded(Extended::Anchored, 5_000, 15_000),
        [(5_000, 0.0), (10_000, 10.0), (15_000, 10.0)]
    );
    assert_eq!(
        bounded(Extended::Anchored, 0, 10_000),
        [(0, 0.0), (10_000, 10.0)]
    );
    assert_eq!(bounded(Extended::Anchored, 20_000, 30_000), []);
    // The first sample stands at the end of a range that nothing is before.
    assert_eq!(
        bounded(Extended::Smoothed, -10_000, 0),
        [(-10_000, 0.0), (0, 0.0)]
    );
    assert_eq!(bounded(Extended::Smoothed, -20_000, -10_000), []);
}

#[test]
fn a_sample_at_the_end_of_a_range_is_its_value_and_none_that_is_drawn() {
    // Drawn from the first, the last would be rounded off to none.
    let held = samples(&[(0, 1e17), (10_000, 1.0)]);
    let window = Window {
        extended: Some(Extended::Smoothed),
        ..window(5_000, 10_000)
    };
    let last = bounded(&held, window).pop();
    let expected = Sample {
        at: 10_000,
        value: 1.0,
    };
    assert_eq!(last, Some(expected));
}

#[test]
fn a_sample_at_the_start_of_a_range_is_its_value_whatever_comes_next() {
    let held = samples(&[(0, 1.0), (10_000, f64::INFINITY)]);
    let window = Window {
        extended: Some(Extended::Smoothed),
        ..window(0, 10_000)
    };
    let values: Vec<f64> = bounded(&held, window).iter().map(|it| it.value).collect();
    assert_eq!(values, [1.0, f64::INFINITY]);
}

#[test]
fn a_counter_that_stands_still_grows_by_nothing() {
    let held = samples(&[(0, 5.0), (10_000, 5.0)]);
    let found = over(Over::InstantRate, &held, window(-1, 10_000));
    assert_eq!(found, Some(0.0));
    let within = Window {
        extended: Some(Extended::Smoothed),
        ..window(5_000, 10_000)
    };
    assert_eq!(over(Over::Increase, &held, within), Some(0.0));
}

#[test]
fn a_line_through_equal_values_is_flat_to_the_last_bit() {
    let held = samples(&[(0, 0.1), (1_000, 0.1), (3_000, 0.1)]);
    assert_eq!(line(&held, 3_000), Some((0.0, 0.1)));
}

#[test]
fn a_smoothed_value_lies_between_two_samples() {
    let held = samples(&[(0, 0.0), (10_000, 10.0)]);
    for (at, value) in [
        (-1, None),
        (0, Some(0.0)),
        (2_500, Some(2.5)),
        (10_000, Some(10.0)),
        (10_001, Some(10.0)),
    ] {
        assert_eq!(smoothed(&held, at), value, "{at}");
    }
    // A sample at the moment is its value, whatever comes next.
    let endless = samples(&[(0, 1.0), (10_000, f64::INFINITY)]);
    assert_eq!(smoothed(&endless, 0), Some(1.0));
}
