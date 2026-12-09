//! A test that passes, and that a mutant of `add` passes too: `a - b`, `a *
//! b` and an answer of 0 are all 0 for 0 and 0.

#[test]
fn nothing_and_nothing_are_nothing() {
    assert_eq!(kit_fixture::add(0, 0), 0);
}
