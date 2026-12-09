//! The test that kills every mutant of `add`.

#[test]
fn two_and_three_are_five() {
    assert_eq!(kit_fixture::add(2, 3), 5);
}
