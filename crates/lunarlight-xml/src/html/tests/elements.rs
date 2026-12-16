use super::*;
use crate::{Node, Quote, Written, parse};

#[test]
fn a_void_element_ends_at_its_own_tag_with_a_slash_or_without() {
    assert_eq!(
        steps("<p>a<br>b<br/>c<img src=x.png>d</p>"),
        [
            "<<p>",
            "ta",
            "<<br>",
            ">@8",
            "tb",
            "<<br/>",
            ">@14",
            "tc",
            "<<img src=x.png>",
            ">@30",
            "td",
            "></p>",
            "eof"
        ]
    );
    for name in [
        "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source",
        "track", "wbr", "BR", "Img",
    ] {
        let text = format!("<div><{name}></div>");
        let tag = 5 + name.len() + 2;
        assert_eq!(
            steps(&text),
            [
                "<<div>",
                &format!("<<{name}>"),
                &format!(">@{tag}"),
                "></div>",
                "eof"
            ],
            "{name}"
        );
        let div = tree(&text);
        let void = div.children().next().expect("it holds the element");
        assert!(void.is_void(), "{name}");
        assert!(!void.is_self_closing(), "{name}");
        assert_eq!(void.end_tag(), None, "{name}");
        assert_eq!(void.inner(), tag..tag, "{name}");
        assert_eq!(&text[void.outer()], format!("<{name}>"), "{name}");
    }
    // An end tag of a void element closes nothing.
    assert_eq!(
        steps("<div></img></div>"),
        ["<<div>", "x</img>", "></div>", "eof"]
    );
}

#[test]
fn an_attribute_may_be_unquoted_or_have_no_value_and_may_be_written_twice() {
    let text = "<div align=center valign=\"top\" nowrap class='a b' data-x = 1 NOWRAP>";
    let element = tree(text);
    let read: Vec<(&str, Written, &str, &str, &str)> = element
        .attributes()
        .iter()
        .map(|attribute| {
            (
                attribute.name(),
                attribute.written(),
                &text[attribute.value_span()],
                attribute.value(),
                &text[attribute.outer()],
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                "align",
                Written::Unquoted,
                "center",
                "center",
                "align=center"
            ),
            (
                "valign",
                Written::Quoted(Quote::Double),
                "top",
                "top",
                "valign=\"top\""
            ),
            ("nowrap", Written::NameOnly, "", "", "nowrap"),
            (
                "class",
                Written::Quoted(Quote::Single),
                "a b",
                "a b",
                "class='a b'"
            ),
            ("data-x", Written::Unquoted, "1", "1", "data-x = 1"),
            ("NOWRAP", Written::NameOnly, "", "", "NOWRAP"),
        ]
    );
    let [align, _, nowrap, class, _, _] = element.attributes() else {
        panic!("six attributes")
    };
    assert_eq!(align.quote(), Quote::Double);
    assert_eq!(nowrap.quote(), Quote::Double);
    assert_eq!(nowrap.value_span(), 37..37);
    assert_eq!(class.quote(), Quote::Single);
    // The first of two is the one a browser reads, whatever the case.
    assert_eq!(element.attribute("NoWrap"), Some(nowrap));
    assert_eq!(element.value("CLASS"), Some("a b"));
    assert_eq!(element.value("id"), None);
}

#[test]
fn an_attribute_is_read_as_a_browser_reads_it() {
    let cases: [(&str, &[(&str, &str)]); 10] = [
        ("<a b='1'c=\"2\">", &[("b", "1"), ("c", "2")]),
        ("<a =x>", &[("=x", "")]),
        ("<a b=>", &[("b", "")]),
        ("<a/ b >", &[("b", "")]),
        ("<a b = \"1\" / >", &[("b", "1")]),
        ("<a title=Tom&amp;Jerry>", &[("title", "Tom&Jerry")]),
        ("<a b=x\"y<z>", &[("b", "x\"y<z")]),
        ("<a title=\"a>b\">", &[("title", "a>b")]),
        ("<a \"b\"=1 c<=2>", &[("\"b\"", "1"), ("c<", "2")]),
        (
            "<a href=\"?a=1&copy=2&copy;&copy 3\">",
            &[("href", "?a=1&copy=2\u{a9}\u{a9} 3")],
        ),
    ];
    for (text, expected) in cases {
        let element = tree(text);
        let read: Vec<(&str, &str)> = element
            .attributes()
            .iter()
            .map(|attribute| (attribute.name(), attribute.value()))
            .collect();
        assert_eq!(read, expected, "{text}");
    }
    let empty = tree("<a b=>");
    assert_eq!(empty.attributes()[0].written(), Written::Unquoted);
    assert_eq!(&"<a b=>"[empty.attributes()[0].outer()], "b=");
    // A line end in a value is kept, as HTML keeps it, and `\r\n` read as
    // `\n`.
    assert_eq!(tree("<a b='x\r\n\ty'>").value("b"), Some("x\n\ty"));
}

#[test]
fn names_are_compared_without_case_and_kept_as_written() {
    let text = "<DIV Class=x><P>a</p><o:p>b</o:p></Div>";
    assert_eq!(
        steps(text),
        [
            "<<DIV Class=x>",
            "<<P>",
            "ta",
            "></p>",
            "<<o:p>",
            "tb",
            "></o:p>",
            "></Div>",
            "eof"
        ]
    );
    let div = tree(text);
    assert!(div.is_html());
    assert_eq!(
        (div.name(), div.local(), div.prefix()),
        ("DIV", "DIV", None)
    );
    assert_eq!(div.value("class"), Some("x"));
    assert_eq!(div.attributes()[0].local(), "Class");
    assert_eq!(div.attributes()[0].prefix(), None);
    assert_eq!(div.child("p").map(Element::text), Some("a".to_owned()));
    // An HTML name has no prefix: `o:p` is not a `p`.
    assert_eq!(div.children_named("p").count(), 1);
    let outlook = div.child("O:P").expect("it holds an o:p");
    assert_eq!((outlook.local(), outlook.prefix()), ("o:p", None));
}

#[test]
fn a_document_type_and_comments_are_read_as_a_browser_reads_them() {
    assert_eq!(
        steps("<!DOCTYPE html>\n<!-- a -->\n<html></html>"),
        ["dhtml", "t\n", "! a ", "t\n", "<<html>", "></html>", "eof"]
    );
    for (text, said) in [
        ("<!doctype HTML>", "dHTML"),
        ("<!DOCTYPEhtml>", "dhtml"),
        ("<!DOCTYPE html", "dhtml"),
        ("<!---->", "!"),
        ("<!-->", "!"),
        ("<!--->", "!"),
        ("<!--a--!>", "!a"),
        ("<!--a--->", "!a-"),
        ("<!--a--!-->", "!a--!"),
        ("<!---a-->", "!-a"),
        ("<!--a", "!a"),
        ("<!--a-", "!a"),
        ("<!--a--", "!a"),
        ("<!--a--!", "!a"),
        ("<!--a-!", "!a-!"),
        ("<!--", "!"),
        ("<?php echo 1 ?>", "!?php echo 1 ?"),
        ("<?xml version=\"1.0\"?>", "!?xml version=\"1.0\"?"),
        ("<!x>", "!x"),
        ("</ x>", "! x"),
        ("</1>", "!1"),
        ("<![CDATA[x]]>", "![CDATA[x]]"),
        ("<!", "!"),
        ("<?", "!?"),
        ("<!x", "!x"),
    ] {
        assert_eq!(steps(text), [said, "eof"], "{text}");
    }
    let text = "<!-- [if mso]><table><![endif] -->";
    let events = events(text);
    let Event::Comment(comment) = &events[0] else {
        panic!("a comment")
    };
    assert_eq!(comment.inner(), 4..31);
    assert_eq!(comment.outer(), 0..34);
}

#[test]
fn a_less_than_sign_that_starts_no_markup_is_text() {
    for text in [
        "a < b",
        "a <1 c",
        "a<",
        "a</",
        "<",
        "</",
        "x <= y && y >= z",
        "<>",
    ] {
        assert_eq!(steps(text), [&format!("t{text}"), "eof"], "{text}");
    }
    assert_eq!(steps("</>"), ["x</>", "eof"]);
    assert_eq!(steps("a</>b"), ["ta", "x</>", "tb", "eof"]);
}

#[test]
fn references_are_read_as_html_names_them_and_their_bytes_kept() {
    let text = "<p>&nbsp;&copy;&amp;&lt; &notit; &notin; &copy 2024 &foo; & &#169;&#xA9;&#Xa9 \
                &#x; &#; &#0; &#128; &#129; &#xD800; &#1114112; &#99999999999; &NotEqualTilde;</p>";
    let events = events(text);
    let Event::Text(run) = &events[1] else {
        panic!("a text")
    };
    assert_eq!(
        run.as_str(),
        "\u{a0}\u{a9}&< \u{ac}it; \u{2209} \u{a9} 2024 &foo; & \u{a9}\u{a9}\u{a9} &#x; &#; \
         \u{fffd} \u{20ac} \u{81} \u{fffd} \u{fffd} \u{fffd} \u{2242}\u{338}"
    );
    assert_eq!(run.raw(), &text[3..text.len() - 4]);
    let text = "<p>&NotEqualTilde;&amp</p>";
    let Event::Text(run) = &super::events(text)[1] else {
        panic!("a text")
    };
    assert_eq!(
        run.chars().collect::<Vec<_>>(),
        [(3..18, '\u{2242}'), (18..18, '\u{338}'), (18..22, '&')]
    );
    // Text with nothing to read is borrowed as it is written.
    let Event::Text(plain) = &super::events("<p>plain</p>")[1] else {
        panic!("a text")
    };
    assert_eq!(plain.as_str(), "plain");
    assert_eq!(plain.chars().count(), 5);
}

#[test]
fn a_tag_that_belongs_nowhere_is_stray() {
    assert_eq!(
        steps("<div></span></div></div>"),
        ["<<div>", "x</span>", "></div>", "x</div>", "eof"]
    );
    assert_eq!(
        steps("<html><head></head><body><html><head><body></body></html>"),
        [
            "<<html>", "<<head>", "></head>", "<<body>", "x<html>", "x<head>", "x<body>",
            "></body>", "></html>", "eof"
        ]
    );
    assert_eq!(
        steps("<div></head></div>"),
        ["<<div>", "x</head>", "></div>", "eof"]
    );
    assert_eq!(
        steps("<div><head></div>"),
        ["<<div>", "x<head>", "></div>", "eof"]
    );
    assert_eq!(
        steps("<html><head>"),
        ["<<html>", "<<head>", ">@12", ">@12", "eof"]
    );
    let div = tree("<div>a</span>b</div>");
    // A stray tag is no node; its bytes stay within its element.
    assert_eq!(div.content().len(), 2);
    assert_eq!(div.inner(), 5..14);
}

#[test]
fn a_tree_has_the_ends_html_implies() {
    let text = "<ul><li>One<li>Two<br></ul>";
    let list = tree(text);
    let items: Vec<&Element<'_>> = list.children().collect();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].end_tag(), Some(11..11));
    assert_eq!(&text[items[0].outer()], "<li>One");
    assert_eq!(&text[items[1].inner()], "Two<br>");
    let br = items[1].child("br").expect("a br");
    assert_eq!(br.end_tag(), None);
    assert_eq!(list.end_tag(), Some(22..27));
    assert_eq!(list.text(), "OneTwo");
    assert!(matches!(items[1].content()[0], Node::Text(_)));
}

#[test]
fn a_whole_html_document_parses_into_its_root() {
    let text = "<!DOCTYPE html>\n<html><body><p>Hi</body></html>\n";
    let document = parse(text, options()).expect("it is read");
    let root = document.root();
    assert_eq!(root.name(), "html");
    assert_eq!(document.before().len(), 2);
    assert_eq!(document.after().len(), 1);
    let p = root.path(&["body", "p"]).expect("a p");
    assert_eq!(p.text(), "Hi");
    assert_eq!(p.end_tag(), Some(33..33));
    for (text, kind, at) in [
        ("", Kind::NoRoot, 0),
        ("<!-- x -->", Kind::NoRoot, 10),
        ("<p>a</p><p>b</p>", Kind::SecondRoot, 8),
    ] {
        let error = parse(text, options()).expect_err("it is refused");
        assert_eq!((error.reason(), error.at()), (kind, at), "{text}");
    }
}

#[test]
fn a_tag_the_text_ends_in_is_refused_and_nothing_else_is() {
    for (text, at) in [
        ("<p>a<b class=\"x", 4),
        ("<a", 0),
        ("</a", 0),
        ("\n</a b", 1),
        ("<a b", 0),
        ("<a b=", 0),
        ("<a b='x", 0),
        ("<a /", 0),
        ("<a b=c", 0),
        ("<a b ", 0),
    ] {
        let (kind, found, _) = refused(text, options());
        assert_eq!((kind, found), (Kind::Syntax, at), "{text:?}");
    }
    let mut reader = Reader::new("<p>a<b", options());
    assert!(matches!(reader.read(), Ok(Event::Start(_))));
    assert!(matches!(reader.read(), Ok(Event::Text(_))));
    let error = reader.read().expect_err("it is refused");
    assert_eq!(reader.read(), Err(error));
    // What XML refuses, HTML reads.
    for text in [
        "<a><b></a>",
        "\u{1}x",
        "&#0;",
        "a]]>b",
        "<a b=1 b=2>",
        "x<p>y",
    ] {
        assert!(events_within(text, options()).is_ok(), "{text:?}");
    }
}

#[test]
fn the_depth_and_the_text_are_held_to_the_options() {
    let shallow = Options::new(2).html();
    assert_eq!(
        refused("<div><div><div>", shallow),
        (Kind::TooDeep { limit: 2 }, 10, 1)
    );
    assert_eq!(
        refused("<div><div><br>", shallow),
        (Kind::TooDeep { limit: 2 }, 10, 1)
    );
    // An end HTML implies frees the depth it took.
    assert!(events_within("<p>a<p>b<p>c<p>d", Options::new(1).html()).is_ok());
    let short = Options::new(8).html().text(3);
    assert_eq!(
        refused("<p>abcd</p>", short),
        (Kind::TooLong { limit: 3 }, 3, 1)
    );
    assert_eq!(
        refused("<p>ab<b>c</b>de</p>", short),
        (Kind::TooLong { limit: 3 }, 13, 1)
    );
    assert_eq!(
        refused("<script>abcd</script>", short),
        (Kind::TooLong { limit: 3 }, 8, 1)
    );
    assert_eq!(
        refused("<svg><![CDATA[abcd]]></svg>", short),
        (Kind::TooLong { limit: 3 }, 5, 1)
    );
    for text in [
        "<p>ab<p>cd",
        "abcdef<p>abc</p>ghijkl",
        "<p>&amp;&amp;&amp;</p>",
    ] {
        assert!(events_within(text, short).is_ok(), "{text}");
    }
}

#[test]
fn past_the_depth_an_element_is_read_beside_the_deepest_when_it_is_flat() {
    let flat = Options::new(2).html().flat();
    // At the depth, an element holds what it holds; past it, it holds
    // nothing, and what it held follows it.
    assert_eq!(
        steps_within("<div><p>a<b>b<i>c</i></b>d</p>e", flat),
        [
            "<<div>", "<<p>", "ta", "<<b>", ">@12", "tb", "<<i>", ">@16", "tc", "x</i>", "x</b>",
            "td", "></p>", "te", ">@31", "eof"
        ]
    );
    // An end tag ends what it would were the elements beside never
    // opened: here the `b` at the depth.
    assert_eq!(
        steps_within("<p><b>a<b>b</b>c</b>", flat),
        [
            "<<p>", "<<b>", "ta", "<<b>", ">@10", "tb", "></b>", "tc", "x</b>", ">@20", "eof"
        ]
    );
    // A void element at the depth, as before.
    assert_eq!(
        steps_within("<div><div><br>", flat),
        ["<<div>", "<<div>", "<<br>", ">@14", ">@14", ">@14", "eof"]
    );
    // An element whose text is raw holds it, and its end tag is stray; a
    // `plaintext` holds the rest of the text.
    assert_eq!(
        steps_within("<p><b><script>x<b></script>y", flat),
        [
            "<<p>",
            "<<b>",
            "<<script>",
            "tx<b>",
            ">@18",
            "x</script>",
            "ty",
            ">@28",
            ">@28",
            "eof"
        ]
    );
    assert_eq!(
        steps_within("<p><b><title></title>", flat),
        [
            "<<p>",
            "<<b>",
            "<<title>",
            ">@13",
            "x</title>",
            ">@21",
            ">@21",
            "eof"
        ]
    );
    assert_eq!(
        steps_within("<div><b><plaintext></p>", flat),
        [
            "<<div>",
            "<<b>",
            "<<plaintext>",
            "t</p>",
            ">@23",
            ">@23",
            ">@23",
            "eof"
        ]
    );
    // Its text is held to the cap of the element it is beside.
    assert_eq!(
        refused("<p><b>ab<style>cd</style>", flat.text(3)),
        (Kind::TooLong { limit: 3 }, 15, 1)
    );
    // Nested past any count, it is read in a loop, not refused.
    let deep = "<div>".repeat(20_000) + "x";
    let events = events_within(&deep, Options::new(128).html().flat()).expect("it is read");
    // 128 open, the rest each a start and an end, the text, 128 ends and
    // the end of the text.
    assert_eq!(events.len(), 40_002);
    // Without `flat`, the depth refuses, and XML is refused whatever it says.
    assert_eq!(
        refused("<div><div><div>", Options::new(2).html()),
        (Kind::TooDeep { limit: 2 }, 10, 1)
    );
    let mut xml = Reader::new("<a><b><c/></b></a>", Options::new(2).flat());
    let refusal = (0..8)
        .find_map(|_| xml.read().err())
        .expect("XML is refused past the depth");
    assert_eq!(refusal.reason(), Kind::TooDeep { limit: 2 });
}

#[test]
fn a_byte_order_mark_is_passed_over_and_counted() {
    let text = "\u{feff}<p>&amp;</p>";
    assert_eq!(steps(text), ["<<p>", "t&", "></p>", "eof"]);
    let events = events(text);
    assert_eq!(events[2], Event::End(11..15));
}

#[test]
fn reading_on_after_the_end_gives_the_end() {
    let mut reader = Reader::new("<p>", options());
    let mut read = Vec::new();
    for _ in 0..4 {
        read.push(reader.read().expect("it is read"));
    }
    assert!(matches!(read[0], Event::Start(_)));
    assert_eq!(read[1..], [Event::End(3..3), Event::Eof, Event::Eof]);
    assert_eq!(reader.depth(), 0);
}
