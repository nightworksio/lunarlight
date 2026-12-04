use super::*;

#[test]
fn each_error_says_what_was_wrong() {
    let subtag = "a\n".to_owned();
    let each = [
        TagError::TooLong,
        TagError::Malformed {
            subtag: subtag.clone(),
        },
        TagError::Repeated {
            subtag: subtag.clone(),
        },
        TagError::Unregistered { subtag },
    ];
    assert_eq!(
        each.map(|error| error.to_string()),
        [
            "the language tag is longer than 128 bytes",
            r#""a\n" cannot be where it is in a language tag"#,
            r#""a\n" is in the language tag twice"#,
            r#""a\n" is not in the registry of language subtags"#,
        ]
    );
}
