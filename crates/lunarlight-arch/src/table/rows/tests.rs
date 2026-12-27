use super::*;

/// The rows are joined when the crate is compiled, so that is done here once
/// more, where what it makes can be seen.
#[test]
fn every_row_of_every_file_is_in_the_table_once_and_in_order() {
    let parts = std::hint::black_box(PARTS);
    let all: Vec<Component> = parts.concat();
    assert_eq!(ROWS, all);
    assert_eq!(count(parts), all.len());
    assert_eq!(joined::<{ ROWS.len() }>(parts), all[..]);
    assert_eq!(count(&[]), 0);
}

#[test]
fn no_more_rows_are_joined_than_there_is_room_for() {
    let (one, two) = (core("a", Layer::Base), core("b", Layer::Values));
    let parts: &[&[Component]] = &[&[one], &[], &[two]];
    let parts = std::hint::black_box(parts);
    assert_eq!(joined::<1>(parts), [one]);
    assert_eq!(joined::<2>(parts), [one, two]);
}

#[test]
fn each_file_holds_whole_layers_after_those_of_the_file_before_it() {
    let layers = |part: &[Component]| {
        let layers = part.iter().map(|row| row.layer);
        (layers.clone().min(), layers.max())
    };
    let spans: Vec<_> = PARTS.iter().map(|part| layers(part)).collect();
    for (before, after) in spans.iter().zip(spans.iter().skip(1)) {
        assert!(before.1 < after.0, "{before:?} and {after:?}");
    }
}
