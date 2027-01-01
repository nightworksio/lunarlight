use super::*;
use crate::Limits;

fn mdx() -> Options {
    Options::new().mdx()
}

fn deep(depth: usize) -> Options {
    Options::new().limits(Limits::default().bytes(1 << 20).depth(depth))
}

fn refused(text: &str, options: &Options) -> (Kind, usize) {
    let error = jsx(text, options).expect_err("it is refused");
    (error.reason(), error.at())
}

#[test]
fn a_line_may_open_as_many_containers_as_the_depth_and_no_more() {
    for line in [
        "> > x", "- - x", "* + x", "1. 2) x", ">>x", "-\t- x", "- -", "\t> > x",
    ] {
        assert!(markers(line, &deep(2)).is_ok(), "{line:?}");
        let error = markers(line, &deep(1)).expect_err("it is refused");
        assert_eq!(error.reason(), Kind::TooDeep { limit: 1 }, "{line:?}");
        assert_eq!(error.at(), 0);
    }
}

#[test]
fn only_what_could_open_a_container_is_counted() {
    for line in [
        "---",
        "-x",
        "*emphasis*",
        "+1",
        "1.5",
        "1234567890. x",
        "12 x",
        "1.x",
        "# > x",
        "[^a]: x",
        "    x",
        "",
    ] {
        assert!(markers(line, &deep(0)).is_ok(), "{line:?}");
    }
    // A footnote's definition is a container only with GitHub's additions,
    // and only once its label is closed.
    let gfm = Options::new()
        .gfm()
        .limits(Limits::default().bytes(1 << 20).depth(1));
    assert!(markers("[^a]: x", &gfm).is_ok());
    let error = markers("[^a]: [^b]: x", &gfm).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::TooDeep { limit: 1 });
    assert_eq!(error.at(), 0);
    assert!(markers("[^a [^b]: x", &gfm).is_ok());
    assert!(markers("[^a [^b x", &gfm).is_ok());
    assert!(markers("[a]: [^b]: x", &gfm).is_ok());
}

#[test]
fn the_line_that_opens_too_many_is_named() {
    let text = "a\n> b\r\n> > c\r> > > d\n";
    let error = markers(text, &deep(2)).expect_err("it is refused");
    assert_eq!(error.at(), 13);
    assert_eq!(error.line(), 4);
    assert!(markers(text, &deep(3)).is_ok());
}

#[test]
fn nothing_but_mdx_with_jsx_and_brackets_or_headings_is_parsed_again() {
    let crossed = "[<X>a](b)</X>\n";
    assert!(jsx(crossed, &Options::new()).is_ok());
    assert!(jsx(crossed, &Options::new().gfm()).is_ok());
    // Each of these would be refused if it were parsed.
    assert!(jsx("<X>a\n", &mdx()).is_ok());
    assert!(jsx("[a](b) {\n", &mdx()).is_ok());
    // An element that holds no bracket cannot cross one.
    assert!(jsx("<X>a</X> [b](c) <Y/>\n", &mdx()).is_ok());
    assert!(jsx("<X></X>[b](c)\n", &mdx()).is_ok());
}

#[test]
fn an_element_across_a_link_s_bracket_is_refused() {
    for (text, at) in [
        ("[<X>a](b)</X>\n", 1),
        ("<X>[a</X>](b)\n", 0),
        ("[a<X>](b)</X>\n", 2),
        ("[<X>a](</X>)\n", 1),
        ("![<X>a](b)</X>\n", 2),
        ("![`]`<X>a](</X>)\n", 5),
        ("![a <X>[b](c)</X>](d)\n", 4),
        ("<X>![a</X>](b)\n", 0),
        ("[<X>a][b]</X>\n\n[b]: c\n", 1),
        ("[<X>a]</X>\n\n[<x>a]: c\n", 1),
        ("[a<X>][]</X>\n\n[a<x>]: c\n", 2),
        ("[^<X>a]</X>\n\n[^<X>a]: b\n", 2),
        ("# <X>[a</X>](b)\n", 2),
        ("*<X>[a</X>](b)*\n", 1),
        ("[a](b) <X>[c</X>](d)\n", 7),
    ] {
        assert_eq!(refused(text, &mdx()), (Kind::Crossing, at), "{text:?}");
    }
}

#[test]
fn a_footnote_s_bracket_is_a_link_s_bracket_with_github_s_additions() {
    let text = "[^a<X>]</X>\n\n[^a<X>]: b\n";
    let both = mdx().gfm();
    assert_eq!(refused(text, &both), (Kind::Crossing, 3));
}

#[test]
fn an_element_and_a_link_that_hold_one_another_whole_are_read() {
    for text in [
        "<X>[a](b)</X>\n",
        "[<X>a</X>](b)\n",
        "<X>![a](b)</X>\n",
        "![a <X>b</X>](c)\n",
        "<X>[a]</X>(b)\n",
        "<X>[</X>]\n",
        "<X>]</X>\n",
        "[<X/>](a)\n",
        "<X>[^a]</X>\n\n[^a]: b\n",
        "<X>[a][b]</X>\n\n[b]: c\n",
        "<X a={[1]}>[b](c)</X>\n",
        "<X>[a](b)</X>\n\n<Y c=\"]\" />\n",
        "<X>[a](b)</X>\n\n[c](d)\n",
    ] {
        assert!(jsx(text, &mdx()).is_ok(), "{text:?}");
    }
}

#[test]
fn a_bracket_hidden_in_an_attribute_value_beside_a_bracket_is_refused() {
    for (text, at) in [
        ("[a<X c=\"[\">](d)</X>\n", 8),
        ("<Z>[a <Y c=']'/></Z>](b)\n", 12),
        ("<X a=\"`\">[b](c)</X>\n", 6),
        ("<X a=\"{\">[b](c)</X>\n", 6),
        ("<X a=\"}\">[b](c)</X>\n", 6),
        ("<X a={\"]\"} b=\"[\">[c](d)</X>\n", 14),
    ] {
        assert_eq!(refused(text, &mdx()), (Kind::Crossing, at), "{text:?}");
    }
}

#[test]
fn an_element_open_where_a_heading_ends_is_refused_as_in_a_paragraph() {
    for (text, at) in [
        ("# <X>a #\n", 8),
        ("## a <X> ##\n", 11),
        ("<X>a\n===\n", 4),
        ("<X>a\n---\n", 4),
        ("a\n<X>b\n=\n", 6),
        ("> <X>a\n> ===\n", 6),
        ("- <X>a\n  ===\n", 6),
        ("<X>a\\\n=\n", 5),
        ("<X>*a*\n===\n", 6),
        ("<X>a\n===\nb</X>\n", 4),
    ] {
        let error = jsx(text, &mdx()).expect_err("it is refused");
        assert_eq!((error.reason(), error.at()), (Kind::Syntax, at), "{text:?}");
        assert_eq!(error.rule(), Some("end-tag-mismatch"), "{text:?}");
    }
    for text in [
        "# <X>a</X> #\n",
        "<X>a</X>\n===\n",
        "# <X>a\n",
        "<X>\n===\n",
    ] {
        let refused = jsx(text, &mdx()).map_err(|error| error.reason());
        assert!(matches!(refused, Ok(()) | Err(Kind::Syntax)), "{text:?}");
    }
}

#[test]
fn a_document_whose_tags_pair_up_only_once_links_are_read_is_refused() {
    let error = jsx("<X>[a](<X>)</X>\n", &mdx()).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::Syntax);
}

#[test]
fn the_parse_without_jsx_is_held_to_the_depth() {
    // Without links, the strong text is the deepest, at five; with them,
    // it is within the link, at six.
    let text = "<X>[a</X> **b *c* d**](e)\n";
    let error = jsx(
        text,
        &mdx().limits(Limits::default().bytes(1 << 20).depth(5)),
    );
    assert_eq!(
        error.expect_err("it is refused").reason(),
        Kind::TooDeep { limit: 5 }
    );
    assert_eq!(refused(text, &mdx()), (Kind::Crossing, 0));
}

#[test]
fn each_element_knows_its_tags_and_its_block() {
    let text = "a <X b=\"c\">d</X> *<Y/>*\n\n# <Z></Z>\n";
    let root = to_mdast(text, &mdx().parser()).expect("it is read");
    let found: Vec<_> = elements(&root)
        .into_iter()
        .map(|element| (element.whole, element.tags, element.within))
        .collect();
    let one = |range: Range<usize>| [range].to_vec();
    assert_eq!(
        found,
        [
            (2..16, [2..11, 12..16].to_vec(), 0),
            (18..22, one(18..22), 0),
            (27..34, one(27..34), 25),
        ]
    );
    // An element after text in its block is in the block, not in the text
    // before it, in the first block as in any other.
    let text = "# a <X/>\n";
    let root = to_mdast(text, &mdx().parser()).expect("it is read");
    let found: Vec<_> = elements(&root)
        .into_iter()
        .map(|element| (element.whole, element.within))
        .collect();
    assert_eq!(found, [(4..8, 0)]);
    let root = to_mdast("a\n", &mdx().parser()).expect("it is read");
    assert!(elements(&root).is_empty());
}

#[test]
fn only_a_value_between_quotes_hides_a_bracket() {
    let tag = |written: &str| hidden(written, &(0..written.len()), false);
    assert_eq!(tag("<X a=\"[\">"), Some(6));
    assert_eq!(tag("<X a='`'>"), Some(6));
    assert_eq!(tag("<X a={'['}>"), None);
    assert_eq!(tag("<X a={{b: '}'}}>"), None);
    assert_eq!(tag("<X a=\"b\" c='d'>"), None);
    assert_eq!(tag("<X a=\"'[\">"), Some(7));
    // A quote closes the value it opened, and what follows is read again.
    assert_eq!(tag("<X a=\"b\" c={[1]}>"), None);
    assert_eq!(tag("<X a='b' c=\"]\">"), Some(12));
    // A brace that closes nothing does not open anything either.
    assert_eq!(tag("<X } a=\"[\">"), Some(8));
    // An address ends at a blank, and hides nothing after it.
    let addressed = |written: &str| hidden(written, &(0..written.len()), true);
    assert_eq!(addressed("<X a=\"www.b\">["), Some(11));
    assert_eq!(addressed("<X a=\"www.b\"> ["), None);
    assert_eq!(addressed("<X a=\"b\">["), None);
    assert_eq!(tag("<X a=\"www.b\">["), None);
    assert_eq!(hidden("<X>", &(9..12), false), None);
}

#[test]
fn each_link_is_found_with_its_text_in_brackets() {
    let text = "[a](b) [c][d] ![e](f) ![g [h] \\] i][d] [^j] www.k.com\n\n[d]: l\n[^j]: m\n";
    let options = Options::new().gfm();
    let root = to_mdast(text, &options.parser()).expect("it is read");
    assert_eq!(
        links(text, &root),
        [
            0..6,
            0..3,
            7..13,
            7..10,
            14..21,
            14..18,
            22..38,
            22..35,
            39..43,
            39..43,
        ]
    );
    let empty = "[](a) [b]()\n";
    let root = to_mdast(empty, &options.parser()).expect("it is read");
    assert_eq!(links(empty, &root), [0..5, 0..2, 6..11, 6..9]);
}

#[test]
fn a_node_with_no_place_is_passed_over_and_what_it_holds_is_still_found() {
    use markdown::mdast::{Link, Paragraph, Root, Text};
    use markdown::unist::Position;
    let text = "[a](b)";
    let link = Node::Link(Link {
        children: vec![Node::Text(Text {
            value: "a".to_owned(),
            position: Some(Position::new(1, 2, 1, 1, 3, 2)),
        })],
        position: Some(Position::new(1, 1, 0, 1, 7, 6)),
        url: "b".to_owned(),
        title: None,
    });
    let root = Node::Root(Root {
        children: vec![Node::Paragraph(Paragraph {
            children: vec![link],
            position: None,
        })],
        position: None,
    });
    assert_eq!(links(text, &root), [0..6, 0..3]);
}

#[test]
fn an_image_s_description_ends_at_each_bracket_its_destination_may_follow() {
    let options = Options::new();
    // A bracket in a code span is none of the description's, and the one
    // `](` is where it ends.
    let hidden = "![`]`a](b)\n";
    let root = to_mdast(hidden, &options.parser()).expect("it is read");
    assert_eq!(links(hidden, &root), [0..10, 0..7]);
    // With a link in the description, either `](` may end it.
    let twice = "![a [b](c)](d)\n";
    let root = to_mdast(twice, &options.parser()).expect("it is read");
    assert_eq!(links(twice, &root), [0..14, 0..7, 0..11]);
}

#[test]
fn an_address_is_no_bracket_and_a_footnote_s_reference_is_one_from_its_bracket() {
    let text = "<https://a.b> www.c.de [^f]\n\n[^f]: g\n";
    let root = to_mdast(text, &Options::new().gfm().parser()).expect("it is read");
    assert_eq!(links(text, &root), [23..27, 23..27]);
    // A reference the text does not open with a bracket is passed over.
    assert_eq!(links("x", &root), Vec::<Range<usize>>::new());
}

#[test]
fn a_range_crosses_an_element_when_one_edge_alone_is_within_it() {
    let element = 10..20;
    for range in [5..15, 15..25] {
        assert!(crosses(&element, std::slice::from_ref(&range)), "{range:?}");
    }
    for range in [
        5..10,
        20..25,
        10..20,
        12..18,
        5..25,
        10..15,
        15..20,
        5..20,
        10..25,
        0..5,
    ] {
        assert!(
            !crosses(&element, std::slice::from_ref(&range)),
            "{range:?}"
        );
    }
    assert!(crosses(&element, &[0..5, 15..25]));
}

#[test]
fn a_footnote_s_label_ends_at_the_first_bracket_no_backslash_escapes() {
    let gfm = |depth| {
        Options::new()
            .gfm()
            .limits(Limits::default().bytes(1 << 20).depth(depth))
    };
    // The label, and the block quote after it.
    for line in [
        "[^a\\]:b]: > x",
        "[^\\\\]: > x",
        "[^a\\b]: > x",
        "[^a b]: > x",
    ] {
        assert!(markers(line, &gfm(2)).is_ok(), "{line:?}");
        let error = markers(line, &gfm(1)).expect_err("it is refused");
        assert_eq!(error.reason(), Kind::TooDeep { limit: 1 }, "{line:?}");
        assert_eq!(error.at(), 0, "{line:?}");
    }
    // A bracket with no colon after it ends the label, and no definition
    // is opened.
    for line in ["[^a] b]: > > x", "[^a]", "[^a\\]: > > x", "[^"] {
        assert!(markers(line, &gfm(0)).is_ok(), "{line:?}");
    }
}

#[test]
fn a_text_the_parser_stops_on_whatever_it_is_read_as_is_refused() {
    let commonmark = || Options::new().parser();
    let gfm = || Options::new().gfm().parser();
    let kind = |text, parser: &dyn Fn() -> ParseOptions| {
        stops(text, parser).map_err(|error| error.reason())
    };
    assert_eq!(kind("1. ~~~\n-", &commonmark), Err(Kind::OpenBlock));
    assert_eq!(
        kind("[a]: b\n=\nt\n=", &commonmark),
        Err(Kind::LooseUnderline)
    );
    assert_eq!(kind("# a\n\n1. b\n- c\n\nd\n=\n", &commonmark), Ok(()));
    // Whether footnotes are read is the parser's options' to say.
    assert_eq!(
        kind("[^a]: b\n=\nt\n=", &commonmark),
        Err(Kind::LooseUnderline)
    );
    assert_eq!(kind("[^a]: b\n=\nt\n=", &gfm), Ok(()));
}

#[test]
fn the_parses_that_look_for_headings_and_elements_are_held_to_the_same_guards() {
    // The fenced block is still open where the second list starts, which
    // the parser would stop on, and the line of `-` could end a heading.
    let text = "<X/>\n\n1. ~~~\n-\n- a";
    assert_eq!(refused(text, &mdx()), (Kind::OpenBlock, 13));
    // Only what ends a heading is read as blank: here the line of `-` is a
    // thematic break, which ends the block and the item as it is.
    let text = "<X/>\n\n1. ~~~\n---\n- a";
    assert!(jsx(text, &mdx()).is_ok());
    assert!(crate::parse(text, &mdx()).is_ok());
}

#[test]
fn a_panic_of_the_parser_is_refused_as_syntax_at_the_start() {
    let refused = mdast("abc", || panic!("a shape no guard knows")).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.at(), refused.rule()),
        (Kind::Syntax, 0, None)
    );
    let plain = ParseOptions::default();
    let read = mdast("abc", || to_mdast("abc", &plain)).unwrap();
    assert_eq!(read, to_mdast("abc", &plain).unwrap());
    // The parser's own refusal keeps its rule and its place.
    let mdx = ParseOptions::mdx();
    let refused = mdast("<X>", || to_mdast("<X>", &mdx)).unwrap_err();
    assert_eq!(refused.reason(), Kind::Syntax);
    assert!(refused.rule().is_some());
}
