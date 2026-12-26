use super::*;

#[test]
fn a_symbol_that_occurs_more_often_has_no_longer_a_code() {
    let counts = [1, 1, 2, 3, 5, 8];
    assert_eq!(lengths(&counts, 15), [5, 5, 4, 3, 2, 1]);
    // Held to fewer bits, the longest are shortened at the least cost.
    assert_eq!(lengths(&counts, 4), [4, 4, 3, 2, 2, 2]);
    assert_eq!(lengths(&counts, 3), [3, 3, 3, 3, 2, 2]);
}

#[test]
fn a_symbol_that_does_not_occur_has_no_code_and_one_alone_has_one_bit() {
    assert_eq!(lengths(&[], 15), b"");
    assert_eq!(lengths(&[0, 0], 15), [0, 0]);
    assert_eq!(lengths(&[0, 7, 0], 15), [0, 1, 0]);
    assert_eq!(lengths(&[1, 2], 15), [1, 1]);
}

#[test]
fn of_symbols_as_frequent_the_later_are_the_shorter() {
    assert_eq!(lengths(&[5, 0, 5, 5], 15), [2, 0, 2, 1]);
    assert_eq!(lengths(&[4; 5], 7), [3, 3, 2, 2, 2]);
}

#[test]
fn a_code_is_written_from_its_highest_bit() {
    // RFC 1951's own: A, B, C and D of 2, 1, 3 and 3 bits are 10, 0, 110
    // and 111, each written here with its first bit the lowest.
    let code = Written::new(&[2, 1, 3, 3]);
    let written: Vec<_> = (0..5).map(|symbol| code.of(symbol)).collect();
    assert_eq!(written, [(0b01, 2), (0, 1), (0b011, 3), (0b111, 3), (0, 0)]);
    // The longest there is, and a symbol with no code among them.
    let code = Written::new(&[15, 0, 15, 1]);
    assert_eq!(code.of(0), (1, 15));
    assert_eq!(code.of(1), (0, 0));
    assert_eq!(code.of(2), (0x4001, 15));
    assert_eq!(code.of(3), (0, 1));
}
