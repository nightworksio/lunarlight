use super::*;

/// The places taken, as pairs, which read more plainly than ranges.
fn taken(places: &Places) -> Vec<(usize, usize)> {
    let taken = places.clone().taken().into_iter();
    taken.map(|range| (range.start, range.end)).collect()
}

fn mark(range: Range<usize>, taken: bool) -> Mark {
    Mark {
        range,
        order: 2,
        taken,
    }
}

#[test]
fn a_marker_stands_for_what_it_took_through_every_reading() {
    // `ab secret cd` read as `ab [X] cd`, then `ab [X] cd` read as
    // `[X]`, the whole of it, where a marker of three bytes stands.
    let mut places = Places::new(12);
    places.read(&[mark(3..9, true)], 12, 3);
    assert_eq!(taken(&places), [(3, 9)]);
    places.read(&[mark(0..9, true)], 9, 3);
    assert_eq!(taken(&places), [(0, 12)]);
}

#[test]
fn a_marker_that_was_there_is_no_place_of_its_own() {
    // `[X] a secret` read as `[X] a [X]`, the first written back.
    let mut places = Places::new(12);
    places.read(&[mark(0..3, false), mark(6..12, true)], 12, 3);
    assert_eq!(taken(&places), [(6, 12)]);
    // And then `[X] a [X]` as `[X][X]`, its middle taken.
    places.read(
        &[mark(0..3, false), mark(3..6, true), mark(6..9, false)],
        9,
        3,
    );
    assert_eq!(taken(&places), [(3, 6), (6, 12)]);
}

#[test]
fn markers_side_by_side_are_two_places() {
    let mut places = Places::new(4);
    places.read(&[mark(0..2, true), mark(2..4, true)], 4, 5);
    assert_eq!(taken(&places), [(0, 2), (2, 4)]);
}

#[test]
fn a_reading_that_starts_at_a_marker_takes_what_it_stood_for() {
    // `ab secret cd` read as `ab [X] cd`, then `ab [X] cd` read with the
    // marker and what follows it taken: `ab [X]`, which stands for all of
    // `secret cd`.
    let mut places = Places::new(12);
    places.read(&[mark(3..9, true)], 12, 3);
    places.read(&[mark(3..9, true)], 9, 3);
    assert_eq!(taken(&places), [(3, 12)]);
}
