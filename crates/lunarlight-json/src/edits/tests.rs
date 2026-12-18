use super::*;

#[test]
fn a_text_without_edits_is_the_same_text() {
    let edits = Edits::new();
    assert!(edits.is_empty());
    assert_eq!(edits.apply("één\r\n").expect("it fits"), "één\r\n");
}

#[test]
fn edits_are_made_where_they_belong_in_any_order() {
    let mut edits = Edits::new();
    edits.replace(8..11, "3");
    edits.replace(4..7, "");
    edits.replace(4..4, "a");
    edits.replace(4..4, "b");
    edits.replace(11..11, "!");
    assert!(!edits.is_empty());
    let ranges: Vec<Range<usize>> = edits
        .replacements()
        .iter()
        .map(Replacement::range)
        .collect();
    assert_eq!(ranges, [4..4, 4..4, 4..7, 8..11, 11..11]);
    let texts: Vec<&str> = edits.replacements().iter().map(Replacement::text).collect();
    assert_eq!(texts, ["a", "b", "", "3", "!"]);
    assert_eq!(edits.apply("one two six").expect("it fits"), "one ab 3!");
}

#[test]
fn edits_of_another_list_come_after_those_at_the_same_place() {
    let mut edits = Edits::new();
    edits.replace(1..1, "a");
    let mut other = Edits::new();
    other.replace(1..1, "b");
    other.replace(0..1, "c");
    edits.extend(other);
    assert_eq!(edits.apply("xy").expect("it fits"), "caby");
}

#[test]
fn a_replacement_that_does_not_fit_the_text_is_refused() {
    for (range, at) in [
        (2..3, 2),
        (1..2, 1),
        (5..6, 5),
        (3..9, 3),
        (Range { start: 4, end: 1 }, 4),
    ] {
        let mut edits = Edits::new();
        edits.replace(range.clone(), "");
        let error = edits.apply("aéb").expect_err("it does not fit");
        assert_eq!((error.reason(), error.at()), (Kind::Range, at), "{range:?}");
    }
    let mut edits = Edits::new();
    edits.replace(0..2, "x");
    edits.replace(1..1, "y");
    let error = edits.apply("abc").expect_err("they overlap");
    assert_eq!((error.reason(), error.at()), (Kind::Range, 1));
    // Ranges that touch do not overlap.
    let mut edits = Edits::new();
    edits.replace(0..1, "x");
    edits.replace(1..2, "y");
    edits.replace(2..2, "z");
    edits.replace(3..3, "!");
    assert_eq!(edits.apply("abc").expect("it fits"), "xyzc!");
}

#[test]
fn the_length_after_counts_what_goes_and_what_comes() {
    let mut edits = Edits::new();
    assert_eq!(edits.length_after(5), 5);
    edits.replace(0..3, "a");
    edits.replace(3..3, "bcd");
    assert_eq!(edits.length_after(5), 6);
    assert_eq!(
        edits.apply("12345").expect("it fits").len(),
        edits.length_after(5)
    );
}

#[test]
fn a_replacement_shows_its_range_and_length_and_not_its_text() {
    let mut edits = Edits::new();
    edits.replace(1..2, "secret");
    assert_eq!(format!("{edits:?}"), "[1..2 => 6 bytes]");
    edits.replace(3..3, "s");
    assert_eq!(format!("{edits:?}"), "[1..2 => 6 bytes, 3..3 => 1 byte]");
    assert_eq!(edits.clone(), edits);
}

#[test]
fn wiped_edits_hold_no_text_and_keep_their_places() {
    let mut edits = Edits::new();
    edits.replace(0..3, "hunter2");
    edits.replace(4..4, "secret");
    edits.wipe();
    let texts: Vec<&str> = edits.replacements().iter().map(Replacement::text).collect();
    assert_eq!(texts, ["", ""]);
    let ranges: Vec<Range<usize>> = edits
        .replacements()
        .iter()
        .map(Replacement::range)
        .collect();
    assert_eq!(ranges, [0..3, 4..4]);
}
