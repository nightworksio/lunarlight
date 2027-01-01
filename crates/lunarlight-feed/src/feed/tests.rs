use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn a_text_is_trimmed_and_a_plain_title_is_one_line() {
    let text = Text::of(Markup::Html, "  <p>a\n  b</p> ", false).unwrap();
    assert_eq!(
        (text.markup(), text.as_str()),
        (Markup::Html, "<p>a\n  b</p>")
    );
    let title = Text::of(Markup::Plain, " a\n\t b  c\u{a0}d ", true).unwrap();
    assert_eq!(title.as_str(), "a b c\u{a0}d");
    let plain = Text::of(Markup::Plain, " a\n b ", false).unwrap();
    assert_eq!(plain.as_str(), "a\n b");
    let html_title = Text::of(Markup::Html, " a\n b ", true).unwrap();
    assert_eq!(html_title.as_str(), "a\n b");
    assert_eq!(Text::of(Markup::Plain, " \n ", true), None);
    assert_eq!(Text::of(Markup::Xhtml, " \n ", false), None);
    let kept = Text::of(Markup::Html, "\u{a0}x\u{a0}", false).unwrap();
    assert_eq!(kept.as_str(), "\u{a0}x\u{a0}");
}

#[test]
fn each_format_and_markup_has_a_name() {
    let formats = [Format::Rss, Format::Rdf, Format::Atom, Format::Json].map(Format::name);
    assert_eq!(formats, ["rss", "rdf", "atom", "json"]);
    let markups = [Markup::Plain, Markup::Html, Markup::Xhtml].map(Markup::name);
    assert_eq!(markups, ["plain", "html", "xhtml"]);
}

#[test]
fn an_entry_falls_back_from_one_field_to_the_next() {
    let summary = Text::of(Markup::Plain, "short", false);
    let content = Text::of(Markup::Html, "<p>long</p>", false);
    let full = Entry {
        id: Some("1".to_owned()),
        link: Some("https://example.org/1".to_owned()),
        written_link: Some("/1".to_owned()),
        title: Text::of(Markup::Plain, "One", true),
        summary: summary.clone(),
        content: content.clone(),
        published: Some(at("2026-01-02T00:00:00Z")),
        updated: Some(at("2026-01-03T00:00:00Z")),
    };
    assert_eq!(full.id(), Some("1"));
    assert_eq!(full.link(), Some("https://example.org/1"));
    assert_eq!(full.written_link(), Some("/1"));
    assert_eq!(full.title().map(Text::as_str), Some("One"));
    assert_eq!(full.summary(), summary.as_ref());
    assert_eq!(full.content(), content.as_ref());
    assert_eq!(full.body(), content.as_ref());
    assert_eq!(full.identity(), Some("1"));
    assert_eq!(full.published(), Some(at("2026-01-02T00:00:00Z")));
    assert_eq!(full.updated(), Some(at("2026-01-03T00:00:00Z")));
    assert_eq!(full.time(), Some(at("2026-01-02T00:00:00Z")));

    let fewer = Entry {
        id: None,
        content: None,
        published: None,
        ..full.clone()
    };
    assert_eq!(fewer.body(), summary.as_ref());
    assert_eq!(fewer.identity(), Some("https://example.org/1"));
    assert_eq!(fewer.time(), Some(at("2026-01-03T00:00:00Z")));

    let bare = Entry::default();
    assert_eq!(
        (bare.body(), bare.identity(), bare.time(), bare.title()),
        (None, None, None, None)
    );
}

#[test]
fn a_feed_gives_its_parts() {
    let entry = Entry {
        id: Some("a".to_owned()),
        ..Entry::default()
    };
    let feed = Feed {
        format: Format::Atom,
        title: Text::of(Markup::Plain, "Notes", true),
        link: Some("https://example.org/".to_owned()),
        next: Some("https://example.org/?page=2".to_owned()),
        entries: vec![entry.clone()],
        unreadable: 0,
    };
    assert_eq!(feed.format(), Format::Atom);
    assert_eq!(feed.title().map(Text::as_str), Some("Notes"));
    assert_eq!(feed.link(), Some("https://example.org/"));
    assert_eq!(feed.next(), Some("https://example.org/?page=2"));
    assert_eq!(feed.entries(), std::slice::from_ref(&entry));
    assert_eq!(feed.into_entries(), [entry]);
}

#[test]
fn nothing_a_feed_says_is_printed() {
    let link = "https://example.org/private?token=hunter1";
    let entry = Entry {
        id: Some(link.to_owned()),
        link: Some(link.to_owned()),
        written_link: Some(link.to_owned()),
        title: Text::of(Markup::Plain, "hunter2", true),
        summary: Text::of(Markup::Html, "<p>hunter3</p>", false),
        content: None,
        published: Some(at("2026-01-02T00:00:00Z")),
        updated: None,
    };
    let feed = Feed {
        format: Format::Rss,
        title: Text::of(Markup::Plain, "hunter4", true),
        link: Some(link.to_owned()),
        next: Some(link.to_owned()),
        entries: vec![entry.clone(), Entry::default()],
        unreadable: 3,
    };
    let printers: [&dyn fmt::Debug; 3] = [&feed, &entry, &entry.summary];
    let printed = printers.map(|one| format!("{one:?}"));
    assert_eq!(
        printed,
        [
            "Feed { format: Rss, title: Some(Text { markup: Plain, bytes: 7 }), entries: 2, unreadable: 3, .. }",
            "Entry { title: Some(Text { markup: Plain, bytes: 7 }), \
             summary: Some(Text { markup: Html, bytes: 14 }), content: None, \
             published: Some(2026-01-02T00:00:00Z), updated: None, .. }",
            "Some(Text { markup: Html, bytes: 14 })",
        ]
    );
    for one in printers {
        for shown in [format!("{one:?}"), format!("{one:#?}")] {
            for secret in ["hunter", "token", "example"] {
                assert!(!shown.contains(secret), "{shown} shows {secret}");
            }
        }
    }
}
