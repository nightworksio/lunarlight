use super::*;
use crate::{Attribute, Doctype, Entities, Event, Kind, Node, Quote, Reader};

fn read(text: &str) -> Document<'_> {
    parse(text, Options::new(128)).expect("it is XML")
}

#[test]
fn a_document_is_its_root_and_what_stands_around_it() {
    let text = "\u{feff}<?xml version=\"1.0\"?>\n<!-- a -->\n<a x='1 &amp; 2' y = \"&#65;\">\
                t<b/><![CDATA[<c>]]><?p?><!--d--></a>\n<!--e-->";
    let document = read(text);
    let root = document.root();
    assert_eq!(root.local(), "a");
    assert_eq!(root.value("x"), Some("1 & 2"));
    assert_eq!(root.value("y"), Some("A"));
    assert_eq!(root.value("z"), None);
    let b = root.child("b").expect("it has a `b`");
    assert_eq!(&text[b.outer()], "<b/>");
    assert_eq!(b.inner(), b.outer().end..b.outer().end);
    assert_eq!(root.child("c"), None);
    let kinds: Vec<&str> = root
        .content()
        .iter()
        .map(|node| match node {
            Node::Element(_) => "element",
            Node::Text(_) => "text",
            Node::CData(_) => "cdata",
            Node::Comment(_) => "comment",
            Node::Instruction(_) => "instruction",
            Node::Doctype(_) => "doctype",
        })
        .collect();
    assert_eq!(
        kinds,
        ["text", "element", "cdata", "instruction", "comment"]
    );
    assert_eq!(root.text(), "t<c>");
    let before: Vec<&str> = document
        .before()
        .iter()
        .map(|node| &text[node.outer()])
        .collect();
    assert_eq!(
        before,
        ["<?xml version=\"1.0\"?>", "\n", "<!-- a -->", "\n"]
    );
    let after: Vec<&str> = document
        .after()
        .iter()
        .map(|node| &text[node.outer()])
        .collect();
    assert_eq!(after, ["\n", "<!--e-->"]);
    assert_eq!(document.clone().into_root(), *root);
}

#[test]
fn an_element_knows_where_each_of_its_parts_is() {
    let text = "<?xml version=\"1.0\"?>\n<!-- a -->\n<a b='1 &amp; 2'>x &lt; <c/><d>y</d><![CDATA[<z>]]></a>\n";
    let root = read(text).into_root();
    assert_eq!(&text[root.outer()], &text[33..text.len() - 1]);
    assert_eq!(&text[root.start_tag()], "<a b='1 &amp; 2'>");
    assert_eq!(root.end_tag().map(|end| &text[end]), Some("</a>"));
    assert_eq!(&text[root.name_span()], "a");
    assert_eq!(&text[root.inner()], "x &lt; <c/><d>y</d><![CDATA[<z>]]>");
    let children: Vec<&str> = root.children().map(Element::name).collect();
    assert_eq!(children, ["c", "d"]);
    let Node::Text(first) = &root.content()[0] else {
        panic!("a text")
    };
    assert_eq!(first.as_str(), "x < ");
    let Node::CData(last) = &root.content()[3] else {
        panic!("a CDATA section")
    };
    assert_eq!(last.raw(), "<z>");
    assert_eq!(root.text(), "x < y<z>");
    assert!(!root.is_self_closing());
}

#[test]
fn a_prefix_is_not_part_of_the_local_name() {
    let text = "<x:a xmlns:x='u'><x:b></x:b><b/><x:b/></x:a>";
    let root = read(text).into_root();
    assert_eq!(
        (root.name(), root.local(), root.prefix()),
        ("x:a", "a", Some("x"))
    );
    // Read as XML, its names are compared as written.
    assert!(!root.is_html());
    assert_eq!(root.child("b").map(Element::local), Some("b"));
    assert_eq!(root.children_named("b").count(), 3);
    assert_eq!(root.child("x:b"), None);
    assert_eq!(
        root.attribute("xmlns:x").map(Attribute::quote),
        Some(Quote::Single)
    );
}

#[test]
fn text_is_read_as_xml_reads_it() {
    let text = "<a>&lt;&gt;&amp;&quot;&apos;&#x263A;\r\n\r&#9;<![CDATA[1\r\n2]]></a>";
    let root = read(text).into_root();
    assert_eq!(root.text(), "<>&\"'\u{263a}\n\n\t1\n2");
    let read = root
        .content()
        .iter()
        .flat_map(|node| match node {
            Node::Text(said) | Node::CData(said) => said.chars().take(16).collect(),
            _ => Vec::new(),
        })
        .map(|(at, char)| format!("{}={char}|", &text[at]))
        .collect::<Vec<_>>()
        .concat();
    assert_eq!(
        read,
        "&lt;=<|&gt;=>|&amp;=&|&quot;=\"|&apos;='|&#x263A;=\u{263a}|\r\n=\n|\r=\n|&#9;=\t|1=1|\r\n=\n|2=2|"
    );
}

#[test]
fn line_ends_are_read_as_xml_reads_them() {
    let root = read("<a>1\r\n2\r3<!-- x --><?p?></a>").into_root();
    assert_eq!(root.text(), "1\n2\n3");
    assert!(matches!(root.content()[1], Node::Comment(_)));
}

#[test]
fn an_element_is_found_by_its_path() {
    let root = read(
        "<Ntry><Amt Ccy=\"EUR\">1</Amt><Dt> <Dt>a</Dt> </Dt><Dt><Dt>b</Dt></Dt><E> </E></Ntry>",
    )
    .into_root();
    assert_eq!(root.children().count(), 4);
    assert_eq!(
        root.child("Amt").map(Element::own_text).as_deref(),
        Some("1")
    );
    assert_eq!(
        root.child("Amt").and_then(|amount| amount.value("Ccy")),
        Some("EUR")
    );
    assert_eq!(root.child("Nope"), None);
    assert_eq!(
        root.path(&["Dt", "Dt"]).map(Element::own_text).as_deref(),
        Some("a")
    );
    assert_eq!(root.path(&[]).map(Element::name), Some("Ntry"));
    assert_eq!(root.path(&["Dt", "Nope"]), None);
    let days: Vec<String> = root
        .children_named("Dt")
        .filter_map(|day| day.path(&["Dt"]))
        .map(Element::own_text)
        .collect();
    assert_eq!(days, ["a", "b"]);
    assert_eq!(
        root.path(&["Dt"]).map(Element::own_text).as_deref(),
        Some("  ")
    );
    assert_eq!(
        root.path(&["Dt"]).map(Element::text).as_deref(),
        Some(" a ")
    );
}

#[test]
fn a_deep_tree_is_walked_without_calling_itself() {
    let depth = 100_000;
    let text = format!("{}x{}", "<a>".repeat(depth), "</a>".repeat(depth));
    let document = parse(&text, Options::new(depth)).expect("it is XML");
    assert_eq!(document.root().text(), "x");
    // Letting the tree go calls itself once for each element, which is why
    // the depth is the caller's to bound.
    std::mem::forget(document);
}

#[test]
fn every_part_has_its_bytes() {
    let text = "<!DOCTYPE r><r><!--c--><?p q?><![CDATA[d]]>e</r>";
    let document = parse(text, Options::new(8).doctype(Doctype::Named)).expect("it is XML");
    let outers: Vec<&str> = document
        .before()
        .iter()
        .chain(document.root().content())
        .map(|node| &text[node.outer()])
        .collect();
    assert_eq!(
        outers,
        ["<!DOCTYPE r>", "<!--c-->", "<?p q?>", "<![CDATA[d]]>", "e"]
    );
    let Node::Comment(comment) = &document.root().content()[0] else {
        panic!("a comment")
    };
    assert_eq!((&text[comment.inner()], comment.as_str()), ("c", "c"));
    let Node::Instruction(instruction) = &document.root().content()[1] else {
        panic!("an instruction")
    };
    assert_eq!(&text[instruction.inner()], "p q");
    let Node::Doctype(doctype) = &document.before()[0] else {
        panic!("a document type")
    };
    assert_eq!(&text[doctype.inner()], "r");
    let element = Node::Element(document.root().clone());
    assert_eq!(element.outer(), 12..text.len());
}

#[test]
fn what_is_no_xml_is_an_error_with_its_line() {
    let cases = [
        ("", Kind::NoRoot, 1),
        ("<!DOCTYPE a []><a/>", Kind::Doctype, 1),
        ("<a>&nbsp;</a>", Kind::Entity, 1),
        ("<a>&#0;</a>", Kind::Character, 1),
        ("<a x='&foo;'/>", Kind::Entity, 1),
        ("<a/>\n<b/>", Kind::SecondRoot, 2),
        ("<a>\n<b>", Kind::Unclosed, 2),
        ("<a></a>\n<!-- x", Kind::Syntax, 2),
    ];
    for (text, kind, line) in cases {
        let error = parse(text, Options::new(128)).expect_err(text);
        assert_eq!((error.reason(), error.line()), (kind, line), "{text:?}");
    }
}

/// A feed written carelessly, with HTML's names in it where XML has none.
const CARELESS: &str = "<item title='A &mdash; B'>\n\
                        <p>x&nbsp;&hellip; &amp;bank; &bank;<b/>&copy;&Bogus;</p></item>";

#[test]
fn entities_xml_does_not_define_are_refused_unless_the_caller_says_otherwise() {
    let error = parse(CARELESS, Options::new(8)).expect_err("it names an entity");
    assert_eq!((error.reason(), error.at()), (Kind::Entity, 15));
    let refused = Options::new(8).entities(Entities::Refused);
    assert_eq!(refused, Options::new(8));
    assert_ne!(refused.entities(Entities::Kept), refused);

    let kept = parse(CARELESS, Options::new(8).entities(Entities::Kept)).unwrap();
    let item = kept.root();
    assert_eq!(item.value("title"), Some("A &mdash; B"));
    let p = item.child("p").unwrap();
    assert_eq!(p.text(), "x&nbsp;&hellip; &bank; &bank;&copy;&Bogus;");
    assert_eq!(
        &CARELESS[p.inner()],
        "x&nbsp;&hellip; &amp;bank; &bank;<b/>&copy;&Bogus;"
    );
}

#[cfg(feature = "html")]
#[test]
fn entities_html_names_say_what_they_say_there() {
    let html = parse(CARELESS, Options::new(8).entities(Entities::Html)).unwrap();
    let item = html.root();
    assert_eq!(item.value("title"), Some("A \u{2014} B"));
    let p = item.child("p").unwrap();
    assert_eq!(p.text(), "x\u{a0}\u{2026} &bank; &bank;\u{a9}&Bogus;");
    let Some(Node::Text(text)) = p.content().first() else {
        panic!("text")
    };
    let read: Vec<_> = text
        .chars()
        .map(|(at, char)| (&CARELESS[at], char))
        .collect();
    assert_eq!(
        read[..3],
        [("x", 'x'), ("&nbsp;", '\u{a0}'), ("&hellip;", '\u{2026}')]
    );
}

/// HTML reads every reference by its own rules, which the option for XML
/// does not change.
#[cfg(feature = "html")]
#[test]
fn entities_change_nothing_in_html() {
    let text = "<p title='&notit;'>&notit; &bogus;</p>";
    for entities in [Entities::Refused, Entities::Kept, Entities::Html] {
        let document = parse(text, Options::new(8).html().entities(entities)).unwrap();
        let p = document.root();
        assert_eq!(p.value("title"), Some("&notit;"), "{entities:?}");
        assert_eq!(p.text(), "\u{ac}it; &bogus;", "{entities:?}");
    }
}

#[test]
fn nothing_a_document_holds_is_printed_by_debug() {
    let text = "<?xml version=\"1.0\"?>\n<!-- <ApiKey>hunter1</ApiKey> -->\n\
                <Settings token=\"hunter2\"><ApiKey>hunter3</ApiKey>\
                <![CDATA[hunter4]]><?hunter5 x?></Settings>";
    let document = read(text);
    let root = document.root();
    let key = root.child("ApiKey").expect("a key");
    let Some(Node::Text(said)) = key.content().first() else {
        panic!("its text");
    };
    let mut reader = Reader::new(text, Options::new(128));
    let mut events = Vec::new();
    while let Ok(event) = reader.read() {
        if event == Event::Eof {
            break;
        }
        events.push(event);
    }
    let attribute = root.attribute("token").expect("a token");
    let chars = said.chars();
    let (before, content) = (document.before(), root.content());
    let mut printers: Vec<&dyn std::fmt::Debug> = vec![
        &document, root, attribute, key, said, &chars, &reader, &before, &content,
    ];
    printers.extend(events.iter().map(|event| event as &dyn std::fmt::Debug));
    let printed: Vec<String> = printers.iter().map(|one| format!("{one:?}")).collect();
    assert_eq!(
        printed,
        [
            "Document { root: Element { outer: 56..149, attributes: 1, content: 3 }, before: 4, after: 0 }",
            "Element { outer: 56..149, attributes: 1, content: 3 }",
            "Attribute { outer: 66..81 }",
            "Element { outer: 82..106, attributes: 0, content: 1 }",
            "Text { outer: 90..97 }",
            "Chars { inner: 90..97, .. }",
            "Reader { depth: 0, failed: None, .. }",
            "[Instruction(Markup { outer: 0..21 }), Text(Text { outer: 21..22 }), Comment(Markup { outer: 22..55 }), Text(Text { outer: 55..56 })]",
            "[Element(Element { outer: 82..106, attributes: 0, content: 1 }), CData(Text { outer: 106..125 }), Instruction(Markup { outer: 125..138 })]",
            "Instruction(Markup { outer: 0..21 })",
            "Text(Text { outer: 21..22 })",
            "Comment(Markup { outer: 22..55 })",
            "Text(Text { outer: 55..56 })",
            "Start(Element { outer: 56..82, attributes: 1, content: 0 })",
            "Start(Element { outer: 82..90, attributes: 0, content: 0 })",
            "Text(Text { outer: 90..97 })",
            "End(97..106)",
            "CData(Text { outer: 106..125 })",
            "Instruction(Markup { outer: 125..138 })",
            "End(138..149)",
        ]
    );
    for one in printers {
        for shown in [format!("{one:?}"), format!("{one:#?}")] {
            for secret in ["hunter", "ApiKey", "Settings", "token", "version"] {
                assert!(!shown.contains(secret), "{shown} shows {secret}");
            }
        }
    }
}

#[test]
fn a_document_past_its_nodes_is_refused_after_its_root_too() {
    let options = Options::new(8).nodes(1);
    assert!(parse("<a/>", options).is_ok());
    let error = parse("<a/><!--x-->", options).unwrap_err();
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooMany { limit: 1 }, 4)
    );
}

/// The docs of `Options::nodes` and `parse` say a node is at most 128
/// bytes on a 64-bit target.
#[cfg(target_pointer_width = "64")]
#[test]
fn a_node_is_no_larger_than_the_docs_say() {
    assert!(std::mem::size_of::<Node<'_>>() <= 128);
}
