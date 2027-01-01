use super::*;
use crate::name::is_space;
use crate::{Doctype, Kind};

fn events_within(text: &str, options: Options) -> Result<Vec<Event<'_>>, Error> {
    let mut reader = Reader::new(text, options);
    let mut found = Vec::new();
    loop {
        let event = reader.read()?;
        let ended = event == Event::Eof;
        found.push(event);
        if ended {
            return Ok(found);
        }
    }
}

/// Each event as a word and the bytes it stands at.
fn steps(text: &str) -> Result<Vec<String>, Kind> {
    let events = events_within(text, Options::new(128)).map_err(|error| error.reason())?;
    Ok(events
        .iter()
        .map(|event| match event {
            Event::Start(element) => format!("<{}", &text[element.outer()]),
            Event::End(tag) | Event::Stray(tag) => format!(">{}", &text[tag.clone()]),
            Event::Text(said) => format!("t{}", said.as_str()),
            Event::CData(said) => format!("c{}", said.as_str()),
            Event::Comment(markup) => format!("!{}", markup.as_str()),
            Event::Instruction(markup) => format!("?{}", markup.as_str()),
            Event::Doctype(markup) => format!("d{}", markup.as_str()),
            Event::Eof => "eof".to_owned(),
        })
        .collect())
}

fn refused(text: &str, options: Options) -> (Kind, usize, usize) {
    let error = events_within(text, options).expect_err("it is refused");
    (error.reason(), error.at(), error.line())
}

fn tree_within(text: &str, options: Options) -> Result<Element<'_>, Error> {
    let mut reader = Reader::new(text, options);
    loop {
        if let Event::Start(root) = reader.read()? {
            return reader.complete(root);
        }
    }
}

#[test]
fn a_document_is_read_as_elements_opening_and_closing_around_text() {
    let text = "<?xml version=\"1.0\"?>\n<!-- note --><a><b>x</b><?pi y?></a>\n";
    assert_eq!(
        steps(text).unwrap(),
        [
            "?xml version=\"1.0\"",
            "t\n",
            "! note ",
            "<<a>",
            "<<b>",
            "tx",
            "></b>",
            "?pi y",
            "></a>",
            "t\n",
            "eof",
        ]
    );
}

#[test]
fn an_empty_element_opens_and_closes() {
    assert_eq!(steps("<a/>").unwrap(), ["<<a/>", ">", "eof"]);
    let events = events_within("<a><b/></a>", Options::new(8)).unwrap();
    assert_eq!(events[2], Event::End(7..7));
}

#[test]
fn text_is_one_run_with_its_references_read() {
    let text = "<a>Jansen &amp; Zn &lt;&gt;&apos;&quot; &#233;&#xE9;<![CDATA[<&>]]>\r\n</a>";
    assert_eq!(
        steps(text).unwrap(),
        [
            "<<a>",
            "tJansen & Zn <>'\" \u{e9}\u{e9}",
            "c<&>",
            "t\n",
            "></a>",
            "eof"
        ]
    );
    let events = events_within(text, Options::new(8)).unwrap();
    let Event::Text(run) = &events[1] else {
        panic!("a text")
    };
    assert_eq!(run.outer(), 3..52);
    assert_eq!(run.inner(), 3..52);
    assert_eq!(run.raw(), &text[3..52]);
    let Event::CData(cdata) = &events[2] else {
        panic!("a CDATA section")
    };
    assert_eq!(&text[cdata.outer()], "<![CDATA[<&>]]>");
    assert_eq!(cdata.raw(), "<&>");
    assert_eq!(&text[cdata.inner()], "<&>");
}

#[test]
fn a_byte_order_mark_is_passed_over_and_counted() {
    let text = "\u{feff}<a>&amp;</a>";
    let events = events_within(text, Options::new(8)).unwrap();
    let Event::Start(root) = &events[0] else {
        panic!("a start")
    };
    assert_eq!(&text[root.outer()], "<a>");
    let Event::Text(said) = &events[1] else {
        panic!("a text")
    };
    assert_eq!(&text[said.outer()], "&amp;");
    assert_eq!(events[2], Event::End(11..15));
    assert_eq!(
        refused("\u{feff}<a></b>", Options::new(8)),
        (Kind::Mismatched, 6, 1)
    );
}

#[test]
fn an_entity_a_document_would_have_to_declare_is_refused() {
    let options = Options::new(8);
    assert_eq!(refused("<a>\n&bank;</a>", options), (Kind::Entity, 4, 2));
    assert_eq!(refused("<a>&nbsp;</a>", options), (Kind::Entity, 3, 1));
    assert_eq!(refused("<a>\n\n&#0;</a>", options), (Kind::Character, 5, 3));
    assert_eq!(refused("<a>&#xZZ;</a>", options), (Kind::Character, 3, 1));
    assert_eq!(refused("<a>x & y</a>", options), (Kind::Syntax, 5, 1));
    assert_eq!(refused("<a>xy]]></a>", options), (Kind::Syntax, 5, 1));
}

#[test]
fn a_document_type_is_refused_before_anything_it_declares_is_read() {
    let bomb = "<?xml version=\"1.0\"?>\n<!DOCTYPE a [\n<!ENTITY x \"xxxxxxxxxx\">\n\
                <!ENTITY y \"&x;&x;&x;&x;&x;&x;&x;&x;\">\n]>\n<a>&y;</a>";
    let external = "<!DOCTYPE a SYSTEM \"file:///etc/passwd\"><a/>";
    let named = Options::new(8).doctype(Doctype::Named);
    for options in [Options::new(8), named] {
        assert_eq!(refused(bomb, options), (Kind::Doctype, 22, 2));
    }
    assert_eq!(refused(external, Options::new(8)), (Kind::Doctype, 0, 1));
    assert_eq!(
        steps_within(external, named),
        ["da SYSTEM \"file:///etc/passwd\"", "<<a/>", ">", "eof"]
    );
}

fn steps_within(text: &str, options: Options) -> Vec<String> {
    let events = events_within(text, options).unwrap();
    events
        .iter()
        .map(|event| match event {
            Event::Doctype(markup) => format!("d{}", markup.as_str()),
            Event::Start(element) => format!("<{}", &text[element.outer()]),
            Event::End(tag) => format!(">{}", &text[tag.clone()]),
            other => format!("{other:?}").to_lowercase(),
        })
        .collect()
}

#[test]
fn a_document_type_that_names_its_definition_is_passed_over_where_allowed() {
    let plist = "<?xml version=\"1.0\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"x.dtd\">\n<plist/>";
    let named = Options::new(8).doctype(Doctype::Named);
    let events = events_within(plist, named).unwrap();
    let Event::Doctype(doctype) = &events[2] else {
        panic!("a document type")
    };
    assert_eq!(&plist[doctype.outer()], &plist[22..83]);
    assert_eq!(
        doctype.as_str(),
        "plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"x.dtd\""
    );
    assert_eq!(&plist[doctype.inner()], doctype.as_str());
    assert_eq!(refused(plist, Options::new(8)), (Kind::Doctype, 22, 2));
    // Not twice, not after the root has begun, and not with a declaration.
    for text in [
        "<!DOCTYPE a><!DOCTYPE a><a/>",
        "<a><!DOCTYPE a></a>",
        "<a/><!DOCTYPE a>",
        "<!DOCTYPE a <!ENTITY b 'c'>><a/>",
    ] {
        assert_eq!(refused(text, named).0, Kind::Doctype, "{text}");
    }
}

#[test]
fn a_quoted_literal_in_a_document_type_is_passed_over_whole() {
    let named = Options::new(8).doctype(Doctype::Named);
    for text in [
        "<!DOCTYPE plist PUBLIC \"-//A//EN\" \"http://x/a<b.dtd\"><plist/>",
        "<!DOCTYPE plist SYSTEM 'a[b.dtd'><plist/>",
        "<!DOCTYPE plist SYSTEM \"a>b.dtd\"><plist/>",
        "<!DOCTYPE a SYSTEM \"http://[::1]/a.dtd\"><a/>",
        "<!DOCTYPE a SYSTEM \"it's [x]\"><a/>",
        "<!DOCTYPE a SYSTEM 'say \"<x>\"'><a/>",
    ] {
        assert_eq!(
            events_within(text, named).map(|events| events.len()),
            Ok(4),
            "{text}"
        );
    }
    // A `[` outside the literals starts an internal subset, and a `<` one of
    // its declarations, however the literals before them are quoted.
    for (text, at) in [
        ("<!DOCTYPE a SYSTEM \"x\" [ ]><a/>", 0),
        ("\n<!DOCTYPE a SYSTEM 'x' [<!ENTITY b 'c'>]><a/>", 1),
        ("<!DOCTYPE a PUBLIC \"a'\" 'b\"'[]><a/>", 0),
        ("<!DOCTYPE a SYSTEM \"x\"<!ENTITY b 'c'>><a/>", 0),
    ] {
        let line = 1 + at;
        assert_eq!(refused(text, named), (Kind::Doctype, at, line), "{text}");
    }
    // A literal that is never closed leaves the document type open.
    for text in [
        "\n<!DOCTYPE a SYSTEM \"x>\n<a/>",
        "\n<!DOCTYPE a SYSTEM 'x\">\n<a/>",
    ] {
        assert_eq!(refused(text, named), (Kind::Syntax, 1, 2), "{text:?}");
    }
}

#[test]
fn a_document_that_is_not_well_formed_is_refused_where_it_goes_wrong() {
    let options = Options::new(8);
    let cases = [
        ("<a>\n<b>\n</a>", Kind::Mismatched, 3),
        ("<a>\n<b></b>", Kind::Unclosed, 2),
        ("<a></a>\n</a>", Kind::Mismatched, 2),
        ("<a>\n<b", Kind::Syntax, 2),
        ("<a b=\"1\" b=\"2\"/>", Kind::DuplicateAttribute, 1),
        ("\n<a b=1/>", Kind::Syntax, 2),
        ("", Kind::NoRoot, 1),
        ("<!-- only -->\n", Kind::NoRoot, 2),
        ("<a/>\n<b/>", Kind::SecondRoot, 2),
        ("<a/>\nb", Kind::OutsideRoot, 2),
        ("t<a/>", Kind::OutsideRoot, 1),
        ("<a/>&amp;", Kind::OutsideRoot, 1),
        ("<![CDATA[x]]><a/>", Kind::OutsideRoot, 1),
        ("<a/><![CDATA[x]]>", Kind::OutsideRoot, 1),
        ("<a>]]></a>", Kind::Syntax, 1),
        ("<a><![CDATA[x</a>", Kind::Syntax, 1),
        ("<!-- a", Kind::Syntax, 1),
        ("<a><?p</a>", Kind::Syntax, 1),
        ("<a><!x></a>", Kind::Syntax, 1),
        ("</a>", Kind::Mismatched, 1),
        ("<a></>", Kind::Mismatched, 1),
        ("<a></a x>", Kind::Mismatched, 1),
        ("<a x='1/>", Kind::Syntax, 1),
        ("<a>\r\n<b x='<'/></a>", Kind::Syntax, 2),
        ("<a/>\n<!-- x -- y -->", Kind::Syntax, 2),
        ("<a/>\n<?xml version=\"1.0\"?>", Kind::Syntax, 2),
        ("<a>\n<??></a>", Kind::Syntax, 2),
    ];
    for (text, kind, line) in cases {
        let (found, _, on) = refused(text, options);
        assert_eq!((found, on), (kind, line), "{text:?}");
    }
}

#[test]
fn a_comment_holds_no_two_dashes() {
    for (text, at) in [
        ("<a><!-- x -- y --></a>", 10),
        ("<a><!--x---></a>", 8),
        ("<a><!-- -----></a>", 8),
        ("\u{feff}<!----x--><a/>", 7),
    ] {
        assert_eq!(
            refused(text, Options::new(8)),
            (Kind::Syntax, at, 1),
            "{text}"
        );
    }
    for (text, said) in [
        ("<!----><a/>", "!"),
        ("<!-- - - --><a/>", "! - - "),
        ("<!---x--><a/>", "!-x"),
    ] {
        assert_eq!(steps(text).unwrap()[0], said, "{text}");
    }
}

#[test]
fn a_lenient_reader_takes_dashes_in_a_comment() {
    let options = Options::new(8).lenient();
    for (text, said) in [
        ("<!-- x -- y --><a/>", " x -- y "),
        ("<!--x---><a/>", "x-"),
        ("<!-- a --><a/><!-- b -->", " a "),
    ] {
        let events = events_within(text, options).unwrap();
        let Event::Comment(comment) = &events[0] else {
            panic!("a comment")
        };
        assert_eq!(comment.as_str(), said, "{text}");
    }
    // One without an end is none.
    assert_eq!(refused("<a/><!-- -- ", options), (Kind::Syntax, 4, 1));
}

#[test]
fn a_lenient_reader_takes_white_space_before_the_declaration() {
    let options = Options::new(8).lenient();
    for text in [
        "<?xml version='1.0'?><a/>",
        " \t\r\n<?xml version='1.0'?><a/>",
        "\u{feff}\n<?xml version='1.0'?><a/>",
    ] {
        let events = events_within(text, options).unwrap();
        let declared = events.iter().any(|event| {
            matches!(event, Event::Instruction(declaration)
                if declaration.as_str() == "xml version='1.0'")
        });
        assert!(declared, "{text:?}");
    }
    // Nothing but white space may be before it, nor another name of it.
    for (text, at) in [
        ("<a/><?xml?>", 4),
        ("<!-- --><?xml?><a/>", 8),
        ("<?p?> <?xml?><a/>", 6),
        (" <?XML?><a/>", 1),
    ] {
        assert_eq!(refused(text, options), (Kind::Syntax, at, 1), "{text}");
    }
}

#[test]
fn a_declaration_is_at_the_start_and_an_instruction_has_a_name() {
    for (text, at) in [
        ("<a><?xml version=\"1.0\"?></a>", 3),
        ("<!-- c --><?xml version=\"1.0\"?><a/>", 10),
        (" <?xml version=\"1.0\"?><a/>", 1),
        ("<?XML version=\"1.0\"?><a/>", 0),
        ("<a><?xMl x?></a>", 3),
        ("<a><??></a>", 3),
        ("<a><? x?></a>", 3),
        ("<a><?1 x?></a>", 3),
    ] {
        assert_eq!(
            refused(text, Options::new(8)),
            (Kind::Syntax, at, 1),
            "{text}"
        );
    }
    for (text, said) in [
        ("<?xml version=\"1.0\"?><a/>", "?xml version=\"1.0\""),
        (
            "\u{feff}<?xml\nversion=\"1.0\"?><a/>",
            "?xml\nversion=\"1.0\"",
        ),
        (
            "<?xml-stylesheet href=\"a\"?><a/>",
            "?xml-stylesheet href=\"a\"",
        ),
        ("<?p?><a/>", "?p"),
    ] {
        assert_eq!(steps(text).unwrap()[0], said, "{text}");
    }
    // A name that only starts with `xml` is its own, wherever it is.
    assert_eq!(steps("<a><?xmlish?></a>").unwrap()[1], "?xmlish");
}

#[test]
fn a_document_type_is_spelled_as_xml_spells_it() {
    let named = Options::new(8).doctype(Doctype::Named);
    for (text, at) in [
        ("\n<!doctype a><a/>", 1),
        ("\n<!DocType a><a/>", 1),
        ("\n<!DOCTYPEa><a/>", 1),
        ("\n<!DOCTYPE 1><a/>", 1),
        ("\n<!DOCTYPE \"a\"><a/>", 1),
        // Where a name is missing, the tokens say where it belongs.
        ("\n<!DOCTYPE><a/>", 10),
        ("\n<!DOCTYPE ><a/>", 11),
    ] {
        assert_eq!(refused(text, named), (Kind::Syntax, at, 2), "{text:?}");
    }
    // Where none may be, the refusal is of the document type, however it is
    // spelled.
    assert_eq!(
        refused("<!doctype a><a/>", Options::new(8)).0,
        Kind::Doctype
    );
    assert_eq!(
        steps_within("<!DOCTYPE\ta\n><a/>", named),
        ["da\n", "<<a/>", ">", "eof"]
    );
}

#[test]
fn only_an_event_that_stands_alone_is_a_node() {
    let element = tree_within("<a/>", Options::new(8)).unwrap();
    assert_eq!(Event::Start(element).node(), None);
    assert_eq!(Event::End(0..0).node(), None);
    assert_eq!(Event::Eof.node(), None);
}

#[test]
fn an_error_is_given_again_when_reading_on() {
    let mut reader = Reader::new("<a>&nbsp;<b/></a>", Options::new(8));
    assert!(matches!(reader.read(), Ok(Event::Start(_))));
    let error = reader.read().expect_err("it names an entity");
    assert_eq!(reader.read(), Err(error));
    assert_eq!(reader.read(), Err(error));
}

#[test]
fn the_end_is_given_again_when_reading_on() {
    let mut reader = Reader::new("<a/>", Options::new(8));
    for _ in 0..2 {
        reader.read().unwrap();
    }
    assert_eq!(reader.read(), Ok(Event::Eof));
    assert_eq!(reader.read(), Ok(Event::Eof));
}

#[test]
fn the_root_is_read_to_with_each_event_before_it_handed_over() {
    let text = "<?p?>\n<!-- c --><a><b/></a>";
    let mut reader = Reader::new(text, Options::new(8));
    let mut before = Vec::new();
    let root = reader.read_to_root(|event| before.push(event)).unwrap();
    assert_eq!(root.local(), "a");
    assert!(
        matches!(
            before.as_slice(),
            [Event::Instruction(_), Event::Text(_), Event::Comment(_)]
        ),
        "{before:?}"
    );
    // Reading on reads what the root holds.
    assert!(matches!(reader.read(), Ok(Event::Start(b)) if b.local() == "b"));
    // XML's reader refuses a text with no element itself.
    let mut reader = Reader::new("<!-- only -->\n", Options::new(8));
    let refused = reader.read_to_root(|_| {}).unwrap_err();
    assert_eq!((refused.reason(), refused.at()), (Kind::NoRoot, 14));
}

#[cfg(feature = "html")]
#[test]
fn an_html_text_that_ends_before_any_element_has_no_root() {
    for (text, held) in [("", 0), ("<!-- x -->", 1), ("<!-- x --> ", 2)] {
        let mut reader = Reader::new(text, Options::new(8).html());
        let mut before = 0;
        let refused = reader.read_to_root(|_| before += 1).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.at(), before),
            (Kind::NoRoot, text.len(), held),
            "{text:?}"
        );
    }
}

#[test]
fn elements_nest_no_deeper_than_the_options_allow() {
    let options = Options::new(2);
    assert_eq!(
        tree_within("<a><b>x</b><b/></a>", options).map(|root| root.children().count()),
        Ok(2)
    );
    let error = tree_within("<a><b><c/></b></a>", options).unwrap_err();
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooDeep { limit: 2 }, 6)
    );
    let nested = |depth: usize| format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));
    assert!(tree_within(&nested(128), Options::new(128)).is_ok());
    assert_eq!(
        refused(&nested(129), Options::new(128)).0,
        Kind::TooDeep { limit: 128 }
    );
    assert_eq!(
        refused(&nested(1_000_000), Options::new(128)).0,
        Kind::TooDeep { limit: 128 }
    );
    assert_eq!(
        refused("<a/>", Options::new(0)).0,
        Kind::TooDeep { limit: 0 }
    );
}

#[test]
fn the_depth_is_how_many_elements_are_open() {
    let mut reader = Reader::new("<a><b/></a>", Options::new(8));
    let mut depths = Vec::new();
    while reader.read().unwrap() != Event::Eof {
        depths.push(reader.depth());
    }
    assert_eq!(depths, [1, 2, 1, 0]);
}

#[test]
fn the_text_of_one_element_is_no_longer_than_the_options_allow() {
    let options = Options::new(8).text(4);
    assert_eq!(
        tree_within("<a>ab&amp;c</a>", options).map(|root| root.own_text()),
        Ok("ab&c".to_owned())
    );
    let error = tree_within("<a>\nabc&amp;c</a>", options).unwrap_err();
    assert_eq!(
        (error.reason(), error.line(), error.at()),
        (Kind::TooLong { limit: 4 }, 1, 3)
    );
    // What it holds is counted, not what the elements in it hold.
    assert_eq!(
        tree_within("<a>ab<b>cd</b>ef</a>", options).map(|root| root.own_text()),
        Ok("abef".to_owned())
    );
    let error = tree_within("<a>ab<b>cd</b>e<![CDATA[fg]]></a>", options).unwrap_err();
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooLong { limit: 4 }, 15)
    );
    // Space outside the root belongs to no element.
    assert!(tree_within("\n\n\n\n\n<a/>", options).is_ok());
}

#[test]
fn a_document_holds_no_more_nodes_than_the_options_allow() {
    // The declaration, the comment, `a`, `t`, `b`, the CDATA section and the
    // instruction are seven nodes; no end is one.
    let text = "<?xml version=\"1.0\"?><!--c--><a>t<b/><![CDATA[d]]><?p?></a>";
    assert!(events_within(text, Options::new(8).nodes(7)).is_ok());
    assert_eq!(
        refused(text, Options::new(8).nodes(6)),
        (Kind::TooMany { limit: 6 }, 50, 1)
    );
    assert_eq!(
        refused(text, Options::new(8).nodes(0)),
        (Kind::TooMany { limit: 0 }, 0, 1)
    );
    // A document type is one too.
    let named = Options::new(8).doctype(Doctype::Named);
    assert!(events_within("<!DOCTYPE a><a/>", named.nodes(2)).is_ok());
    assert_eq!(
        refused("<!DOCTYPE a><a/>", named.nodes(1)),
        (Kind::TooMany { limit: 1 }, 12, 1)
    );
    // Reading on after it gives the same error.
    let mut reader = Reader::new("<a/>", Options::new(8).nodes(0));
    let first = reader.read().unwrap_err();
    assert_eq!(reader.read(), Err(first));
    // A tree is held to the same count.
    let error = tree_within("<a><b/>\n<c/></a>", Options::new(8).nodes(3)).unwrap_err();
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (Kind::TooMany { limit: 3 }, 8, 2)
    );
}

#[cfg(feature = "html")]
#[test]
fn an_html_document_holds_no_more_nodes_than_the_options_allow() {
    // `p`, `a`, `p` and `b`; the end of the first `p`, implied, is none.
    let options = Options::new(8).html();
    assert!(events_within("<p>a<p>b", options.nodes(4)).is_ok());
    assert_eq!(
        refused("<p>a<p>b", options.nodes(3)),
        (Kind::TooMany { limit: 3 }, 7, 1)
    );
}

#[test]
fn a_tree_ends_where_its_own_element_closes() {
    let text = "<a><b><c/>t<!--n--></b><d/></a>";
    let mut reader = Reader::new(text, Options::new(8));
    assert!(matches!(reader.read(), Ok(Event::Start(_))));
    let Ok(Event::Start(b)) = reader.read() else {
        panic!("b opens")
    };
    let b = reader.complete(b).unwrap();
    assert_eq!(&text[b.outer()], "<b><c/>t<!--n--></b>");
    assert_eq!(b.end_tag(), Some(19..23));
    assert_eq!(b.content().len(), 3);
    assert_eq!(reader.depth(), 1);
    let Ok(Event::Start(d)) = reader.read() else {
        panic!("d opens")
    };
    let d = reader.complete(d).unwrap();
    assert!(d.is_self_closing());
    assert_eq!(d.end_tag(), None);
    assert_eq!(reader.read().map(|_| ()), Ok(()));
    assert_eq!(reader.read(), Ok(Event::Eof));
}

#[test]
fn completing_with_nothing_open_reads_to_the_end() {
    let text = "<a/><!--after-->";
    let mut reader = Reader::new(text, Options::new(8));
    let Ok(Event::Start(a)) = reader.read() else {
        panic!("a opens")
    };
    let a = reader.complete(a).unwrap();
    let rest = reader.complete(a.clone()).unwrap();
    assert_eq!(rest.content().len(), 1);
    assert_eq!(rest.content()[0].outer(), 4..16);
}

#[test]
fn a_tree_refuses_what_the_reader_refuses() {
    let error = tree_within("<a><b>&x;</b></a>", Options::new(8)).unwrap_err();
    assert_eq!(error.reason(), Kind::Entity);
}

/// Each place a character can be written, as a document with `@` where it
/// goes, on the second line.
const PLACES: [&str; 12] = [
    "<a>\n@</a>",
    "<a>\nx@y</a>",
    "<a>\n<b x=\"@\"/></a>",
    "<a>\n<b x='y@'/></a>",
    "<a>\n<!--@--></a>",
    "<a>\n<![CDATA[@]]></a>",
    "<a>\n<?p @?></a>",
    "<a>\n<?p@?></a>",
    "<a>\n<b@/></a>",
    "<a>\n<b c@=\"1\"/></a>",
    "<?xml version=\"1.0\"?>\n@<a/>",
    "<a/>\n@",
];

/// Whether a document was read, or how it was refused.
type Read = Result<(), Error>;

/// Every place, read by events and parsed whole, with `char` at the `@`.
fn written_in_every_place(char: char) -> Vec<(String, Read, Read)> {
    PLACES
        .iter()
        .map(|place| {
            let text = place.replace('@', &char.to_string());
            let events = events_within(&text, Options::new(8)).map(|_| ());
            let parsed = crate::parse(&text, Options::new(8)).map(|_| ());
            (text, events, parsed)
        })
        .collect()
}

#[test]
fn a_character_xml_does_not_allow_is_refused_wherever_it_is_written() {
    for char in ['\u{0}', '\u{1}', '\u{b}', '\u{1f}', '\u{fffe}', '\u{ffff}'] {
        for (text, events, parsed) in written_in_every_place(char) {
            let refusal = events.expect_err("it is refused");
            let at = text.find(char).unwrap();
            assert_eq!(
                (refusal.reason(), refusal.at(), refusal.line()),
                (Kind::Character, at, 2),
                "{text:?}"
            );
            assert_eq!(parsed, Err(refusal), "{text:?}");
        }
    }
}

#[test]
fn a_character_xml_allows_is_read_where_it_is_written() {
    for char in ['\t', '\n', '\r', '\u{d7ff}', '\u{e000}', '\u{10000}'] {
        for (text, events, parsed) in written_in_every_place(char) {
            // A name holds only some characters, and a space ends one.
            let named = ["<?p@", "<b@", "c@="]
                .iter()
                .any(|name| text.contains(&name.replace('@', &char.to_string())));
            // Outside the root element there is only space.
            let outside = text.ends_with(&format!("\n{char}<a/>")) || text.ends_with(char);
            if named && char != '\u{10000}' || outside && !is_space(char) {
                continue;
            }
            assert_eq!(events, Ok(()), "{text:?}");
            assert_eq!(parsed, Ok(()), "{text:?}");
        }
    }
}

#[test]
fn a_character_xml_does_not_allow_is_refused_when_it_is_reached() {
    let mut reader = Reader::new("<a>\u{1}</a>", Options::new(8));
    assert!(matches!(reader.read(), Ok(Event::Start(_))));
    let error = reader.read().expect_err("it holds U+1");
    assert_eq!((error.reason(), error.at()), (Kind::Character, 3));
    assert_eq!(reader.read(), Err(error));
}

#[test]
fn a_character_xml_does_not_allow_is_refused_before_anything_in_its_part() {
    let options = Options::new(8);
    let cases = [
        ("<a>&nbsp;\u{1}</a>", 9),
        ("<a>&#1;x\u{1}</a>", 8),
        ("<a>]]>\u{1}</a>", 6),
        ("<a/>x\u{1}", 5),
        ("<a b='1' b='2'\u{1}/>", 14),
        ("<a x='&nbsp;\u{1}'/>", 12),
        ("<a/><![CDATA[\u{1}]]>", 13),
        ("<!DOCTYPE a [\u{1}]><a/>", 13),
        ("<a><!-- \u{1}", 8),
    ];
    for (text, at) in cases {
        let (found, place, _) = refused(text, options);
        assert_eq!((found, place), (Kind::Character, at), "{text:?}");
    }
}

#[test]
fn what_is_wrong_before_a_character_xml_does_not_allow_is_refused_first() {
    let options = Options::new(8);
    let cases = [
        ("<a>&nbsp;</a>\u{1}", Kind::Entity, 3),
        ("<a/><b/>\u{1}", Kind::SecondRoot, 4),
        ("<a></b>\u{1}", Kind::Mismatched, 3),
    ];
    for (text, kind, at) in cases {
        let (found, place, _) = refused(text, options);
        assert_eq!((found, place), (kind, at), "{text:?}");
    }
}

/// A reader of `text` two deep, read to the refusal of its depth.
fn stopped(text: &str) -> Reader<'_> {
    let mut reader = Reader::new(text, Options::new(2));
    let refused = loop {
        if let Err(error) = reader.read() {
            break error;
        }
    };
    assert_eq!(refused.reason(), Kind::TooDeep { limit: 2 });
    reader
}

#[test]
fn what_nests_too_deep_is_passed_over_and_the_rest_is_read() {
    let deep = format!("{}{}", "<c>".repeat(1_000_000), "</c>".repeat(1_000_000));
    for (held, depth) in [
        ("<c/>", 1),
        ("<c>x</c><d/>", 1),
        ("<c><d/></c>", 1),
        (deep.as_str(), 1),
        // The element refused alone.
        ("<c><d/></c>", 2),
    ] {
        let text = format!("<a><b>{held}</b><b>y</b></a>");
        let mut reader = stopped(&text);
        reader.pass_over(depth).unwrap();
        assert_eq!(reader.depth(), depth);
        // What follows is held to the depth again.
        let mut texts = Vec::new();
        loop {
            match reader.read().unwrap() {
                Event::Text(text) => texts.push(text.as_str().to_owned()),
                Event::Eof => break,
                _ => {}
            }
        }
        assert_eq!(texts, ["y"], "{depth}");
    }
    let mut again = stopped("<a><b><c/></b><b><c/></b></a>");
    again.pass_over(1).unwrap();
    assert!(matches!(again.read(), Ok(Event::Start(_))));
    assert_eq!(
        again.read().unwrap_err().reason(),
        Kind::TooDeep { limit: 2 }
    );
}

#[test]
fn an_element_that_is_open_is_passed_over_whole_however_deep_it_is() {
    let mut reader = Reader::new("<a><b><c><d/></c></b>x</a>", Options::new(2));
    reader.read().unwrap();
    reader.read().unwrap();
    reader.pass_over(1).unwrap();
    assert!(matches!(reader.read(), Ok(Event::Text(_))));
    // Nothing is passed over where no more than that are open.
    reader.pass_over(1).unwrap();
    assert!(matches!(reader.read(), Ok(Event::End(_))));
}

#[test]
fn what_is_passed_over_is_held_to_everything_but_its_depth() {
    for (text, kind) in [
        ("<a><b><c></b></a>", Kind::Mismatched),
        ("<a><b><c>", Kind::Unclosed),
        ("<a><b><c>&no;</c></b></a>", Kind::Entity),
    ] {
        let mut reader = stopped(text);
        let refused = reader.pass_over(1).unwrap_err();
        assert_eq!(refused.reason(), kind, "{text}");
        // And is then what every step answers.
        assert_eq!(reader.read(), Err(refused));
        assert_eq!(reader.pass_over(1), Err(refused));
    }
    let text = "<a><b><c/><c/></b></a>";
    let mut counted = Reader::new(text, Options::new(2).nodes(3));
    while counted.read().is_ok() {}
    assert_eq!(
        counted.pass_over(1).unwrap_err().reason(),
        Kind::TooMany { limit: 3 }
    );
}

#[cfg(feature = "html")]
#[test]
fn html_refused_for_its_depth_is_not_read_on() {
    let mut reader = Reader::new("<a><b><i>x</i></b></a>", Options::new(2).html());
    while reader.read().is_ok() {}
    assert_eq!(
        reader.pass_over(1).unwrap_err().reason(),
        Kind::TooDeep { limit: 2 }
    );
    let mut open = Reader::new("<div><p>x</p>y</div>", Options::new(8).html());
    open.read().unwrap();
    open.read().unwrap();
    open.pass_over(1).unwrap();
    assert!(matches!(open.read(), Ok(Event::Text(_))));
}
