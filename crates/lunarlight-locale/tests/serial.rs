//! A tag written and read through serde, with the `serde` feature.

#![cfg(feature = "serde")]

#[cfg(test)]
mod serial {
    use std::collections::BTreeMap;

    use lunarlight_locale::{Tag, TagError};
    use serde_json::{Value, json};

    fn tag(text: &str) -> Tag {
        text.parse().unwrap()
    }

    #[test]
    fn a_tag_is_its_text() {
        let written = serde_json::to_string(&tag("ZH-hant-tw")).unwrap();
        assert_eq!(written, r#""zh-Hant-TW""#);
        let read: Tag = serde_json::from_str(r#""zh-HANT-tw""#).unwrap();
        assert_eq!(read, tag("zh-Hant-TW"));
        // From a value already read, whose text is owned, as from a text.
        let owned: Tag = serde_json::from_value(json!("nl-be")).unwrap();
        assert_eq!(owned, tag("nl-BE"));
    }

    #[test]
    fn a_tag_is_the_key_of_a_map() {
        let words = BTreeMap::from([(tag("nl-BE"), "dag"), (tag("de"), "Tag")]);
        let written = serde_json::to_string(&words).unwrap();
        assert_eq!(written, r#"{"de":"Tag","nl-BE":"dag"}"#);
        let read: BTreeMap<Tag, &str> = serde_json::from_str(&written).unwrap();
        assert_eq!(read, words);
    }

    #[test]
    fn a_refused_tag_says_why_and_on_which_line() {
        let key = "{\n  \"nl\": 1,\n  \"nl_BE\": 2\n}";
        let error = serde_json::from_str::<BTreeMap<Tag, u8>>(key).unwrap_err();
        assert_eq!((error.line(), error.is_data()), (3, true));
        let refused = r#""nl_BE" cannot be where it is in a language tag at line 3"#;
        assert!(error.to_string().starts_with(refused), "{error}");

        let item = "[\n  \"nl\",\n\n  \"de-1996-1996\"\n]";
        let error = serde_json::from_str::<Vec<Tag>>(item).unwrap_err();
        assert_eq!(error.line(), 4);
        let refused = r#""1996" is in the language tag twice at line 4"#;
        assert!(error.to_string().starts_with(refused), "{error}");
    }

    #[test]
    fn what_is_no_text_is_no_tag() {
        let error = serde_json::from_str::<Tag>("7").unwrap_err();
        let refused = "invalid type: integer `7`, expected a language tag, such as nl-BE";
        assert!(error.to_string().starts_with(refused), "{error}");
    }

    #[test]
    fn a_text_too_long_is_refused_as_every_reader_refuses_it() {
        let long = Value::from("a".repeat(Tag::MOST_BYTES + 1));
        let error = serde_json::from_value::<Tag>(long).unwrap_err();
        assert_eq!(error.to_string(), TagError::TooLong.to_string());
    }
}
