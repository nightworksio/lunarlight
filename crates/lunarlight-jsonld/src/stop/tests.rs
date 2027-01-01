use lunarlight_said::Says as _;

use super::*;

#[test]
fn each_kind_has_its_name_and_says_what_it_is() {
    assert_eq!(
        StopKind::ALL.map(StopKind::name),
        ["too_large", "too_deep", "syntax"]
    );
    for kind in StopKind::ALL {
        assert_eq!(Reason::name(kind), kind.name());
        assert_eq!(kind.said().id(), format!("jsonld.stop.{}", kind.name()));
    }
    assert_eq!(
        StopKind::TooLarge { limit: 10 }.to_string(),
        "the page is larger than 10 bytes"
    );
    assert_eq!(
        StopKind::TooLarge { limit: 1 }.to_string(),
        "the page is larger than 1 byte"
    );
    assert_eq!(
        StopKind::TooDeep { limit: 2 }.to_string(),
        "the page nests its elements deeper than 2"
    );
    assert_eq!(StopKind::Syntax.to_string(), "the page ends inside a tag");
    let limits = [
        StopKind::TooLarge { limit: 10 },
        StopKind::TooDeep { limit: 2 },
        StopKind::Syntax,
    ]
    .map(StopKind::limit);
    assert_eq!(limits, [Some(10), Some(2), None]);
}

#[test]
fn the_html_reader_s_refusal_is_where_the_page_stopped() {
    let html = "<div>\n<div><div>";
    let mut reader = lunarlight_xml::Reader::new(html, lunarlight_xml::Options::new(1).html());
    let error = loop {
        if let Err(error) = reader.read() {
            break error;
        }
    };
    let stop = from_html(error, html);
    assert_eq!(stop.reason(), StopKind::TooDeep { limit: 1 });
    assert_eq!((stop.kind(), stop.at(), stop.line()), ("too_deep", 6, 2));
    assert_eq!(
        stop.to_string(),
        "line 2: the page nests its elements deeper than 1"
    );
    let html = "<p>\n<a";
    let mut reader = lunarlight_xml::Reader::new(html, lunarlight_xml::Options::new(8).html());
    let error = loop {
        if let Err(error) = reader.read() {
            break error;
        }
    };
    let stop = from_html(error, html);
    assert_eq!((stop.kind(), stop.at(), stop.line()), ("syntax", 4, 2));
}
