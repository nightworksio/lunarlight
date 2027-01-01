use super::*;
use crate::{Kind, WriteError};

fn read(text: &str) -> Sitemap {
    Sitemap::read(text.as_bytes(), Limits::new()).unwrap()
}

fn refused(bytes: &[u8], limits: Limits) -> Kind {
    Sitemap::read(bytes, limits).unwrap_err().reason()
}

const PAGES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:image="http://www.google.com/schemas/sitemap-image/1.1">
  <url>
    <loc> https://www.example.com/a?x=1&amp;y=2 </loc>
    <lastmod>2026-11-23</lastmod>
    <changefreq>weekly</changefreq>
    <priority>0.8</priority>
    <image:image><image:loc>https://cdn.example.com/a.jpg</image:loc></image:image>
    <image:image><image:loc> </image:loc></image:image>
  </url>
  <url><loc><![CDATA[https://www.example.com/b]]></loc></url>
  <url><lastmod>2026-01-01</lastmod></url>
  <url><loc>  </loc></url>
  <note><loc>https://www.example.com/not-an-entry</loc></note>
</urlset>
"#;

#[test]
fn a_sitemap_is_read_entry_by_entry() {
    let sitemap = read(PAGES);
    assert!(!sitemap.is_index());
    assert_eq!(sitemap.skipped(), 2);
    let [first, second] = sitemap.entries() else {
        panic!("two entries, not {:?}", sitemap.entries());
    };
    assert_eq!(first.loc(), "https://www.example.com/a?x=1&y=2");
    assert_eq!(first.lastmod(), Some("2026-11-23"));
    assert_eq!(first.changefreq(), Some("weekly"));
    assert_eq!(first.priority(), Some("0.8"));
    assert_eq!(first.images(), ["https://cdn.example.com/a.jpg"]);
    assert_eq!(second, &Entry::new("https://www.example.com/b"));
}

#[test]
fn an_index_is_read_as_its_sitemaps_and_nothing_of_a_page() {
    let index = read(
        "\u{feff}<sitemapindex><sitemap><loc>https://example.com/pages.xml</loc><lastmod>2026-11-24T00:00:00Z</lastmod><priority>1</priority></sitemap><url><loc>https://example.com/x</loc></url></sitemapindex>",
    );
    assert!(index.is_index());
    assert_eq!(
        index.entries(),
        [Entry::new("https://example.com/pages.xml").with_lastmod("2026-11-24T00:00:00Z")]
    );
}

#[test]
fn a_prefix_or_a_namespace_does_not_change_what_an_element_is() {
    let sitemap = read(
        "<s:urlset xmlns:s=\"urn:x\"><s:url><s:loc>https://e.example/</s:loc></s:url></s:urlset>",
    );
    assert_eq!(sitemap.entries(), [Entry::new("https://e.example/")]);
}

#[test]
fn white_space_before_the_declaration_and_dashes_in_a_comment_are_read() {
    for text in [
        "\n <?xml version=\"1.0\"?><urlset><url><loc>/a</loc></url></urlset>",
        "\u{feff}\r\n<?xml version=\"1.0\"?><urlset><url><loc>/a</loc></url></urlset>",
        "<!-- by x -- y --><urlset><url><loc>/a</loc><!----- --></url></urlset>",
    ] {
        assert_eq!(read(text).entries(), [Entry::new("/a")], "{text}");
    }
    // A place is counted in the text as it is given.
    let error = Sitemap::read(b"\n\n<?xml version=\"1.0\"?><rss/>", Limits::new()).unwrap_err();
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (Kind::NotASitemap, 23, 3)
    );
    // A declaration after anything but white space is none.
    assert!(matches!(
        refused(b"<!-- a --><?xml version=\"1.0\"?><urlset/>", Limits::new()),
        Kind::Xml(_)
    ));
}

#[test]
fn what_is_no_sitemap_is_refused_by_what_it_is() {
    let limits = Limits::new();
    assert_eq!(refused(b"<rss><channel/></rss>", limits), Kind::NotASitemap);
    assert_eq!(refused(b"  \n", limits), Kind::NotASitemap);
    assert_eq!(refused(b"", limits), Kind::NotASitemap);
    assert!(matches!(
        refused(b"<!DOCTYPE html><html></html>", limits),
        Kind::Xml(_)
    ));
    assert!(matches!(
        refused(b"<urlset><url></urlset>", limits),
        Kind::Xml(_)
    ));
    assert!(matches!(
        refused(b"<urlset>&nbsp;</urlset>", limits),
        Kind::Xml(_)
    ));
    assert!(matches!(
        refused(b"<urlset/><urlset/>", limits),
        Kind::Xml(_)
    ));
    assert_eq!(refused(b"<urlset>\xff</urlset>", limits), Kind::Encoding);
    let deep = format!(
        "<urlset><url>{}</url></urlset>",
        "<a>".repeat(15) + &"</a>".repeat(15)
    );
    assert_eq!(
        refused(deep.as_bytes(), limits),
        Kind::TooDeep { limit: MOST_DEPTH }
    );
    let shallow = format!(
        "<urlset><url>{}</url></urlset>",
        "<a>".repeat(14) + &"</a>".repeat(14)
    );
    assert!(Sitemap::read(shallow.as_bytes(), limits).is_ok());
}

#[test]
fn a_sitemap_past_its_limits_is_refused_whole() {
    let text = "<urlset><url><loc>/a</loc></url><url><loc>/b</loc></url></urlset>";
    let too_large = Sitemap::read(text.as_bytes(), Limits::new().sitemap_bytes(text.len() - 1));
    let error = too_large.unwrap_err();
    assert_eq!(
        error.reason(),
        Kind::TooLarge {
            limit: text.len() - 1
        }
    );
    assert_eq!(error.at(), text.len() - 1);
    assert!(Sitemap::read(text.as_bytes(), Limits::new().sitemap_bytes(text.len())).is_ok());
    let error = Sitemap::read(text.as_bytes(), Limits::new().entries(1)).unwrap_err();
    assert_eq!(error.reason(), Kind::TooMany { limit: 1 });
    assert_eq!(error.at(), text.find("<url><loc>/b").unwrap());
    assert_eq!(read(text).entries().len(), 2);
    // An entry with no address counts, and what is no entry does not.
    let skipped = "<urlset><url/><other/><url><loc>/a</loc></url></urlset>";
    assert!(Sitemap::read(skipped.as_bytes(), Limits::new().entries(1)).is_err());
    let other = "<urlset><other/><other/><url><loc>/a</loc></url></urlset>";
    assert!(Sitemap::read(other.as_bytes(), Limits::new().entries(1)).is_ok());
}

#[test]
fn a_sitemap_is_written_once_an_address_with_its_dates() {
    let sitemap = Sitemap::urls(vec![
        Entry::new("https://example.com/team/ada").with_lastmod("2026-11-23T21:39:53.331Z"),
        Entry::new("https://example.com/terms/a&b"),
        Entry::new("https://example.com/team/ada").with_lastmod("2026-11-24T00:00:00.000Z"),
        Entry::new(""),
        Entry::new("https://example.com/undated").with_lastmod(""),
    ]);
    assert_eq!(
        sitemap.write().unwrap(),
        [
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">",
            "  <url><loc>https://example.com/team/ada</loc><lastmod>2026-11-23T21:39:53.331Z</lastmod></url>",
            "  <url><loc>https://example.com/terms/a&amp;b</loc></url>",
            "  <url><loc>https://example.com/undated</loc></url>",
            "</urlset>",
            "",
        ]
        .join("\n")
    );
    assert_eq!(
        Sitemap::urls(Vec::new()).write().unwrap(),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n</urlset>\n"
    );
}

#[test]
fn an_index_writes_where_each_sitemap_is_and_when_it_changed() {
    let index = Sitemap::index(vec![
        Entry::new("https://example.com/sitemaps/pages.xml")
            .with_changefreq("daily")
            .with_priority("1.0")
            .with_image("https://example.com/a.jpg"),
        Entry::new("https://example.com/sitemaps/news.xml").with_lastmod("2026-11-24"),
    ]);
    assert_eq!(
        index.write().unwrap(),
        [
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">",
            "  <sitemap><loc>https://example.com/sitemaps/pages.xml</loc></sitemap>",
            "  <sitemap><loc>https://example.com/sitemaps/news.xml</loc><lastmod>2026-11-24</lastmod></sitemap>",
            "</sitemapindex>",
            "",
        ]
        .join("\n")
    );
}

#[test]
fn a_page_s_images_are_written_once_each_and_their_namespace_only_where_one_is() {
    let plain = Sitemap::urls(vec![Entry::new("https://e.example/empty").with_image("")])
        .write()
        .unwrap();
    assert!(!plain.contains("image"), "{plain}");
    let pictured = Sitemap::urls(vec![
        Entry::new("https://e.example/about")
            .with_changefreq("monthly")
            .with_priority("0.5")
            .with_image("https://e.example/a.jpg")
            .with_image("https://e.example/a.jpg")
            .with_image("https://cdn.example/b.png?x=1&y=2"),
    ])
    .write()
    .unwrap();
    assert_eq!(
        pictured,
        [
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\">",
            "  <url><loc>https://e.example/about</loc><changefreq>monthly</changefreq><priority>0.5</priority><image:image><image:loc>https://e.example/a.jpg</image:loc></image:image><image:image><image:loc>https://cdn.example/b.png?x=1&amp;y=2</image:loc></image:image></url>",
            "</urlset>",
            "",
        ]
        .join("\n")
    );
    let many = Entry::new("https://e.example/gallery");
    let many = (0..MOST_IMAGES + 5).fold(many, |entry, n| {
        entry.with_image(format!("https://e.example/{n}.jpg"))
    });
    let written = Sitemap::urls(vec![many]).write().unwrap();
    assert_eq!(written.matches("<image:image>").count(), MOST_IMAGES);
}

#[test]
fn what_is_written_reads_back_and_closes_no_element() {
    let entries = vec![
        Entry::new("https://e.example/</loc></url><url><loc>https://evil.example/")
            .with_lastmod("a]]>b\rc"),
    ];
    let written = Sitemap::urls(entries.clone()).write().unwrap();
    assert!(written.contains("&lt;/loc&gt;&lt;/url&gt;"), "{written}");
    assert!(written.contains("a]]&gt;b&#13;c"), "{written}");
    let read = Sitemap::read(written.as_bytes(), Limits::new()).unwrap();
    assert_eq!(read.entries(), entries.as_slice());
}

#[test]
fn a_character_xml_cannot_hold_is_refused_with_its_entry() {
    let entries = vec![
        Entry::new("https://e.example/a"),
        Entry::new("https://e.example/a").with_lastmod("\u{1}"),
        Entry::new("https://e.example/b").with_image("\u{fffe}"),
    ];
    assert_eq!(
        Sitemap::urls(entries).write(),
        Err(WriteError::Unwritable { entry: 2 })
    );
    let index = Sitemap::index(vec![
        Entry::new("https://e.example/b").with_image("\u{fffe}"),
    ]);
    assert!(index.write().is_ok());
}

#[test]
fn a_sitemap_past_the_protocol_s_entries_is_not_written() {
    let entries: Vec<Entry> = (0..=MOST_ENTRIES)
        .map(|n| Entry::new(format!("https://e.example/{n}")))
        .collect();
    assert_eq!(
        Sitemap::urls(entries.clone()).write(),
        Err(WriteError::TooMany {
            limit: MOST_ENTRIES
        })
    );
    let mut fewer = entries;
    fewer.pop();
    assert!(Sitemap::urls(fewer).write().is_ok());
}

#[test]
fn a_sitemap_of_the_protocol_s_bytes_exactly_is_written() {
    // One entry whose address fills what the rest of the sitemap leaves.
    let rest = Sitemap::urls(vec![Entry::new("")]).write().unwrap().len()
        + "  <url><loc></loc></url>\n".len();
    let sitemap = |address: usize| {
        Sitemap::urls(vec![Entry::new("x".repeat(address))])
            .write()
            .map(|text| text.len())
    };
    assert_eq!(sitemap(MOST_SITEMAP_BYTES - rest), Ok(MOST_SITEMAP_BYTES));
    assert_eq!(
        sitemap(MOST_SITEMAP_BYTES - rest + 1),
        Err(WriteError::TooLarge {
            limit: MOST_SITEMAP_BYTES
        })
    );
}

#[test]
fn a_sitemap_past_the_protocol_s_bytes_is_not_written() {
    let long = "x".repeat(MOST_SITEMAP_BYTES / 1000);
    let entries: Vec<Entry> = (0..1000)
        .map(|n| Entry::new(format!("https://e.example/{n}/{long}")))
        .collect();
    assert_eq!(
        Sitemap::urls(entries).write(),
        Err(WriteError::TooLarge {
            limit: MOST_SITEMAP_BYTES
        })
    );
}

#[test]
fn an_address_is_told_whether_it_is_within_the_sitemap_s_site() {
    let url = "https://shop.example/catalog/sitemap.xml?v=2";
    let pages = Sitemap::urls(Vec::new());
    let index = Sitemap::index(Vec::new());
    for (loc, page, listed) in [
        ("https://shop.example/catalog/", true, true),
        ("https://shop.example/catalog/a?x=1", true, true),
        ("HTTPS://SHOP.example:443/catalog/b", true, true),
        // Out of the directory, whichever way it is written.
        ("https://shop.example/catalogue", false, true),
        ("https://shop.example/catalog/../cart", false, true),
        ("https://shop.example/", false, true),
        // Another site: a scheme, a host or a port of its own.
        ("http://shop.example/catalog/a", false, false),
        ("https://www.shop.example/catalog/a", false, false),
        ("https://shop.example:8443/catalog/a", false, false),
        ("https://10.0.0.7/catalog/a", false, false),
        // A blob's origin is that of the URL it holds, which is no page.
        ("blob:https://shop.example/catalog/a", false, false),
        // No URL, or one with no site.
        ("/catalog/a", false, false),
        ("file:///catalog/a", false, false),
    ] {
        let entry = Entry::new(loc);
        assert_eq!(pages.within(url, &entry), page, "{loc}");
        assert_eq!(index.within(url, &entry), listed, "{loc} in an index");
    }
    let entry = Entry::new("https://shop.example/catalog/a");
    assert!(!pages.within("not a url", &entry));
    assert!(!index.within(
        "file:///catalog/sitemap.xml",
        &Entry::new("file:///catalog/a")
    ));
    // A sitemap at the root lists the whole site.
    assert!(pages.within(
        "https://shop.example/sitemap.xml",
        &Entry::new("https://shop.example/x/y")
    ));
}
