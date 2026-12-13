use super::*;
use crate::{Limits, read as feed_of};

fn read(text: &str, options: &Options) -> Result<Feed, Error> {
    feed_of(text.as_bytes(), options)
}

fn shown(found: Option<&Text>) -> Option<(Markup, &str)> {
    found.map(|text| (text.markup(), text.as_str()))
}

#[test]
fn a_json_feed_s_items_take_their_fields() {
    let text = r#"{
      "version": "https://jsonfeed.org/version/1.1",
      "title": " My\n  notes ",
      "home_page_url": "https://notes.example/",
      "feed_url": "https://notes.example/feed.json",
      "items": [
        {
          "id": "1",
          "url": "/posts/1",
          "title": "Hello",
          "summary": "In short",
          "content_html": "<p>Hello, <em>world</em></p>",
          "content_text": "Hello, world",
          "date_published": "2026-10-30T12:00:00+01:00",
          "date_modified": "2026-10-31T12:00:00Z"
        },
        { "id": 2, "content_text": "Just text", "url": "javascript:alert(1)" },
        { "id": true, "title": 7, "date_published": "yesterday" },
        "not an item",
        { "id": "  " }
      ]
    }"#;
    let feed = read(text, &Options::new()).unwrap();
    assert_eq!(feed.format(), Format::Json);
    assert_eq!(shown(feed.title()), Some((Markup::Plain, "My notes")));
    assert_eq!(feed.link(), Some("https://notes.example/"));
    let [one, two, three, four] = feed.entries() else {
        panic!("four items: {:?}", feed.entries());
    };
    assert_eq!(one.id(), Some("1"));
    assert_eq!(one.link(), Some("https://notes.example/posts/1"));
    assert_eq!(shown(one.title()), Some((Markup::Plain, "Hello")));
    assert_eq!(shown(one.summary()), Some((Markup::Plain, "In short")));
    assert_eq!(
        shown(one.content()),
        Some((Markup::Html, "<p>Hello, <em>world</em></p>"))
    );
    assert_eq!(
        one.published().map(|time| time.to_string()).as_deref(),
        Some("2026-10-30T11:00:00Z")
    );
    assert_eq!(
        one.updated().map(|time| time.to_string()).as_deref(),
        Some("2026-10-31T12:00:00Z")
    );
    assert_eq!(two.id(), Some("2"));
    assert_eq!(two.link(), None);
    assert_eq!(shown(two.content()), Some((Markup::Plain, "Just text")));
    assert_eq!(*three, Entry::default());
    assert_eq!(*four, Entry::default());
}

#[test]
fn the_address_is_the_base_and_else_the_feed_s_own_url() {
    let text = r#"{"version": "https://jsonfeed.org/version/1", "feed_url": "https://own.example/feed.json",
      "home_page_url": "/", "items": [{"url": "a"}]}"#;
    let own = read(text, &Options::new()).unwrap();
    assert_eq!(own.link(), Some("https://own.example/"));
    assert_eq!(own.entries()[0].link(), Some("https://own.example/a"));
    let fetched = read(
        text,
        &Options::new().address("https://notes.example/x/feed"),
    )
    .unwrap();
    assert_eq!(
        fetched.entries()[0].link(),
        Some("https://notes.example/x/a")
    );
    let none = read(
        r#"{"version": "https://jsonfeed.org/version/1", "items": [{"url": "a"}]}"#,
        &Options::new(),
    )
    .unwrap();
    assert_eq!((none.link(), none.entries()[0].link()), (None, None));
}

#[test]
fn json_that_names_no_json_feed_is_no_feed() {
    for text in [
        "{}",
        " {\"version\": \"https://example.org/version/1\"}",
        r#"{"version": 1}"#,
    ] {
        let error = read(text, &Options::new()).unwrap_err();
        let at = text.find('{').unwrap();
        assert_eq!((error.reason(), error.at()), (Kind::NotAFeed, at), "{text}");
    }
    let feed = read(
        " {\"version\": \"https://jsonfeed.org/version/1\"} ",
        &Options::new(),
    )
    .unwrap();
    assert_eq!(feed.entries(), []);
    assert_eq!((feed.title(), feed.link()), (None, None));
}

#[test]
fn a_feed_without_items_or_with_items_of_another_kind_has_no_entries() {
    for items in ["", r#", "items": {"a": 1}"#, r#", "items": null"#] {
        let text = format!(r#"{{"version": "https://jsonfeed.org/version/1.1"{items}}}"#);
        let feed = read(&text, &Options::new()).unwrap();
        assert_eq!(feed.entries(), [], "{text}");
    }
}

#[test]
fn json_that_is_not_whole_is_refused_where_it_breaks() {
    let error = read(
        "{\"version\": \"https://jsonfeed.org/version/1\",\n}",
        &Options::new(),
    )
    .unwrap_err();
    assert_eq!(
        error.reason(),
        Kind::Json(lunarlight_json::Kind::Unexpected)
    );
    assert_eq!(error.line(), 2);
}

#[test]
fn a_json_feed_is_held_to_its_depth_and_its_count_of_entries() {
    let text = r#"{"version": "https://jsonfeed.org/version/1.1", "items": [{"id": "a", "tags": ["x"]}, 1, {"id": "b"}]}"#;
    let shallow = Options::new().limits(Limits::default().bytes(1024).depth(3));
    assert_eq!(
        read(text, &shallow).unwrap_err().reason(),
        Kind::TooDeep { limit: 3 }
    );
    let edge = Options::new().limits(Limits::default().bytes(1024).depth(4));
    assert!(read(text, &edge).is_ok());
    let one = read(text, &Options::new().entries(1)).unwrap_err();
    assert_eq!(
        (one.reason(), one.at()),
        (Kind::TooMany { limit: 1 }, text.rfind('{').unwrap())
    );
    assert_eq!(
        read(text, &Options::new().entries(2)).map(|feed| feed.entries().len()),
        Ok(2)
    );
}

#[test]
fn a_json_feed_s_next_page_is_its_next_url_made_whole() {
    let paged = r#"{"version": "https://jsonfeed.org/version/1.1", "next_url": "/feed.json?page=2", "items": []}"#;
    let options = Options::new().address("https://notes.example/feed.json");
    assert_eq!(
        read(paged, &options).unwrap().next(),
        Some("https://notes.example/feed.json?page=2")
    );
    let unpaged = r#"{"version": "https://jsonfeed.org/version/1.1", "next_url": 2, "items": []}"#;
    assert_eq!(read(unpaged, &options).unwrap().next(), None);
}
