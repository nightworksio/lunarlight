use super::*;

fn each() -> [RuleError; 5] {
    [
        RuleError::Marker {
            marker: "***".to_owned(),
        },
        RuleError::Pattern {
            name: "ours".to_owned(),
            reason: "unclosed group".to_owned(),
        },
        RuleError::Known,
        RuleError::Replacement,
        RuleError::MarkerKey,
    ]
}

#[test]
fn each_error_has_its_kind() {
    assert_eq!(
        each().map(|error| error.kind()),
        ["marker", "pattern", "known", "replacement", "marker_key"]
    );
}

#[test]
fn each_error_says_what_was_wrong() {
    let [marker, pattern, known, replacement, marker_key] = each().map(|error| error.to_string());
    assert!(
        marker.starts_with("\"***\" cannot stand in place of a credential"),
        "{marker}"
    );
    assert_eq!(
        pattern,
        "the pattern of the shape ours cannot be read: unclosed group"
    );
    assert!(
        known.starts_with("the known values are too many"),
        "{known}"
    );
    assert!(
        replacement.starts_with("a text that replaces a known value cannot stand in its place"),
        "{replacement}"
    );
    assert_eq!(
        marker_key,
        "the key markers are drawn with is shorter than 32 bytes"
    );
}

#[test]
fn a_value_that_is_too_large_has_its_kind_and_says_the_bound() {
    assert_eq!(TooMany.kind(), "too_many");
    assert_eq!(
        TooMany.to_string(),
        "the value holds more than 1000000 values, which is more than is read"
    );
}
