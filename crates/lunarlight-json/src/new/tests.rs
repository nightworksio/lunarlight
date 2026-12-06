use super::*;

#[test]
fn a_scalar_is_no_deeper_than_nothing() {
    for value in [
        New::Null,
        New::Bool(true),
        New::Number("1"),
        New::String("a"),
        New::from("a"),
        New::from(false),
    ] {
        assert_eq!(
            value.measure(),
            Measure {
                depth: 0,
                spelled: true
            }
        );
    }
    assert_eq!(New::from("a"), New::String("a"));
    assert_eq!(New::from(false), New::Bool(false));
}

#[test]
fn the_depth_is_that_of_the_deepest_branch() {
    let value = New::Object(vec![
        ("a", New::Array(vec![])),
        (
            "b",
            New::Array(vec![
                New::Null,
                New::Object(vec![("c", New::Array(vec![]))]),
            ]),
        ),
        ("d", New::Null),
    ]);
    assert_eq!(value.measure().depth, 4);
    assert_eq!(New::Array(vec![]).measure().depth, 1);
    assert_eq!(New::Object(vec![]).measure().depth, 1);
}

#[test]
fn a_value_that_nests_very_deep_is_measured_without_a_call_for_each_level() {
    let mut value = New::Null;
    for _ in 0..100_000 {
        value = New::Array(vec![value]);
    }
    assert_eq!(value.measure().depth, 100_000);
    // Let go of it a level at a time, as the caller who built it would.
    while let New::Array(mut items) = value {
        value = items.pop().unwrap_or(New::Null);
    }
}

#[test]
fn a_number_anywhere_in_it_must_be_spelled_as_json_spells_one() {
    for number in ["0", "-0", "12", "1.50", "6.02e23", "1E-7"] {
        assert!(New::Number(number).measure().spelled, "{number}");
    }
    for number in ["", "+1", "01", "1.", ".5", "1e", "NaN", "1 "] {
        assert!(!New::Number(number).measure().spelled, "{number}");
    }
    let value = New::Object(vec![
        ("a", New::Number("1")),
        ("b", New::Array(vec![New::Number("2"), New::Number("x")])),
    ]);
    assert!(!value.measure().spelled);
}
