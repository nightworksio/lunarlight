use markdown::mdast::{Link as LinkNode, LinkReference, Paragraph, Text};
use markdown::unist::Position;

use super::*;
use crate::{Kind, Limits};

/// Each link of `text` on a line: its kind, a `!` for an image, where it
/// is, where its text is, and where it leads, with its title and label.
fn found(text: &str, options: &Options) -> Vec<String> {
    let linked = links(text, options).expect("it is read");
    linked.links().iter().map(shown).collect()
}

fn shown(link: &Link) -> String {
    format!(
        "{}{} {:?} {:?} {} {:?} {:?}",
        link.kind().name(),
        if link.is_image() { "!" } else { "" },
        link.span(),
        link.text(),
        link.destination(),
        link.title(),
        link.label(),
    )
}

/// Each definition of `text` on a line.
fn defined(text: &str) -> Vec<String> {
    let linked = links(text, &Options::new()).expect("it is read");
    let shown = |definition: &Definition| {
        format!(
            "{:?} {} {} {:?}",
            definition.span(),
            definition.label(),
            definition.destination(),
            definition.title(),
        )
    };
    linked.definitions().iter().map(shown).collect()
}

/// A place in a text of one line, from `start` to `end`.
fn at(start: usize, end: usize) -> Position {
    Position::new(
        1,
        start.saturating_add(1),
        start,
        1,
        end.saturating_add(1),
        end,
    )
}

fn text_node(start: usize, end: usize) -> Node {
    Node::Text(Text {
        value: String::new(),
        position: Some(at(start, end)),
    })
}

fn link_node(children: Vec<Node>, position: Option<Position>) -> Node {
    Node::Link(LinkNode {
        children,
        position,
        url: "u".to_owned(),
        title: None,
    })
}

fn reference_node(kind: ReferenceKind, identifier: &str, position: Option<Position>) -> Node {
    Node::LinkReference(LinkReference {
        children: Vec::new(),
        position,
        reference_kind: kind,
        identifier: identifier.to_owned(),
        label: None,
    })
}

#[test]
fn a_link_with_its_destination_is_read_with_its_title_and_its_text() {
    let text = "[a](b) [c](d \"t\") [e [f] g](<h i> 'j') [](k (l))\n";
    assert_eq!(
        found(text, &Options::new()),
        [
            "inline 0..6 Some(1..2) b None None",
            "inline 7..17 Some(8..9) d Some(\"t\") None",
            "inline 18..38 Some(19..26) h i Some(\"j\") None",
            "inline 39..48 Some(40..40) k Some(\"l\") None",
        ]
    );
}

#[test]
fn a_destination_is_read_with_its_escapes_and_its_references() {
    let text = "\\[a](b) [c\\]](d\\) \"&amp;\") [e](f&amp;g)\n";
    assert_eq!(
        found(text, &Options::new()),
        [
            "inline 8..26 Some(9..12) d) Some(\"&\") None",
            "inline 27..39 Some(28..29) f&g None None",
        ]
    );
}

#[test]
fn a_reference_leads_where_its_definition_says_by_its_label_folded() {
    let text = "[Foo Bar]: /u 't'\n\n[foo  bar][] [FOO BAR] [x][foo bar] [y][z]\n\n[z]: /v\n";
    assert_eq!(
        found(text, &Options::new()),
        [
            "collapsed 19..31 Some(20..28) /u Some(\"t\") Some(\"foobar\")",
            "shortcut 32..41 Some(33..40) /u Some(\"t\") Some(\"foobar\")",
            "full 42..54 Some(43..44) /u Some(\"t\") Some(\"foobar\")",
            "full 55..61 Some(56..57) /v None Some(\"z\")",
        ]
    );
    assert_eq!(
        defined(text),
        ["0..17 foobar /u Some(\"t\")", "63..70 z /v None"]
    );
}

#[test]
fn a_label_keeps_the_space_the_parser_keeps() {
    // Not the first, where the label starts with a word.
    let text = "[A  B c] [ ab C]\n\n[a b C]: d\n";
    assert_eq!(
        found(text, &Options::new()),
        [
            "shortcut 0..8 Some(1..7) d None Some(\"ab c\")",
            "shortcut 9..16 Some(10..15) d None Some(\"ab c\")",
        ]
    );
    // Every one, where it starts with space.
    let text = "[ a b]\n\n[ A\tB ]: c\n";
    assert_eq!(
        found(text, &Options::new()),
        ["shortcut 0..6 Some(1..5) c None Some(\"a b\")"]
    );
}

#[test]
fn a_reference_with_no_definition_is_no_link() {
    let text = "[a] [b][c] [d][] ![e]\n";
    assert_eq!(found(text, &Options::new()), Vec::<String>::new());
    assert_eq!(defined(text), Vec::<String>::new());
}

#[test]
fn a_reference_leads_by_the_first_definition_of_its_label_and_each_is_listed() {
    let text = "[a]\n\n[a]: b\n[A]: c\n";
    assert_eq!(
        found(text, &Options::new()),
        ["shortcut 0..3 Some(1..2) b None Some(\"a\")"]
    );
    assert_eq!(defined(text), ["5..11 a b None", "12..18 a c None"]);
}

#[test]
fn references_to_one_definition_share_its_destination_and_its_title() {
    let text = "[a] [a]\n\n[a]: b 'c'\n";
    let linked = links(text, &Options::new()).expect("it is read");
    let [first, second] = linked.links() else {
        panic!("two links are read, not {}", linked.links().len());
    };
    assert!(Arc::ptr_eq(&first.destination, &second.destination));
    let titles = first.title.as_ref().zip(second.title.as_ref());
    assert!(titles.is_some_and(|(first, second)| Arc::ptr_eq(first, second)));
}

#[test]
fn a_full_reference_s_text_ends_before_the_bracket_that_opens_its_label() {
    let text = "[a \\] b][\\[c\\\\]\n\n[\\[c\\\\]: d\n";
    assert_eq!(
        found(text, &Options::new()),
        ["full 0..15 Some(1..7) d None Some(\"\\\\[c\\\\\\\\\")"]
    );
}

#[test]
fn an_image_is_read_as_a_link_is_after_its_mark() {
    let text = "![a](b \"t\") ![c][d] ![d][] ![d]\n\n[d]: e\n";
    assert_eq!(
        found(text, &Options::new()),
        [
            "inline! 0..11 Some(2..3) b Some(\"t\") None",
            "full! 12..19 Some(14..15) e None Some(\"d\")",
            "collapsed! 20..26 Some(22..23) e None Some(\"d\")",
            "shortcut! 27..31 Some(29..30) e None Some(\"d\")",
        ]
    );
}

#[test]
fn an_image_in_a_link_s_text_is_listed_after_the_link_and_a_link_in_a_link_alone() {
    assert_eq!(
        found("[![a](b)](c)\n", &Options::new()),
        [
            "inline 0..12 Some(1..8) c None None",
            "inline! 1..8 Some(3..4) b None None",
        ]
    );
    assert_eq!(
        found("[a [b](c) d](e)\n", &Options::new()),
        ["inline 3..9 Some(4..5) c None None"]
    );
}

#[test]
fn an_image_s_description_ends_at_the_one_bracket_its_destination_follows() {
    // The bracket in the code span is not followed by the destination.
    assert_eq!(
        found("![`]`a](b)\n", &Options::new()),
        ["inline! 0..10 Some(2..6) b None None"]
    );
    // With a link in the description, two brackets are.
    assert_eq!(
        found("![a [b](c)](d)\n", &Options::new()),
        ["inline! 0..14 None d None None"]
    );
}

#[test]
fn an_address_is_a_link_between_angle_brackets_and_bare_with_github_s_additions() {
    let text = "<https://a.b/c> <d@e.fg> www.h.com\n";
    let angled = [
        "autolink 0..15 Some(1..14) https://a.b/c None None",
        "autolink 16..24 Some(17..23) mailto:d@e.fg None None",
    ];
    assert_eq!(found(text, &Options::new()), angled);
    let mut both = angled.map(str::to_owned).to_vec();
    both.push("literal 25..34 Some(25..34) http://www.h.com None None".to_owned());
    assert_eq!(found(text, &Options::new().gfm()), both);
}

#[test]
fn code_and_html_hold_no_link_and_no_definition() {
    let text = "`[a](b)`\n\n```\n[c](d)\n\n[e]: f\n```\n\n    [g](h)\n\n<div>\n[i](j)\n</div>\n";
    assert_eq!(found(text, &Options::new()), Vec::<String>::new());
    assert_eq!(defined(text), Vec::<String>::new());
}

#[test]
fn a_place_is_in_bytes_whatever_the_characters_and_the_line_ends_are() {
    assert_eq!(
        found("é [ü](ö) ![日本](x)\r\n\r\n[a](b)\r\n", &Options::new()),
        [
            "inline 3..11 Some(4..6) ö None None",
            "inline! 12..24 Some(14..20) x None None",
            "inline 28..34 Some(29..30) b None None",
        ]
    );
}

#[test]
fn front_matter_and_a_footnote_hold_no_link() {
    let text = "---\na: \"[x](y)\"\n---\n[^a] [b](c)\n\n[^a]: d\n";
    let options = Options::new().gfm().front_matter();
    assert_eq!(
        found(text, &options),
        ["inline 25..31 Some(26..27) c None None"]
    );
    let linked = links(text, &options).expect("it is read");
    assert_eq!(linked.definitions(), Vec::<Definition>::new());
}

#[test]
fn a_text_that_is_refused_has_no_links() {
    let options = Options::new().limits(Limits::default().bytes(5));
    assert_eq!(found("[a](b", &options), Vec::<String>::new());
    let error = links("[a](b)", &options).expect_err("it is too long");
    assert_eq!(error.reason(), Kind::TooLarge { limit: 5 });
    assert_eq!(
        links("", &Options::new()).expect("it is read"),
        Linked::default()
    );
}

#[test]
fn each_kind_has_its_name_and_says_whether_it_is_a_reference_and_in_brackets() {
    let kinds = [
        (LinkKind::Inline, "inline", false, true),
        (LinkKind::Full, "full", true, true),
        (LinkKind::Collapsed, "collapsed", true, true),
        (LinkKind::Shortcut, "shortcut", true, true),
        (LinkKind::Autolink, "autolink", false, false),
        (LinkKind::Literal, "literal", false, false),
    ];
    for (kind, name, reference, bracketed) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.is_reference(), reference, "{name}");
        assert_eq!(kind.bracketed(), bracketed, "{name}");
    }
}

#[test]
fn neither_a_link_nor_a_definition_shows_where_it_leads() {
    let text = "[a][b]\n\n[b]: https://name:word@host \"title\"\n";
    let linked = links(text, &Options::new()).expect("it is read");
    assert_eq!(
        format!("{linked:?}"),
        "Linked { links: [Link { kind: Full, image: false, span: 0..6, .. }], \
         definitions: [Definition { span: 8..43, .. }] }"
    );
}

#[test]
fn a_node_that_is_no_link_or_has_no_place_has_none() {
    assert!(place("a", &text_node(0, 1)).is_none());
    assert!(place("[a](u)", &link_node(vec![text_node(1, 2)], None)).is_none());
    let unplaced = reference_node(ReferenceKind::Shortcut, "a", None);
    assert!(place("[a]", &unplaced).is_none());
}

#[test]
fn a_link_s_text_ends_at_the_first_bracket_after_what_it_holds() {
    let text = "[a]b](u)";
    // After its last node, wherever that is said to end.
    let held = place(text, &link_node(vec![text_node(1, 4)], Some(at(0, 8)))).expect("a link");
    assert_eq!(held.text(), Some(1..4));
    // After its own bracket, with no node, or a last one without a place.
    let empty = place(text, &link_node(Vec::new(), Some(at(0, 8)))).expect("a link");
    assert_eq!(empty.text(), Some(1..2));
    let unplaced = Node::Text(Text {
        value: String::new(),
        position: None,
    });
    let lost = place(
        text,
        &link_node(vec![text_node(1, 4), unplaced], Some(at(0, 8))),
    )
    .expect("a link");
    assert_eq!(lost.text(), Some(1..2));
    // With no bracket before its end, nowhere.
    let open = place(text, &link_node(vec![text_node(1, 4)], Some(at(0, 4)))).expect("a link");
    assert_eq!(open.text(), None);
    assert_eq!(open.brackets().next(), Some(0..4));
    assert_eq!(open.brackets().count(), 1);
    let past = place(text, &link_node(vec![text_node(1, 9)], Some(at(0, 8)))).expect("a link");
    assert_eq!(past.text(), None);
}

#[test]
fn a_text_that_would_end_before_it_starts_is_none() {
    let text = "[][b]";
    for (kind, span, expect) in [
        (ReferenceKind::Shortcut, at(0, 2), Some(1..1)),
        (ReferenceKind::Shortcut, at(0, 1), None),
        (ReferenceKind::Collapsed, at(0, 4), Some(1..1)),
        (ReferenceKind::Collapsed, at(0, 3), None),
        (ReferenceKind::Full, at(0, 5), Some(1..1)),
        (ReferenceKind::Full, at(0, 2), None),
        (ReferenceKind::Full, at(1, 2), None),
    ] {
        let node = reference_node(kind, "b", Some(span.clone()));
        let found = place(text, &node).expect("a reference");
        assert_eq!(found.text(), expect, "{kind:?} {span:?}");
    }
}

#[test]
fn a_reference_whose_label_no_definition_has_is_not_listed() {
    let root = Node::Paragraph(Paragraph {
        children: vec![reference_node(ReferenceKind::Shortcut, "a", Some(at(0, 3)))],
        position: Some(at(0, 3)),
    });
    assert_eq!(read("[a]", &root), Linked::default());
}

#[test]
fn the_brackets_of_an_image_are_each_one_its_destination_follows() {
    assert_eq!(resources(b"![a](b)", &(0..7)), [3]);
    assert_eq!(resources(b"x ![](b)](", &(2..8)), [4]);
    assert_eq!(resources(b"](![a]", &(2..6)), Vec::<usize>::new());
    assert_eq!(resources(b"![a](b)](c)", &(0..11)), [3, 7]);
    assert_eq!(resources(b"![a](b)", &(0..9)), Vec::<usize>::new());
}

#[test]
fn a_label_opens_at_the_last_bracket_no_backslash_escapes() {
    assert_eq!(before_label(b"[a][b]", &(0..6)), Some(2));
    assert_eq!(before_label(b"x [a][b]", &(2..8)), Some(4));
    assert_eq!(before_label(b"[a][\\[b]", &(0..8)), Some(2));
    assert_eq!(before_label(b"[a][\\\\[b]", &(0..9)), Some(5));
    assert_eq!(before_label(b"[a]", &(0..3)), None);
    assert_eq!(before_label(b"a]", &(0..2)), None);
    assert_eq!(before_label(b"[a][b]", &(0..7)), None);
}

#[test]
fn a_byte_is_escaped_behind_an_odd_number_of_backslashes() {
    assert!(!escaped(b"[", 0));
    assert!(escaped(b"\\[", 1));
    assert!(!escaped(b"\\\\[", 2));
    assert!(escaped(b"a\\\\\\[", 4));
    assert!(!escaped(b"\\a[", 2));
    assert!(!escaped(b"\\", 9));
}
