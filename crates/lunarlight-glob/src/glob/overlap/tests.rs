use super::*;

/// A row of seven words, 448 places, with the places `marked` reached.
fn row(marked: &[usize]) -> Row {
    let mut row = Row::new(400);
    for on in marked {
        row.mark(*on);
    }
    row
}

/// Every place of `row` that is reached, in order, as a sweep reads them.
fn swept(row: &Row) -> Vec<usize> {
    let mut places = Vec::new();
    let mut from = 0;
    while let Some(on) = row.next(from) {
        places.push(on);
        from = on.saturating_add(1);
    }
    places
}

#[test]
fn a_row_answers_the_places_it_reached_from_where_it_is_asked() {
    // Each place asked for before the sweep, which would not end where
    // one is answered wrong.
    let row = row(&[5, 63, 64, 70, 330]);
    assert_eq!(row.next(0), Some(5));
    assert_eq!(row.next(5), Some(5));
    assert_eq!(row.next(6), Some(63));
    assert_eq!(row.next(65), Some(70));
    // Past the place reached last of its word, and words of nothing.
    assert_eq!(row.next(71), Some(330));
    assert_eq!(row.next(331), None);
    assert_eq!(row.next(1000), None);
    assert_eq!(self::row(&[]).next(0), None);
    assert_eq!(swept(&row), [5, 63, 64, 70, 330]);
}

#[test]
fn a_place_past_the_row_is_no_place_of_it() {
    let row = row(&[448, 1 << 20]);
    assert_eq!(row.next(0), None);
    assert!(row.marked.is_none());
}

#[test]
fn a_cleared_row_holds_nothing_of_what_it_reached() {
    let mut row = row(&[3, 330]);
    row.clear();
    assert_eq!(row.next(0), None);
    assert!(row.bits.iter().all(|word| *word == 0));
    row.mark(2);
    row.mark(390);
    assert_eq!(row.next(3), Some(390));
    assert_eq!(swept(&row), [2, 390]);
    // A row that holds nothing is cleared as it is.
    let mut empty = self::row(&[]);
    empty.clear();
    assert_eq!(empty.next(0), None);
}

#[test]
fn two_sets_meet_where_a_range_of_each_shares_a_value() {
    let (low, high) = ([(1, 2), (10, 12)], [(3, 9), (12, 20)]);
    assert!(meet(&low, &high));
    assert!(meet(&high, &low));
    assert!(!meet(&[(1, 2), (10, 11)], &[(3, 9), (12, 20)]));
    assert!(!meet(&[(3, 9), (12, 20)], &[(1, 2), (10, 11)]));
    assert!(!meet(&[], &high));
}
