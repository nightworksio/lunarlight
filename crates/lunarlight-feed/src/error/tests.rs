use super::*;

#[test]
fn each_kind_has_a_name_and_a_message() {
    let kinds = [
        (
            Kind::NotAFeed,
            "not_a_feed",
            "the text is no RSS, Atom or JSON Feed",
        ),
        (
            Kind::Encoding,
            "encoding",
            "the text is in no encoding a feed is read in",
        ),
        (
            Kind::Xml(lunarlight_xml::Kind::Mismatched),
            "xml",
            "the XML is not whole: an end tag does not close the element that is open",
        ),
        (
            Kind::Json(lunarlight_json::Kind::Trailing),
            "json",
            "the JSON is not whole: something follows the value",
        ),
        (
            Kind::TooLarge { limit: 9 },
            "too_large",
            "the text is longer than 9 bytes",
        ),
        (
            Kind::TooLarge { limit: 1 },
            "too_large",
            "the text is longer than 1 byte",
        ),
        (
            Kind::TooDeep { limit: 3 },
            "too_deep",
            "the text nests deeper than 3",
        ),
        (
            Kind::TooMany { limit: 100 },
            "too_many",
            "the feed holds more than 100 entries",
        ),
    ];
    for (kind, name, message) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(Reason::name(kind), name);
        assert_eq!(kind.to_string(), message);
        // What every reader refuses alike is said as said says it.
        let id = match name {
            "too_large" => "said.refused.text_too_long".to_owned(),
            "too_deep" => "said.refused.too_deep".to_owned(),
            _ => format!("feed.kind.{name}"),
        };
        assert_eq!(lunarlight_said::Says::said(&kind).id(), id);
    }
}

#[test]
fn an_error_says_where_and_never_what() {
    let text = "<rss>\n<channel>\n<item>secret</item>";
    let error = Error::new(Kind::TooMany { limit: 0 }, text, 16);
    assert_eq!(error.reason(), Kind::TooMany { limit: 0 });
    assert_eq!((error.at(), error.line()), (16, 3));
    assert_eq!(
        error.to_string(),
        "line 3: the feed holds more than 0 entries"
    );
    assert_eq!(
        format!("{error:?}"),
        "Error { kind: TooMany { limit: 0 }, at: 16, line: 3 }"
    );
    let source: &dyn std::error::Error = &error;
    assert!(source.source().is_none());
}

#[test]
fn a_reader_s_error_keeps_its_place_and_its_limit_becomes_this_crate_s() {
    let text = "<a>\n<b></c>";
    let xml = lunarlight_xml::parse(text, lunarlight_xml::Options::new(8)).unwrap_err();
    let error = from_xml(xml, text);
    assert_eq!(error.reason(), Kind::Xml(lunarlight_xml::Kind::Mismatched));
    assert_eq!((error.at(), error.line()), (xml.at(), 2));
    let deep = lunarlight_xml::parse(text, lunarlight_xml::Options::new(1)).unwrap_err();
    assert_eq!(from_xml(deep, text).reason(), Kind::TooDeep { limit: 1 });

    let text = "{\n\"a\": [1,]}";
    let options = lunarlight_json::Options::new();
    let json = lunarlight_json::parse(text, &options).unwrap_err();
    let error = from_json(json, text);
    assert_eq!(error.reason(), Kind::Json(json.reason()));
    assert_eq!((error.at(), error.line()), (json.at(), 2));
    let shallow = options.limits(lunarlight_json::Limits::default().bytes(1024).depth(1));
    let deep = lunarlight_json::parse(text, &shallow).unwrap_err();
    assert_eq!(from_json(deep, text).reason(), Kind::TooDeep { limit: 1 });
}
