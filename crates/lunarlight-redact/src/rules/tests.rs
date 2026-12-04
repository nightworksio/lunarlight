use super::*;
use crate::testing::known;

fn rules(values: &[&str], shapes: Vec<Shape>) -> Rules {
    Rules::new("[X]", &known(values), Keys::none(), shapes).unwrap()
}

fn redacted(rules: &Rules, text: &str) -> (String, Report) {
    let mut report = Report::default();
    let redacted = rules.redacted(text.as_bytes(), 0, &mut report).map_or_else(
        || text.to_owned(),
        |bytes| String::from_utf8(bytes).unwrap(),
    );
    (redacted, report)
}

fn shape(name: &str, pattern: &str) -> Shape {
    Shape::new(name, pattern).unwrap()
}

#[test]
fn a_marker_must_be_told_from_what_is_around_it() {
    for marker in ["", " ", "***", "a\nb", "a\rb", "xyx", "abcab"] {
        assert_eq!(
            Rules::new(marker, &[], Keys::none(), Vec::new()).unwrap_err(),
            RuleError::Marker {
                marker: marker.to_owned()
            }
        );
    }
    for marker in ["[REDACTED]", "(set, not shown)", "*", "aab"] {
        assert_eq!(
            Rules::new(marker, &[], Keys::none(), Vec::new())
                .unwrap()
                .marker(),
            marker
        );
    }
}

#[test]
fn values_that_overlap_become_one_marker_and_values_that_touch_two() {
    let rules = rules(&["abcd", "cdef", "gh"], Vec::new());
    assert_eq!(redacted(&rules, "-abcdef-").0, "-[X]-");
    assert_eq!(redacted(&rules, "-abcdefgh-").0, "-[X][X]-");
    assert_eq!(redacted(&rules, "-abcd-").0, "-[X]-");
}

#[test]
fn a_value_inside_a_longer_credential_does_not_hide_the_rest_of_it() {
    let rules = rules(&["mid"], vec![shape("long", "T[a-z]+")]);
    let (text, report) = redacted(&rules, "a Tabcmidxyz b mid");
    assert_eq!(text, "a [X] b [X]");
    assert_eq!(
        report.iter().collect::<Vec<_>>(),
        [("known", 1), ("shape:long", 1)]
    );
}

#[test]
fn one_marker_counts_for_the_rule_that_starts_first_and_then_the_first_rule() {
    let rules = rules(
        &["Tab"],
        vec![shape("one", "T[a-z]+"), shape("two", "T[a-z]+")],
    );
    let (_, report) = redacted(&rules, "Tabc Txyz");
    assert_eq!(
        report.iter().collect::<Vec<_>>(),
        [("known", 1), ("shape:one", 1)]
    );
}

#[test]
fn a_known_value_is_reported_by_its_name() {
    let rules = Rules::new(
        "[X]",
        &[Secret::named("SMTP", "abc")],
        Keys::none(),
        Vec::new(),
    )
    .unwrap();
    assert_eq!(redacted(&rules, "abc").1.count("known:SMTP"), 1);
    assert_eq!(
        format!("{rules:?}"),
        r#"Rules { marker: "[X]", rules: ["overlong", "", "known:SMTP"], .. }"#
    );
}

#[test]
fn a_marker_is_a_wall() {
    let rules = rules(&["X", "a[", "]b"], vec![shape("run", "r.+")]);
    for text in ["[X]", "a[X]b", "[X][X]"] {
        let (same, report) = redacted(&rules, text);
        assert_eq!(same, text);
        assert!(report.is_empty());
    }
    assert_eq!(redacted(&rules, "r12[X]34 r5").0, "[X][X]34 [X]");
    assert_eq!(redacted(&rules, "[X] X a[ [X]").0, "[X] [X] [X] [X]");
}

#[test]
fn a_shape_is_read_within_a_line() {
    let rules = rules(&[], vec![shape("any", "a[^b]*b")]);
    assert_eq!(redacted(&rules, "a1b\na2\nb\r\na3b").0, "[X]\na2\nb\r\n[X]");
    assert_eq!(redacted(&rules, "a\rb").0, "a\rb");
}

#[test]
fn what_a_marker_uncovers_is_removed_too() {
    // A line end where there was none: what the first pass removed made one.
    let rules = rules(&[], vec![shape("end", "[0-9]$")]);
    let (text, report) = redacted(&rules, "a123");
    assert_eq!(text, "a[X][X][X]");
    assert_eq!(report.count("shape:end"), 3);
}

#[test]
fn a_blank_value_is_not_looked_for() {
    let rules = rules(&["", " ", "\n"], Vec::new());
    assert_eq!(redacted(&rules, "a b\n").0, "a b\n");
    assert_eq!(rules.reach, 0);
}

#[test]
fn the_reach_is_the_longest_value_that_can_lie_across_a_cut() {
    assert_eq!(rules(&["abcd", "ab"], Vec::new()).reach, 7);
    let shapes = || vec![shape("a", "a")];
    assert_eq!(rules(&["abcd", "ab"], shapes()).reach, 0);
    assert_eq!(rules(&["abcdef", "a\nb"], shapes()).reach, 6);
}

#[test]
fn what_is_settled_is_what_is_out_of_reach() {
    assert_eq!(rules(&["abcd"], Vec::new()).settled(b"0123456789", 0), 3);
    assert_eq!(rules(&["abcd"], Vec::new()).settled(b"01", 0), 0);
    let shapes = || vec![shape("a", "a")];
    assert_eq!(rules(&[], shapes()).settled(b"one\ntwo\nthree", 0), 8);
    assert_eq!(rules(&[], shapes()).settled(b"one\r", 0), 4);
    assert_eq!(rules(&[], shapes()).settled(b"one", 0), 0);
    assert_eq!(rules(&["a\nb"], shapes()).settled(b"one\ntwo\n12345", 0), 4);
}

#[test]
fn lines_are_where_they_were() {
    assert_eq!(
        lines(b"ab\n\r\ncd").collect::<Vec<_>>(),
        [0..2, 3..3, 4..4, 5..7]
    );
}
