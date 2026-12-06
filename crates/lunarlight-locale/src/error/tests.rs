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
        TagError::Unregistered {
            subtag: subtag.clone(),
        },
        TagError::Unspellable {
            part: subtag.clone(),
        },
        TagError::NoLikelySubtags { language: subtag },
    ];
    assert_eq!(
        each.map(|error| error.to_string()),
        [
            "the language tag is longer than 128 bytes",
            r#""a\n" cannot be where it is in a language tag"#,
            r#""a\n" is in the language tag twice"#,
            r#""a\n" is not in the registry of language subtags"#,
            r#""a\n" cannot be said both in a language tag and in that spelling"#,
            r#"no script or region is known to be likely for "a\n""#,
        ]
    );
}

#[test]
fn each_kind_is_named_in_snake_case() {
    let subtag = String::new();
    let each = [
        TagError::TooLong,
        TagError::Malformed {
            subtag: subtag.clone(),
        },
        TagError::Repeated {
            subtag: subtag.clone(),
        },
        TagError::Unregistered {
            subtag: subtag.clone(),
        },
        TagError::Unspellable {
            part: subtag.clone(),
        },
        TagError::NoLikelySubtags { language: subtag },
    ];
    assert_eq!(
        each.map(|error| error.kind()),
        [
            "too_long",
            "malformed",
            "repeated",
            "unregistered",
            "unspellable",
            "no_likely_subtags"
        ]
    );
}
