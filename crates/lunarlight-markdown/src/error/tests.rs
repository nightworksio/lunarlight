use super::*;

#[test]
fn each_kind_has_a_name_and_a_message() {
    let kinds = [
        (Kind::Syntax, "syntax", "the MDX is not whole"),
        (
            Kind::Crossing,
            "crossing",
            "a JSX element and a link's bracket may cross each other",
        ),
        (
            Kind::OpenBlock,
            "open_block",
            "a list item starts where a block of another list's item is still open",
        ),
        (
            Kind::LooseUnderline,
            "loose_underline",
            "a line that underlines nothing comes before text with an underline of its own",
        ),
        (
            Kind::UnendedTable,
            "unended_table",
            "a line that opens a container straight after a table may be read as its row",
        ),
        (
            Kind::UnclearTitle,
            "unclear_title",
            "whether a text after a link is its title or its label cannot be told here",
        ),
        (
            Kind::UnclearLink,
            "unclear_link",
            "whether an image's description holds a link that starts with an image cannot be told",
        ),
        (
            Kind::Unfinished,
            "unfinished",
            "the document begins a character reference or a CDATA section and does not finish it",
        ),
        (
            Kind::TooManyLines { limit: 9 },
            "too_many_lines",
            "the text has more lines than 9",
        ),
        (
            Kind::TooManyMarks,
            "too_many_marks",
            "a paragraph or a table has too many marks for its length",
        ),
        (
            Kind::FrontMatter,
            "front_matter",
            "the front matter is not written in its language",
        ),
        (
            Kind::NoField,
            "no_field",
            "the front matter has no field of that path",
        ),
        #[cfg(feature = "parse")]
        (
            Kind::Yaml(lunarlight_yaml::Kind::DuplicateKey),
            "duplicate_key",
            "a mapping has a key twice",
        ),
        (
            Kind::Unwritable,
            "unwritable",
            "the value cannot be written so that it reads back as itself",
        ),
        (
            Kind::TooLarge { limit: 3 },
            "too_large",
            "the text is longer than 3 bytes",
        ),
        (
            Kind::TooDeep { limit: 2 },
            "too_deep",
            "the text nests deeper than 2",
        ),
        (
            Kind::TooNarrow { limit: Some(7) },
            "too_narrow",
            "a piece that cannot be cut is longer than 7",
        ),
        (
            Kind::TooNarrow { limit: None },
            "too_narrow",
            "a piece that cannot be cut does not fit in one part",
        ),
    ];
    for (kind, name, message) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.to_string(), message);
    }
}

#[cfg(any(feature = "parse", feature = "html"))]
#[test]
fn an_error_says_its_line_and_where_it_is() {
    let text = "a\nb\r\nc\rd";
    let error = Error::new(Kind::Crossing, text, 7);
    assert_eq!(error.reason(), Kind::Crossing);
    assert_eq!(error.at(), 7);
    assert_eq!(error.line(), 4);
    assert_eq!(error.place(), Place::new(text, Ends::All, 7));
    assert_eq!(error.kind(), "crossing");
    assert_eq!(error.rule(), None);
    assert_eq!(
        error.to_string(),
        "line 4: a JSX element and a link's bracket may cross each other"
    );
    assert_eq!(Error::new(Kind::Syntax, "", 0).line(), 1);
    // The line end at `at` itself is on the line it ends, and `\r\n` is one.
    assert_eq!(Error::new(Kind::Syntax, text, 1).line(), 1);
    assert_eq!(Error::new(Kind::Syntax, text, 2).line(), 2);
    assert_eq!(Error::new(Kind::Syntax, text, 4).line(), 2);
    assert_eq!(Error::new(Kind::Syntax, text, 5).line(), 3);
    // Past the end, every line end counts.
    assert_eq!(Error::new(Kind::Syntax, text, 99).line(), 4);
}

#[cfg(feature = "parse")]
#[test]
fn the_parser_s_error_keeps_its_rule_and_its_place_and_not_its_sentence() {
    let text = "a\n<Secret>\n";
    let message =
        markdown::to_mdast(text, &markdown::ParseOptions::mdx()).expect_err("it is refused");
    let error = Error::parser(text, &message);
    assert_eq!(error.reason(), Kind::Syntax);
    assert_eq!(error.rule(), Some("end-tag-mismatch"));
    assert_eq!(error.at(), 11);
    assert_eq!(error.line(), 3);
    assert_eq!(
        error.to_string(),
        "line 3: the MDX is not whole (end-tag-mismatch)"
    );
    assert_eq!(
        lunarlight_said::Says::said(&error).json(),
        r#"{"id":"markdown.part.rule","arguments":{"what":{"id":"lines.on_line","arguments":{"line":3,"fault":{"id":"markdown.kind.syntax","arguments":{}}}},"rule":"end-tag-mismatch"}}"#
    );
    assert!(!format!("{error:?}").contains("Secret"));

    let point = markdown::message::Message {
        place: Some(Box::new(markdown::message::Place::Point(
            markdown::unist::Point::new(2, 1, 2),
        ))),
        reason: "Secret".to_owned(),
        rule_id: Box::new("a-rule".to_owned()),
        source: Box::new("a-parser".to_owned()),
    };
    let error = Error::parser(text, &point);
    assert_eq!(
        (error.at(), error.line(), error.rule()),
        (2, 2, Some("a-rule"))
    );
    // A message placed over a range is where the range starts.
    let range = markdown::message::Message {
        place: Some(Box::new(markdown::message::Place::Position(
            markdown::unist::Position::new(2, 2, 3, 3, 1, 11),
        ))),
        ..point.clone()
    };
    let error = Error::parser(text, &range);
    assert_eq!(
        (error.at(), error.line(), error.rule()),
        (3, 2, Some("a-rule"))
    );
    let nowhere = markdown::message::Message {
        place: None,
        ..point
    };
    assert_eq!(Error::parser(text, &nowhere).at(), 0);
}

#[cfg(any(feature = "parse", feature = "html"))]
#[test]
fn an_error_is_debugged_as_its_kind_its_byte_its_line_and_its_rule() {
    let error = Error::new(Kind::Crossing, "a\nb", 2);
    assert_eq!(
        format!("{error:?}"),
        "Error { kind: Crossing, at: 2, line: 2, rule: None }"
    );
}
