use super::*;
use crate::testing::shown;
use crate::{Limits, Options, read as feed_of};

fn read(text: &str) -> Feed {
    feed_of(
        text.as_bytes(),
        &Options::new().address("https://notes.example/feed"),
    )
    .unwrap()
}

fn refused(text: &str, options: &Options) -> (Kind, usize) {
    let error = feed_of(text.as_bytes(), options).unwrap_err();
    (error.reason(), error.at())
}

fn rss(items: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"><channel><title>Notes</title>{items}</channel></rss>"
    )
}

fn atom(entries: &str) -> String {
    format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title type=\"html\">A &amp;amp; B</title>{entries}</feed>"
    )
}

#[test]
fn an_rss_item_takes_its_guid_link_title_description_and_date() {
    let feed = read(&rss("<link>https://notes.example/</link>\
         <item><guid isPermaLink=\"false\"> tag:notes,2026:1 </guid><title>One\n  two</title>\
           <link>/1</link><description>&lt;p&gt;Hi&lt;/p&gt;</description>\
           <pubDate>Sat, 31 Oct 2026 12:00:00 GMT</pubDate></item>"));
    assert_eq!(feed.format(), Format::Rss);
    assert_eq!(shown(feed.title()), Some((Markup::Plain, "Notes")));
    assert_eq!(feed.link(), Some("https://notes.example/"));
    let entry = &feed.entries()[0];
    assert_eq!(entry.id(), Some("tag:notes,2026:1"));
    assert_eq!(shown(entry.title()), Some((Markup::Plain, "One two")));
    assert_eq!(entry.link(), Some("https://notes.example/1"));
    assert_eq!(shown(entry.summary()), Some((Markup::Html, "<p>Hi</p>")));
    assert_eq!(entry.content(), None);
    assert_eq!(
        entry.published().map(|time| time.to_string()).as_deref(),
        Some("2026-10-31T12:00:00Z")
    );
    assert_eq!(entry.updated(), None);
}

#[test]
fn an_rss_item_s_full_text_is_its_content_encoded_kept_as_written() {
    let feed = read(&rss(
        "<item><guid>c</guid><title>T &#8211; x&nbsp;y &hellip;</title><description>short</description>\
         <content:encoded><![CDATA[<p>Full <a href=\"https://notes.example\">story</a></p>]]></content:encoded>\
         <media:encoded xmlns:media=\"http://search.yahoo.com/mrss/\">not this</media:encoded>\
         <media:title xmlns:media=\"http://search.yahoo.com/mrss/\">nor this</media:title></item>",
    ));
    let entry = &feed.entries()[0];
    assert_eq!(
        shown(entry.title()),
        Some((Markup::Plain, "T \u{2013} x\u{a0}y \u{2026}"))
    );
    assert_eq!(
        shown(entry.content()),
        Some((
            Markup::Html,
            "<p>Full <a href=\"https://notes.example\">story</a></p>"
        ))
    );
    assert_eq!(shown(entry.body()), shown(entry.content()));
    assert_eq!(shown(entry.summary()), Some((Markup::Html, "short")));
}

#[test]
fn an_rss_1_item_is_named_by_its_about_and_dated_by_dublin_core() {
    let feed = read(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns=\"http://purl.org/rss/1.0/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
           <channel rdf:about=\"https://news.example/\"><title>News</title><link>https://news.example/</link>\
             <items><rdf:Seq><rdf:li rdf:resource=\"https://news.example/2\"/></rdf:Seq></items></channel>\
           <item rdf:about=\"https://news.example/2\"><title>Released</title><link>https://news.example/moved</link>\
             <description>The &lt;b&gt;release&lt;/b&gt;</description><dc:date>2026-09-12</dc:date></item>\
           <item><title>No about</title><dc:date>not a date</dc:date><dc:date>2026-09-11T10:00:00+02:00</dc:date></item>\
         </rdf:RDF>",
    );
    assert_eq!(feed.format(), Format::Rdf);
    assert_eq!(shown(feed.title()), Some((Markup::Plain, "News")));
    assert_eq!(feed.link(), Some("https://news.example/"));
    let [first, second] = feed.entries() else {
        panic!("two items: {:?}", feed.entries());
    };
    assert_eq!(first.id(), Some("https://news.example/2"));
    assert_eq!(first.link(), Some("https://news.example/moved"));
    assert_eq!(
        shown(first.summary()),
        Some((Markup::Html, "The <b>release</b>"))
    );
    assert_eq!(
        first.published().map(|time| time.to_string()).as_deref(),
        Some("2026-09-12T00:00:00Z")
    );
    assert_eq!(second.id(), None);
    assert_eq!(
        second.published().map(|time| time.to_string()).as_deref(),
        Some("2026-09-11T08:00:00Z")
    );
}

#[test]
fn an_atom_entry_s_text_html_and_xhtml_each_read_as_declared() {
    let feed = read(&atom(
        "<entry><id>1</id><title type=\"html\">&lt;b&gt;Bold&lt;/b&gt; news</title><updated>2026-10-31T12:00:00Z</updated>\
           <link rel=\"self\" href=\"https://notes.example/self\"/><link href=\"https://notes.example/1\"/><link href=\"https://notes.example/other\"/>\
           <summary>not &lt;this&gt;</summary><content type=\"text\">1 &lt; 2 &amp; *star*</content></entry>\
         <entry><id>2</id><title>Two\n  lines</title><published>2026-10-30T12:00:00Z</published>\
           <content type=\"xhtml\">\r\n <div xmlns=\"http://www.w3.org/1999/xhtml\"><p>Hello\r\n<em>there</em>&amp;&nbsp;</p></div> <!-- c --></content></entry>\
         <entry><id>3</id><title type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\">A</div><div>B</div></title>\
           <link href=\"javascript:alert(1)\"/>\
           <summary type=\"html\">&lt;p&gt;Only &amp;mystery; a summary&lt;/p&gt;</summary></entry>",
    ));
    assert_eq!(feed.format(), Format::Atom);
    assert_eq!(shown(feed.title()), Some((Markup::Html, "A &amp; B")));
    let [one, two, three] = feed.entries() else {
        panic!("three entries: {:?}", feed.entries());
    };
    assert_eq!(shown(one.title()), Some((Markup::Html, "<b>Bold</b> news")));
    assert_eq!(one.link(), Some("https://notes.example/1"));
    assert_eq!(shown(one.summary()), Some((Markup::Plain, "not <this>")));
    assert_eq!(
        shown(one.content()),
        Some((Markup::Plain, "1 < 2 & *star*"))
    );
    assert_eq!(
        one.updated().map(|time| time.to_string()).as_deref(),
        Some("2026-10-31T12:00:00Z")
    );
    assert_eq!(one.published(), None);
    assert_eq!(shown(two.title()), Some((Markup::Plain, "Two lines")));
    assert_eq!(
        shown(two.content()),
        Some((Markup::Xhtml, "<p>Hello\n<em>there</em>&amp;&nbsp;</p>"))
    );
    assert_eq!(
        shown(three.title()),
        Some((
            Markup::Xhtml,
            "<div xmlns=\"http://www.w3.org/1999/xhtml\">A</div><div>B</div>"
        ))
    );
    assert_eq!(three.link(), None);
    assert_eq!(
        shown(three.body()),
        Some((Markup::Html, "<p>Only &mystery; a summary</p>"))
    );
}

#[test]
fn markup_written_as_elements_is_kept_in_html_and_read_as_text_in_plain() {
    let feed = read(&atom(
        "<subtitle>x &amp; y</subtitle><!-- a note --><entry><id>n</id><title>A &mystery; <b>B</b></title>\
         <summary type=\"html\"><p>raw <b>markup</b></p></summary>\
         <extra><id>ignored</id></extra></entry>",
    ));
    let entry = &feed.entries()[0];
    assert_eq!(shown(entry.title()), Some((Markup::Plain, "A &mystery; B")));
    assert_eq!(
        shown(entry.summary()),
        Some((Markup::Html, "<p>raw <b>markup</b></p>"))
    );
    assert_eq!(entry.id(), Some("n"));
}

#[test]
fn an_atom_content_that_is_no_text_is_left_out() {
    let feed = read(&atom(
        "<entry><content type=\"image/png\">iVBORw0KGgo=</content><summary type=\"text/markdown\"># Hi</summary></entry>\
         <entry><content src=\"https://notes.example/full\" type=\"text/html\"/><title type=\" HTML \">&lt;i&gt;x&lt;/i&gt;</title></entry>\
         <entry><content type=\"application/xhtml+xml\"><div><b>x</b></div></content><title type=\"text/html\">y</title>\
           <summary type=\"text/plain\">z</summary></entry>",
    ));
    let [one, two, three] = feed.entries() else {
        panic!("three entries: {:?}", feed.entries());
    };
    assert_eq!(one.content(), None);
    assert_eq!(shown(one.summary()), Some((Markup::Plain, "# Hi")));
    assert_eq!(two.content(), None);
    assert_eq!(shown(two.title()), Some((Markup::Html, "<i>x</i>")));
    assert_eq!(shown(three.content()), Some((Markup::Xhtml, "<b>x</b>")));
    assert_eq!(shown(three.title()), Some((Markup::Html, "y")));
    assert_eq!(shown(three.summary()), Some((Markup::Plain, "z")));
}

#[test]
fn of_a_field_written_twice_the_first_that_says_something_is_read() {
    let feed = read(&atom(
        "<link rel=\"alternate\" href=\"/home\"/><link href=\"/other\"/><title>Second</title>\
         <entry><id> </id><id>b</id><id>c</id><title/><title>T</title><title>U</title>\
           <published>no</published><published>2026-01-01T00:00:00Z</published><published>2026-02-01T00:00:00Z</published>\
           <updated>2026-01-02T00:00:00Z</updated><updated>2026-02-02T00:00:00Z</updated>\
           <summary>s</summary><summary>t</summary><content>c</content><content>d</content>\
           <link rel=\"replies\" href=\"/replies\"/><link rel=\"http://www.iana.org/assignments/relation/alternate\" href=\"/b\"/>\
           <link href=\"/c\"/></entry>",
    ));
    assert_eq!(shown(feed.title()), Some((Markup::Html, "A &amp; B")));
    assert_eq!(feed.link(), Some("https://notes.example/home"));
    let entry = &feed.entries()[0];
    assert_eq!(entry.id(), Some("b"));
    assert_eq!(shown(entry.title()), Some((Markup::Plain, "T")));
    assert_eq!(shown(entry.summary()), Some((Markup::Plain, "s")));
    assert_eq!(shown(entry.content()), Some((Markup::Plain, "c")));
    assert_eq!(entry.link(), Some("https://notes.example/b"));
    assert_eq!(
        entry.published().map(|time| time.to_string()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        entry.updated().map(|time| time.to_string()).as_deref(),
        Some("2026-01-02T00:00:00Z")
    );

    let rss = read(&rss("<link>/a</link><link>/b</link><title>Later</title>\
         <item><link> </link><link>/x</link><link>/y</link></item>"));
    assert_eq!(shown(rss.title()), Some((Markup::Plain, "Notes")));
    assert_eq!(rss.link(), Some("https://notes.example/a"));
    assert_eq!(rss.entries()[0].link(), Some("https://notes.example/x"));
}

#[test]
fn a_relative_link_is_read_against_its_xml_base_and_the_feed_s_address() {
    let text = "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"/blog/\">\
          <link href=\"./\"/>\
          <entry xml:base=\"2026/\"><link href=\"post\"/></entry>\
          <entry><link xml:base=\"https://elsewhere.example/x/\" href=\"y\"/></entry>\
          <entry><link href=\"#top\"/></entry>\
        </feed>";
    let options = Options::new().address("https://reader:pw@notes.example/feeds/atom?token=t");
    let feed = feed_of(text.as_bytes(), &options).unwrap();
    assert_eq!(feed.link(), Some("https://notes.example/blog/"));
    let links: Vec<Option<&str>> = feed.entries().iter().map(Entry::link).collect();
    assert_eq!(
        links,
        [
            Some("https://notes.example/blog/2026/post"),
            Some("https://elsewhere.example/x/y"),
            Some("https://notes.example/blog/#top"),
        ]
    );
}

#[test]
fn without_an_address_the_feed_s_own_word_is_the_base() {
    let atom = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><link href=\"/1\"/></entry>\
        <link rel=\"self\" href=\"https://own.example/feed\"/><link rel=\"self\" href=\"https://second.example/\"/></feed>";
    let feed = feed_of(atom.as_bytes(), &Options::new()).unwrap();
    assert_eq!(feed.entries()[0].link(), Some("https://own.example/1"));

    let rss = "<rss xmlns:atom=\"http://www.w3.org/2005/Atom\"><channel>\
        <atom:link rel=\"self\" href=\"https://own.example/rss\" type=\"application/rss+xml\"/>\
        <item><link>/2</link></item><item><atom:link href=\"/3\"/></item></channel></rss>";
    let feed = feed_of(rss.as_bytes(), &Options::new()).unwrap();
    let links: Vec<Option<&str>> = feed.entries().iter().map(Entry::link).collect();
    assert_eq!(
        links,
        [Some("https://own.example/2"), Some("https://own.example/3")]
    );

    let unrooted = "<rss><channel><link>/home</link><item><link>/2</link></item></channel></rss>";
    let feed = feed_of(unrooted.as_bytes(), &Options::new()).unwrap();
    assert_eq!((feed.link(), feed.entries()[0].link()), (None, None));
}

#[test]
fn only_the_fields_directly_in_a_part_are_its_own() {
    let feed = read(&atom(
        "<entry><source><id>copied</id><title>Their feed</title></source><id>mine</id></entry>\
         <id>the feed's</id><updated>2026-01-01T00:00:00Z</updated>\
         <other><entry><id>not an entry</id></entry></other>",
    ));
    let [entry] = feed.entries() else {
        panic!("one entry: {:?}", feed.entries());
    };
    assert_eq!(entry.id(), Some("mine"));
    assert_eq!(entry.title(), None);
}

#[test]
fn an_rss_item_may_stand_in_its_channel_or_beside_it() {
    let feed = read(
        "<rss><title>Not the channel's</title><channel><item><guid>a</guid></item><title>T</title></channel>\
           <item><guid>b</guid></item><entry><id>no</id></entry></rss>",
    );
    let ids: Vec<Option<&str>> = feed.entries().iter().map(Entry::id).collect();
    assert_eq!(ids, [Some("a"), Some("b")]);
    assert_eq!(shown(feed.title()), Some((Markup::Plain, "T")));

    let atom = read(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><channel><entry/></channel><item><id>no</id></item>\
           <entry xmlns=\"http://example.org/other\"><id>not Atom's</id></entry></feed>",
    );
    assert_eq!(atom.entries(), []);
}

#[test]
fn a_feed_s_vocabulary_is_known_by_its_namespace() {
    let prefixed = read(
        "<a:feed xmlns:a=\"http://www.w3.org/2005/Atom\"><a:title>P</a:title>\
           <a:entry><a:id>1</a:id><title>in no namespace</title><r:title xmlns:r=\"http://purl.org/rss/1.0/\">RSS 1.0's</r:title></a:entry></a:feed>",
    );
    assert_eq!(shown(prefixed.title()), Some((Markup::Plain, "P")));
    assert_eq!(prefixed.entries()[0].id(), Some("1"));
    assert_eq!(
        shown(prefixed.entries()[0].title()),
        Some((Markup::Plain, "in no namespace"))
    );

    let declared = read(
        "<rss xmlns=\"http://backend.userland.com/rss2\" xmlns:x=\"http://purl.org/dc/elements/1.1/\"><channel>\
           <item><x:date>2026-03-04</x:date><description xmlns=\"http://example.org/other\">no</description>\
           <rss:title xmlns:rss=\"http://purl.org/rss/1.0/\">Yes</rss:title></item></channel></rss>",
    );
    let entry = &declared.entries()[0];
    assert_eq!(
        entry.published().map(|time| time.to_string()).as_deref(),
        Some("2026-03-04T00:00:00Z")
    );
    assert_eq!(entry.summary(), None);
    assert_eq!(shown(entry.title()), Some((Markup::Plain, "Yes")));

    let rss_in_atom = read(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xmlns:r=\"http://purl.org/rss/1.0/\"><entry><r:title>no</r:title>\
           <dc:date>2026-03-05</dc:date><content:encoded>&lt;p&gt;x&lt;/p&gt;</content:encoded></entry></feed>",
    );
    let entry = &rss_in_atom.entries()[0];
    assert_eq!(entry.title(), None);
    assert_eq!(
        entry.published().map(|time| time.to_string()).as_deref(),
        Some("2026-03-05T00:00:00Z")
    );
    assert_eq!(shown(entry.content()), Some((Markup::Html, "<p>x</p>")));
}

#[test]
fn a_document_type_that_only_names_its_definition_is_passed_over() {
    let feed = read(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE rss PUBLIC \"-//Netscape Communications//DTD RSS 0.91//EN\" \"http://my.netscape.com/publish/formats/rss-0.91.dtd\">\n\
         <rss version=\"0.91\"><channel><item><title>Old</title></item></channel></rss>",
    );
    assert_eq!(
        shown(feed.entries()[0].title()),
        Some((Markup::Plain, "Old"))
    );
    assert_eq!(
        refused("<!DOCTYPE rss [<!ENTITY a \"b\">]><rss/>", &Options::new()),
        (Kind::Xml(lunarlight_xml::Kind::Doctype), 0)
    );
}

#[test]
fn what_is_not_a_feed_says_so() {
    for (text, at) in [
        ("<html><body/></html>", 0),
        ("<?xml version=\"1.0\"?>\n<!-- only -->", 35),
        ("<?xml version=\"1.0\"?><svg/>", 21),
    ] {
        assert_eq!(
            refused(text, &Options::new()),
            (Kind::NotAFeed, at),
            "{text}"
        );
    }
}

#[test]
fn xml_that_is_not_whole_is_refused_where_it_breaks() {
    assert_eq!(
        refused("<rss><channel></item></rss>", &Options::new()),
        (Kind::Xml(lunarlight_xml::Kind::Mismatched), 14)
    );
    assert_eq!(
        refused(
            "<rss><channel><item><title>a</item></channel></rss>",
            &Options::new()
        ),
        (Kind::Xml(lunarlight_xml::Kind::Mismatched), 28)
    );
    assert_eq!(
        refused("<?xml version=\"1.0\"?><<", &Options::new()).0,
        Kind::Xml(lunarlight_xml::Kind::Syntax)
    );
}

#[test]
fn a_feed_is_held_to_its_depth_around_its_entries_and_its_count_of_them() {
    let shallow = Options::new().limits(Limits::default().bytes(1024).depth(5));
    // What nests too deep around the entries is the feed's.
    let deep = rss("<image><a><b><c/></b></a></image>");
    assert_eq!(refused(&deep, &shallow).0, Kind::TooDeep { limit: 5 });
    let edge = rss("<item><description><p>x</p></description></item>");
    assert!(feed_of(edge.as_bytes(), &shallow).is_ok());

    let two = rss("<item><guid>a</guid></item><item><guid>b</guid></item>");
    let at = two.rfind("<item>").unwrap();
    assert_eq!(
        refused(&two, &Options::new().entries(1)),
        (Kind::TooMany { limit: 1 }, at)
    );
    assert_eq!(
        feed_of(two.as_bytes(), &Options::new().entries(2)).map(|feed| feed.entries().len()),
        Ok(2)
    );
    let channel_only = rss("");
    assert!(feed_of(channel_only.as_bytes(), &Options::new().entries(0)).is_ok());
}

#[test]
fn a_link_s_rel_is_read_by_its_short_name_or_its_address() {
    let cases = [
        (None, Rel::Alternate),
        (Some(" alternate "), Rel::Alternate),
        (
            Some("http://www.iana.org/assignments/relation/alternate"),
            Rel::Alternate,
        ),
        (Some(" self\n"), Rel::Own),
        (
            Some("http://www.iana.org/assignments/relation/self"),
            Rel::Own,
        ),
        (Some("enclosure"), Rel::Other),
        (Some("Self"), Rel::Own),
    ];
    for (written, rel_is) in cases {
        assert_eq!(rel(written), rel_is, "{written:?}");
    }
}

#[test]
fn xhtml_is_given_as_written_with_each_line_s_end_made_one() {
    let feed = read(&atom(
        "<entry><content type=\"xhtml\"><div>a\rb\r\nc\nd</div></content></entry>",
    ));
    assert_eq!(
        shown(feed.entries()[0].content()),
        Some((Markup::Xhtml, "a\nb\nc\nd"))
    );
}

#[test]
fn xhtml_held_in_no_div_is_given_whole() {
    let feed = read(&atom(
        "<entry><content type=\"xhtml\"> <p>a</p> </content></entry>",
    ));
    assert_eq!(
        shown(feed.entries()[0].content()),
        Some((Markup::Xhtml, "<p>a</p>"))
    );
}

#[test]
fn a_character_xml_does_not_allow_is_refused_however_it_is_written() {
    for reference in ["&#0;", "&#xD800;", "&#99999999;"] {
        let text = rss(&format!("<item><title>a{reference}b</title></item>"));
        let at = text.find(reference).unwrap();
        assert_eq!(
            refused(&text, &Options::new()),
            (Kind::Xml(lunarlight_xml::Kind::Character), at),
            "{reference}"
        );
    }
}

#[test]
fn a_paged_feed_s_next_page_is_its_link_that_is_next_made_whole() {
    let paged = read(&atom(
        "<link rel=\"next\" href=\"?page=2\"/><link rel=\"next\" href=\"/third\"/>\
         <entry><id>a</id><link rel=\"next\" href=\"/entry-next\"/></entry>",
    ));
    assert_eq!(paged.next(), Some("https://notes.example/feed?page=2"));
    assert_eq!(paged.entries()[0].link(), None);
    // An RSS feed names it in Atom's words, and by the address of the relation.
    let rss_paged = read(&rss(
        "<atom:link xmlns:atom=\"http://www.w3.org/2005/Atom\" \
         rel=\"http://www.iana.org/assignments/relation/next\" href=\"https://notes.example/2\"/>",
    ));
    assert_eq!(rss_paged.next(), Some("https://notes.example/2"));
    // One that is no web address, or written empty, is none.
    assert_eq!(
        read(&atom("<link rel=\"next\" href=\"javascript:x\"/>")).next(),
        None
    );
    assert_eq!(read(&atom("<link rel=\"next\"/>")).next(), None);
    assert_eq!(read(&atom("")).next(), None);
}

#[test]
fn an_entry_that_nests_too_deep_costs_no_other() {
    let shallow = Options::new().limits(Limits::default().bytes(1 << 20).depth(5));
    let far = format!("{}{}", "<i>".repeat(50_000), "</i>".repeat(50_000));
    let item = |id: &str, held: &str| {
        format!("<item xml:base=\"/{id}/\"><guid>{id}</guid><link>x</link>{held}</item>")
    };
    for deep in [
        // Refused within a field, in a part that is no field, and far down.
        "<description><p><b>x</b></p></description>",
        "<other><p><b/></p></other>",
        far.as_str(),
    ] {
        let text = rss(&[item("a", ""), item("b", deep), item("c", "")].concat());
        let options = shallow.clone().address("https://notes.example/");
        let feed = feed_of(text.as_bytes(), &options).unwrap();
        assert_eq!(feed.unreadable(), 1);
        // The bases of the entry passed over are left with it.
        let links: Vec<_> = feed.entries().iter().map(Entry::link).collect();
        assert_eq!(
            links,
            [
                Some("https://notes.example/a/x"),
                Some("https://notes.example/c/x")
            ]
        );
        assert_eq!(
            feed.title().map(Text::as_str),
            read(&text).title().map(Text::as_str)
        );
    }
    let atom = "<feed xmlns='http://www.w3.org/2005/Atom'><entry><id>a</id><content type='xhtml'><div><p><b/></p></div></content></entry><entry><id>b</id></entry><title>t</title></feed>";
    let feed = feed_of(atom.as_bytes(), &shallow).unwrap();
    assert_eq!((feed.entries().len(), feed.unreadable()), (1, 1));
    assert_eq!(feed.entries()[0].id(), Some("b"));
    assert_eq!(feed.title().map(Text::as_str), Some("t"));

    // It counts among the most entries, and has to be whole.
    assert_eq!(
        refused(atom, &shallow.clone().entries(1)).0,
        Kind::TooMany { limit: 1 }
    );
    let broken = atom.replace("</p>", "");
    assert_eq!(
        refused(&broken, &shallow).0,
        Kind::Xml(lunarlight_xml::Kind::Mismatched)
    );
    let broken = atom.replace("</id><content", "</id></x><content");
    assert_eq!(
        refused(&broken, &shallow).0,
        Kind::Xml(lunarlight_xml::Kind::Mismatched)
    );
}
