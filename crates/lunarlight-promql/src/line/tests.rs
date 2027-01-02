use lunarlight_clock::Timestamp;
use lunarlight_testkit::StoppedClock;

use super::*;
use crate::limits::Limits;

fn line(job: &str, points: &[Option<f64>]) -> Line {
    Line {
        labels: Labels::new([("job", job)]),
        unnamed: false,
        points: points.to_vec(),
    }
}

fn shown(lines: &[Line]) -> Vec<(&str, &[Option<f64>])> {
    lines
        .iter()
        .map(|line| (line.labels.get("job"), line.points.as_slice()))
        .collect()
}

#[test]
fn lines_of_the_same_labels_are_one_where_they_do_not_meet() {
    let lines = vec![
        line("b", &[Some(1.0), None]),
        line("a", &[None, Some(2.0)]),
        line("b", &[None, Some(3.0)]),
    ];
    let one = merged(lines).unwrap();
    assert_eq!(
        shown(&one),
        [
            ("b", [Some(1.0), Some(3.0)].as_slice()),
            ("a", [None, Some(2.0)].as_slice())
        ]
    );
    let met = vec![line("a", &[Some(1.0)]), line("a", &[Some(1.0)])];
    assert_eq!(merged(met).unwrap_err(), Kind::SameLabels);
}

#[test]
fn values_are_gathered_by_their_labels_and_paid_for_once() {
    let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
    let mut meter = Meter::new(&clock, Limits::new().samples(4));
    let mut gathered = Gathered::default();
    let labels = |job| Labels::new([("job", job)]);
    let unused = gathered.place(labels("unused"), false);
    let one = gathered.place(labels("one"), false);
    let other = gathered.place(labels("other"), true);
    assert_eq!(gathered.place(labels("one"), false), one);
    assert_ne!(unused, one);

    assert_eq!(gathered.put(one, (0, 2), 5.0, &mut meter), Ok(()));
    assert_eq!(gathered.put(one, (1, 2), 6.0, &mut meter), Ok(()));
    assert_eq!(meter.left(), 2);
    // A place nothing was given takes no value and costs none.
    assert_eq!(gathered.put(9, (0, 2), 5.0, &mut meter), Ok(()));
    assert_eq!(meter.left(), 2);
    assert_eq!(
        gathered.put(one, (1, 2), 6.0, &mut meter),
        Err(Kind::SameLabels)
    );
    assert_eq!(gathered.count(other, (1, 2), &mut meter), Ok(()));
    assert_eq!(gathered.count(other, (1, 2), &mut meter), Ok(()));
    assert_eq!(
        gathered.put(unused, (0, 2), 1.0, &mut meter),
        Err(Kind::TooManySamples { most: 4 })
    );
    let lines = gathered.lines();
    assert_eq!(
        shown(&lines),
        [
            ("one", [Some(5.0), Some(6.0)].as_slice()),
            ("other", [None, Some(2.0)].as_slice())
        ]
    );
    assert!(lines[1].unnamed && !lines[0].unnamed);
}

#[test]
fn a_line_has_a_value_where_it_has_one() {
    let held = line("a", &[None, Some(2.0)]);
    assert!(held.has_any() && !line("a", &[None]).has_any());
    assert_eq!(
        [held.at(0), held.at(1), held.at(2)],
        [None, Some(2.0), None]
    );
    assert_eq!(Held::Vector(vec![held]).numbers(), Vec::<f64>::new());
    assert!(Held::Scalar(vec![1.0]).lines().is_empty());
}
