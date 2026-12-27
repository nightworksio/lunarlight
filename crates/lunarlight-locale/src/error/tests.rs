use lunarlight_said::Says as _;

use super::*;

#[test]
fn each_error_says_what_was_wrong() {
    let subtag = "a\n".to_owned();
    let each = [
        TagError::TooLong,
        TagError::NotUtf8,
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
            "the language tag is not UTF-8",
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
        TagError::NotUtf8,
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
            "not_utf8",
            "malformed",
            "repeated",
            "unregistered",
            "unspellable",
            "no_likely_subtags"
        ]
    );
}

/// A part of a stranger's text is in the sentence, and in nothing that
/// leaves for whoever reads it in another language.
#[test]
fn what_a_tag_is_refused_for_is_kept_private() {
    let error = TagError::Malformed {
        subtag: "x_y".to_owned(),
    };
    assert_eq!(
        error.said().json(),
        r#"{"id":"locale.tag.malformed","arguments":{"subtag":null}}"#
    );
    assert_eq!(
        TagError::TooLong.said().json(),
        r#"{"id":"locale.tag.too_long","arguments":{"most":128}}"#
    );
}
