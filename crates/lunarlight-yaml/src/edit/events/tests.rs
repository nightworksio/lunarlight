use super::*;

/// The events of `text` from `from` up to `to`.
fn between(text: &str, from: usize, to: usize) -> Vec<Read<'_>> {
    events(text).into_iter().take(to).skip(from).collect()
}

#[test]
fn a_text_says_what_another_does_but_for_what_an_edit_writes() {
    let old = events("a: 1\nb: 2\n");
    let one = |text: &str, range: &Range<usize>, value| {
        but(&old, &events(text), range, |fresh| {
            holds(fresh, Scalar::Integer(value), Quoting::Core)
        })
    };
    // Of `a`'s value, the fifth event.
    assert!(one("a: 3\nb: 2\n", &(4..5), 3));
    assert!(!one("a: 3\nb: 2\n", &(4..5), 4), "what is written is asked");
    assert!(
        !one("a: 3\nb: 4\n", &(4..5), 3),
        "what comes after is asked"
    );
    assert!(
        !one("x: 3\nb: 2\n", &(4..5), 3),
        "what comes before is asked"
    );
    assert!(!one("a: 3\n", &(4..5), 3), "a text that says less");
    assert!(
        !one("a: 1\nb: 2\n", &(20..20), 1),
        "a range past the events"
    );
    // A text too short for what comes after the range.
    assert!(!but(&old, &events(""), &(4..5), |_| true));
    // One too short for what comes before it.
    assert!(!but(&old, &events("a: 1\n"), &(9..9), |_| true));
    // Nothing written in a range's place.
    assert!(but(&old, &events("a: 1\nb: 2\n"), &(4..4), |fresh| fresh
        .is_empty()));
}

#[test]
fn a_scalar_written_says_its_value_with_no_anchor_and_no_tag() {
    let value = |text| holds(&between(text, 4, 5), Scalar::Text("x"), Quoting::Core);
    assert!(value("a: x\n"));
    assert!(value("a: 'x'\n"));
    assert!(!value("a: y\n"));
    assert!(!value("a: &n x\n"));
    assert!(!value("a: !t x\n"));
    assert!(!value("a: [x]\n"));
    let two = between("[x, x]\n", 3, 5);
    assert!(!holds(&two, Scalar::Text("x"), Quoting::Core));
    assert!(!holds(&[], Scalar::Text("x"), Quoting::Core));
}

#[test]
fn keys_added_are_each_a_mapping_within_the_one_before() {
    let keys = |text, to, path: &[&str], value| {
        keyed(
            &between(text, 3, to),
            path,
            Scalar::Integer(value),
            Quoting::Core,
        )
    };
    assert!(keys("a: 1\n", 5, &["a"], 1));
    assert!(keys("'a': 1\n", 5, &["a"], 1), "however the key is written");
    assert!(!keys("x: 1\n", 5, &["a"], 1));
    assert!(!keys("a: 2\n", 5, &["a"], 1));
    assert!(!keys("a: &n 1\n", 5, &["a"], 1));
    assert!(!keys("&n a: 1\n", 5, &["a"], 1));
    assert!(!keys("a: 1\nb: 2\n", 6, &["a"], 1), "nothing more");
    assert!(!keys("a: 1\n", 4, &["a"], 1), "nothing less");
    let nested = "a:\n  b: 1\n";
    assert!(keys(nested, 8, &["a", "b"], 1));
    assert!(!keys(nested, 7, &["a", "b"], 1), "the mapping closes");
    assert!(!keys(nested, 8, &["a", "c"], 1));
    assert!(!keys(nested, 8, &["a"], 1));
    assert!(
        !keys("a: !m\n  b: 1\n", 8, &["a", "b"], 1),
        "a mapping without a tag"
    );
    assert!(
        !keys("a: &m\n  b: 1\n", 8, &["a", "b"], 1),
        "and without an anchor"
    );
    assert!(!keys("a: [b, 1]\n", 8, &["a", "b"], 1));
    let deeper = "a:\n  b:\n    c: 1\n";
    assert!(keys(deeper, 11, &["a", "b", "c"], 1));
    assert!(!keys(deeper, 10, &["a", "b", "c"], 1));
}
