use super::*;

#[test]
fn what_starts_a_line_is_told_apart() {
    let mark =
        |rest: &str, notes| opener(rest.as_bytes(), notes).map(|(length, mark)| (mark, length));
    assert_eq!(mark(" x", false), Some((Mark::Space, 1)));
    assert_eq!(mark("\tx", false), Some((Mark::Space, 1)));
    assert_eq!(mark(">x", false), Some((Mark::Quote, 1)));
    assert_eq!(mark("- x", false), Some((Mark::Item, 1)));
    assert_eq!(mark("123) x", false), Some((Mark::Item, 4)));
    assert_eq!(mark("[^ab]: x", true), Some((Mark::Note, 6)));
    assert_eq!(mark("[^ab]: x", false), None);
    assert_eq!(mark("x", true), None);
    assert_eq!(mark("", true), None);
}
