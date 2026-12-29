use super::*;

#[test]
fn each_kind_has_a_name_and_a_message() {
    let kinds = [
        (
            Kind::Syntax,
            "syntax",
            "the markup is not written as XML writes it",
        ),
        (Kind::Doctype, "doctype", "a document type is not read"),
        (
            Kind::Entity,
            "entity",
            "an entity is not one of the five XML defines",
        ),
        (
            Kind::Character,
            "character",
            "a character is one XML does not allow",
        ),
        (
            Kind::DuplicateAttribute,
            "duplicate_attribute",
            "an attribute is in its tag twice",
        ),
        (
            Kind::Mismatched,
            "mismatched",
            "an end tag does not close the element that is open",
        ),
        (
            Kind::Unclosed,
            "unclosed",
            "the text ends with an element open",
        ),
        (Kind::NoRoot, "no_root", "there is no element"),
        (
            Kind::SecondRoot,
            "second_root",
            "there is an element after the root element",
        ),
        (
            Kind::OutsideRoot,
            "outside_root",
            "there is text outside the root element",
        ),
        (
            Kind::TooDeep { limit: 128 },
            "too_deep",
            "elements are nested deeper than 128",
        ),
        (
            Kind::TooLong { limit: 4 },
            "too_long",
            "an element holds more than 4 bytes of text",
        ),
        (
            Kind::TooLong { limit: 1 },
            "too_long",
            "an element holds more than 1 byte of text",
        ),
        (
            Kind::TooMany { limit: 4 },
            "too_many",
            "a document holds more than 4 nodes",
        ),
        (
            Kind::TooMany { limit: 1 },
            "too_many",
            "a document holds more than 1 node",
        ),
    ];
    for (kind, name, message) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.to_string(), message);
        let id = format!("xml.kind.{name}");
        assert_eq!(lunarlight_said::Says::said(&kind).id(), id);
    }
}

#[test]
fn an_error_says_its_line_and_where_it_is() {
    let text = "<a>\n<b>\r\n&x;</b></a>";
    let error = Error::new(Kind::Entity, text, 9);
    assert_eq!(error.reason(), Kind::Entity);
    assert_eq!(error.kind(), "entity");
    assert_eq!(error.at(), 9);
    assert_eq!(error.line(), 3);
    assert_eq!(
        error.to_string(),
        "line 3: an entity is not one of the five XML defines"
    );
    assert_eq!(Error::new(Kind::NoRoot, "", 0).line(), 1);
    // The `\n` at `at` itself is on the line it ends.
    assert_eq!(Error::new(Kind::NoRoot, "a\nb", 1).line(), 1);
    assert_eq!(Error::new(Kind::NoRoot, "a\nb", 2).line(), 2);
}

#[test]
fn an_error_is_debugged_as_its_kind_its_byte_and_its_line() {
    let error = Error::new(Kind::NoRoot, "a\nb", 2);
    assert_eq!(
        format!("{error:?}"),
        "Error { kind: NoRoot, at: 2, line: 2 }"
    );
    assert_eq!(error.to_string(), "line 2: there is no element");
}
