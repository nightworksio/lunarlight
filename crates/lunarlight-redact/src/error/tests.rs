use super::*;

fn each() -> [RuleError; 3] {
    [
        RuleError::Marker {
            marker: "***".to_owned(),
        },
        RuleError::Pattern {
            name: "ours".to_owned(),
            reason: "unclosed group".to_owned(),
        },
        RuleError::Known,
    ]
}

#[test]
fn each_error_has_its_kind() {
    assert_eq!(
        each().map(|error| error.kind()),
        ["marker", "pattern", "known"]
    );
}

#[test]
fn each_error_says_what_was_wrong() {
    let [marker, pattern, known] = each().map(|error| error.to_string());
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
}
