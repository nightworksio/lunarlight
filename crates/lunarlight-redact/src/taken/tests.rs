use super::*;

/// The places taken, as pairs, which read more plainly than ranges.
fn taken(places: &Places) -> Vec<(usize, usize)> {
    let taken = places.clone().taken().into_iter();
    taken.map(|(range, _)| (range.start, range.end)).collect()
}

fn mark(range: Range<usize>, taken: bool) -> Mark {
    Mark {
        range,
        order: 2,
        taken,
        shown: Shown::Open,
        quote: None,
        value: None,
        drawn: None,
    }
}

#[test]
fn a_quoted_marker_read_again_is_one_place() {
    // `ab1cd` read as `ab"[REDACTED]"cd`, then read again where a rule
    // takes the `a` and the marker within the quotes is a wall.
    let mut places = Places::new(5);
    places.read(&[mark(2..3, true)], 5, |_| 12);
    assert_eq!(taken(&places), [(2, 3)]);
    places.read(&[mark(0..1, true), mark(3..13, false)], 16, |_| 3);
    assert_eq!(taken(&places), [(0, 1), (2, 3)]);
}

#[test]
fn a_marker_stands_for_what_it_took_through_every_reading() {
    // `ab secret cd` read as `ab [X] cd`, then `ab [X] cd` read as
    // `[X]`, the whole of it, where a marker of three bytes stands.
    let mut places = Places::new(12);
    places.read(&[mark(3..9, true)], 12, |_| 3);
    assert_eq!(taken(&places), [(3, 9)]);
    places.read(&[mark(0..9, true)], 9, |_| 3);
    assert_eq!(taken(&places), [(0, 12)]);
}

#[test]
fn a_marker_is_of_the_rule_that_wrote_it_last() {
    let ruled = |range, order| Mark {
        order,
        ..mark(range, true)
    };
    let mut places = Places::new(12);
    places.read(&[ruled(0..2, 4), ruled(3..9, 5)], 12, |_| 3);
    assert_eq!(places.clone().taken(), [(0..2, 4), (3..9, 5)]);
    // The second marker is taken with what follows it, by another rule.
    places.read(&[ruled(4..10, 6)], 10, |_| 3);
    assert_eq!(places.taken(), [(0..2, 4), (3..12, 6)]);
}

#[test]
fn a_marker_that_was_there_is_no_place_of_its_own() {
    // `[X] a secret` read as `[X] a [X]`, the first written back.
    let mut places = Places::new(12);
    places.read(&[mark(0..3, false), mark(6..12, true)], 12, |_| 3);
    assert_eq!(taken(&places), [(6, 12)]);
    // And then `[X] a [X]` as `[X][X]`, its middle taken.
    places.read(
        &[mark(0..3, false), mark(3..6, true), mark(6..9, false)],
        9,
        |_| 3,
    );
    assert_eq!(taken(&places), [(3, 6), (6, 12)]);
}

#[test]
fn markers_side_by_side_are_two_places() {
    let mut places = Places::new(4);
    places.read(&[mark(0..2, true), mark(2..4, true)], 4, |_| 5);
    assert_eq!(taken(&places), [(0, 2), (2, 4)]);
}

#[test]
fn a_reading_that_starts_at_a_marker_takes_what_it_stood_for() {
    // `ab secret cd` read as `ab [X] cd`, then `ab [X] cd` read with the
    // marker and what follows it taken: `ab [X]`, which stands for all of
    // `secret cd`.
    let mut places = Places::new(12);
    places.read(&[mark(3..9, true)], 12, |_| 3);
    places.read(&[mark(3..9, true)], 9, |_| 3);
    assert_eq!(taken(&places), [(3, 12)]);
}

#[test]
fn a_mark_is_named_where_every_named_value_in_it_has_the_one_name() {
    use Shown::{Named, Open, Plain};
    assert_eq!(Open.and(Open), Open);
    assert_eq!(Open.and(Named(1)), Named(1));
    assert_eq!(Named(1).and(Open), Named(1));
    assert_eq!(Named(1).and(Named(1)), Named(1));
    assert_eq!(Named(1).and(Named(2)), Plain);
    assert_eq!(Named(1).and(Plain), Plain);
    assert_eq!(Plain.and(Named(1)), Plain);
    assert_eq!(Plain.and(Open), Plain);
}

#[test]
fn each_marker_is_as_long_as_it_is_written() {
    // `a xx b yy` read as `a [X:LONG] b [X]`.
    let mut places = Places::new(9);
    let marks = [mark(2..4, true), mark(7..9, true)];
    places.read(&marks, 9, |mark| if mark.range.start == 2 { 8 } else { 3 });
    assert_eq!(taken(&places), [(2, 4), (7, 9)]);
    // and then `a [X:LONG] b [X]` read as `[X]`, the whole of it.
    places.read(&[mark(0..16, true)], 16, |_| 3);
    assert_eq!(taken(&places), [(0, 9)]);
}

#[test]
fn what_is_kept_is_placed_in_the_text_as_it_was_given() {
    // `ab secret cd`, of which `secret cd` is written, as `[X] cd`, then
    // that read as `[X] [X]`, and of that, what is after the first marker.
    let mut places = Places::new(12);
    places.after(3);
    places.read(&[mark(0..6, true)], 9, |_| 3);
    assert_eq!(places.kept().collect::<Vec<_>>(), [(&(3..6), &(9..12))]);
    places.read(&[mark(0..3, false), mark(4..6, true)], 6, |_| 3);
    assert_eq!(places.kept().collect::<Vec<_>>(), [(&(3..4), &(9..10))]);
    places.after(3);
    assert_eq!(places.kept().collect::<Vec<_>>(), [(&(0..1), &(9..10))]);
    assert_eq!(places.taken(), [(10..12, 2)]);
}
