use super::*;
use crate::{Document, parse};

fn gfm() -> Options {
    Options::new().gfm()
}

fn mdx() -> Options {
    gfm().mdx()
}

fn read(text: &str, options: &Options) -> Document {
    parse(text, options).unwrap_or_else(|error| panic!("{text:?}: {error:?}"))
}

/// Each title in `text`, and each text, code, HTML and description, in the
/// order they are written.
fn held_in(text: &str, options: &Options) -> Vec<String> {
    let document = read(text, options);
    let mut found = Vec::new();
    tree::walk(document.tree(), |node, _| match node {
        Node::Text(text) => found.push(text.value.clone()),
        Node::Link(link) => found.extend(link.title.clone()),
        Node::Image(image) => {
            found.push(image.alt.clone());
            found.extend(image.title.clone());
        }
        Node::InlineCode(code) => found.push(code.value.clone()),
        Node::Html(html) => found.push(html.value.clone()),
        Node::MdxTextExpression(expression) => found.push(expression.value.clone()),
        Node::Break(_) => found.push("a break".to_owned()),
        _ => {}
    });
    found
}

/// Where `text` is refused as no one can tell what is a title in it.
fn unclear(text: &str, options: &Options) -> usize {
    let error = parse(text, options).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::UnclearTitle, "{text:?}");
    error.at()
}

/// Holds `text` to what the parser reads it as on its own, which it does
/// without stopping.
fn as_the_parser(text: &str, options: &Options) {
    let bare = markdown::to_mdast(text, &options.parser()).expect("it is read");
    assert_eq!(read(text, options).into_tree(), bare, "{text:?}");
}

/// What may be each title of `text`, as it is written with its marks.
fn written(text: &str) -> Vec<&str> {
    titles(text, &ending(text))
        .into_iter()
        .map(|title| &text[title.written.start..=title.written.end])
        .collect()
}

#[test]
fn a_title_is_read_without_the_blanks_that_end_a_line() {
    for (text, title) in [
        ("[a](b \"c \nd\")", "c\nd"),
        ("[a](b \"c\t\nd\")", "c\nd"),
        // Two spaces break no line of a title.
        ("[a](b \"c  \nd\")", "c\nd"),
        ("[a](b \"c \t \n \t d\")", "c\nd"),
        ("[a](b \"c \r\nd\")", "c\r\nd"),
        ("[a](b \"c \rd\")", "c\rd"),
        ("[a](b 'c \nd')", "c\nd"),
        ("[a](b (c \nd))", "c\nd"),
        ("[a](b (c ( \nd))", "c (\nd"),
        ("[a](<b c> \"c \nd\")", "c\nd"),
        ("[a](<b\\> c> \"c \nd\")", "c\nd"),
        ("[a](<b\\< c> \"c \nd\")", "c\nd"),
        ("[a](<b\\\\> \"c \nd\")", "c\nd"),
        ("[a](\nb\n\"c \nd\"\n)", "c\nd"),
        ("[a](\r\nb\r\n\"c \r\nd\"\r\n)", "c\r\nd"),
        ("[a](b \"c \nd \ne\")", "c\nd\ne"),
        ("[a](b \"c\nd \ne\")", "c\nd\ne"),
        ("[a](b \"c \n\")", "c\n"),
        ("[a](b \" \nd\")", "\nd"),
        ("[a](b \"c\\\" \nd\")", "c\"\nd"),
        ("[a](b \"c\\\\ \nd\")", "c\\\nd"),
        ("[a](b \"c\\ \nd\")", "c\\\nd"),
        ("[a](b \"c\\\n\\\" \nd\")", "c\\\n\"\nd"),
        ("[a](b \"c  d \ne  f\")", "c  d\ne  f"),
        ("> [a](b \"c \n> d\")", "c\nd"),
        ("> [a](b\n> \"c \n> d\")", "c\nd"),
        ("- [a](b \"c \n  d\")", "c\nd"),
        ("[a](b \"c \nd\")\n=", "c\nd"),
        ("[a\\\\](b \"c \nd\")", "c\nd"),
        // A line indented by four starts no block quote, so the `>` is the
        // destination.
        ("[a](\n    > \"c \nd\")", "c\nd"),
        ("[a](\n    >b \"c \nd\")", "c\nd"),
        // What may be a title within one is no other.
        ("[a](b \"c ](d 'e \nf') \ng\")", "c ](d 'e\nf')\ng"),
        // The backslash is the address's own.
        ("[http://a/\\](b \"c \nd\")", "c\nd"),
        ("[www.a.b/\\](b \"c \nd\")", "c\nd"),
        // Nothing in a title is read as MDX.
        ("[a](b \"c { \nd\")", "c {\nd"),
    ] {
        let found = held_in(text, &gfm());
        assert!(
            found.iter().any(|held| held == title),
            "{text:?}: {found:?}"
        );
        as_cut(text, &gfm());
    }
    assert_eq!(held_in("![a](b \"c \nd\")", &gfm()), ["a", "c\nd"]);
}

/// Holds the title of `text` to the one its author would have without the
/// blanks, which the parser reads on its own.
fn as_cut(text: &str, options: &Options) {
    let trimmed: String = text
        .split_inclusive(['\n', '\r'])
        .flat_map(|line| {
            let shown = line.trim_end_matches(['\n', '\r']);
            [shown.trim_end_matches([' ', '\t']), &line[shown.len()..]]
        })
        .collect();
    assert_eq!(
        held_in(text, options),
        held_in(&trimmed, options),
        "{text:?}"
    );
}

/// Where each link of `text` is and where it leads.
fn led(text: &str, options: &Options) -> Vec<(Range<usize>, String)> {
    let linked = crate::links(text, options).expect("it is read");
    let of = |link: &crate::Link| (link.span(), link.destination().to_owned());
    linked.links().iter().map(of).collect()
}

#[test]
fn a_label_is_read_without_the_blanks_that_end_a_line() {
    for (text, span) in [
        ("[x][a \nb]\n\n[a b]: u", 0..9),
        ("[x][a\t\nb]\n\n[a b]: u", 0..9),
        ("[x][a  \nb]\n\n[a b]: u", 0..10),
        ("[x][a \r\nb]\n\n[a b]: u", 0..10),
        ("[x][a \nb]\n\n[a \nb]: u", 0..9),
        ("[x][a \nb \nc]\n\n[a b c]: u", 0..12),
        ("[x][a\\] \nb]\n\n[a\\] b]: u", 0..11),
        ("![x][a \nb]\n\n[a b]: u", 0..10),
        ("[a b]: u\n\n- y [x][a \n  b]", 14..25),
        ("# y\n\n[x][a \nb]\n===\n\n[a b]: u", 5..14),
    ] {
        for options in [Options::new(), gfm(), mdx()] {
            assert_eq!(
                led(text, &options),
                [(span.clone(), "u".to_owned())],
                "{text:?}"
            );
        }
        as_cut(text, &gfm());
    }
}

#[test]
fn what_is_no_label_is_read_as_it_is_written() {
    for text in [
        // None is defined, or not this one.
        "[x][a  \nb]",
        "[x][a  \nb]\n\n[c]: u",
        // No label holds a bracket, and one in code is none.
        "[x][a [ \nb]\n\n[a b]: u",
        "`[x][a  \nb]`\n\n[a b]: u",
        // A link is in the text before it, so it is a link of its own.
        "[[y](z) x][a  \nb]\n\n[a b]: u",
        "[a  \nb][]\n\n[a b]: u",
    ] {
        as_the_parser(text, &gfm());
    }
    // One label is read, and the break of the other kept.
    let text = "[x][a \nb] [y][c  \nd]\n\n[a b]: u";
    let document = read(text, &gfm());
    let mut breaks = 0_usize;
    tree::walk(document.tree(), |node, _| {
        breaks += usize::from(matches!(node, Node::Break(_)));
    });
    assert_eq!(breaks, 1);
    assert_eq!(led(text, &gfm()), [(0..9, "u".to_owned())]);
}

#[test]
fn a_label_in_an_image_s_description_or_with_an_address_is_refused() {
    let text = "![p [x][a \nb]](c)\n\n[a b]: u";
    assert_eq!(unclear(text, &Options::new()), 6);
    // An email address is one only with GitHub's additions.
    let text = "![x][n@a.b\nc]\n\n[n@a.b c]: u";
    assert_eq!(unclear(text, &gfm()), 3);
    read(text, &Options::new());
    // A link's label is not searched for one, and none is a label where
    // nothing is defined.
    read("[x][n@a.b\nc]\n\n[n@a.b c]: u", &gfm());
    read("![x][n@a.b\nc]", &gfm());
}

#[test]
fn every_node_is_where_it_is_written() {
    let text = |end: &str| {
        format!(
            "x\n\n[a](b \"c{end}\nd{end}\ne\") f **g** {{h}} <I j={{k}} {{...l}} m=\"n\" o/>\n\n\
             <P q={{r}}>\n\n{{s}}\n\n</P>\n\nexport const t = 1\n"
        )
    };
    let untitled = |text: &str| {
        let mut root = read(text, &mdx()).into_tree();
        let mut pending = vec![&mut root];
        while let Some(node) = pending.pop() {
            if let Node::Link(link) = node {
                assert!(link.title.take().is_some());
            }
            pending.extend(node.children_mut().into_iter().flatten());
        }
        root
    };
    // The same text, where what ends each line is no blank.
    assert_eq!(untitled(&text(" \t")), untitled(&text("--")));
}

#[test]
fn what_is_no_title_is_read_as_it_is_written() {
    for text in [
        "`a \t\nb`",
        "`[a](b \"c \t\nd\")`",
        "x <i c='](b \"c \t\nd\")'>",
        "x  \n[a](b \"c\nd\")",
        "[a]: b \"c \nd\"\n\n[a]",
        "[a](b \"c \n\nd\")",
        // Nothing opens the bracket, and two spaces break the line.
        "a](b \"c \nd\")",
        "a](b \"c  \nd\")",
        "a](b \"c\\ \nd\")",
        "[a\\](b \"c  \nd\")",
        // An address written bare ends at the blank.
        "a](b \"http://c.d/e \nf\")",
        "a](b \"www.c.d \nf\")",
        "a](b \"c@d.e \nf\")",
        "http://a/\\](b \"c  \nd\")",
        // What follows a `|` is no table.
        "| a](b \"c | \n| d\")\n-|-",
        "a](b \"c | \n-|- \nd\")",
        // A bracket in a title, and a link's with another before it.
        "[a](b \"c ](d 'e\nf') \" g) ](h \"i  \nj\")",
        "[a](b (c ](d (e\nf)) g](h (i  \nj))",
        // Each of two line ends may be where a tag's name or value ends.
        "<a b=\"[x](y 'c\" \n d=')'>",
        "- a](b \"c  \n- d\")",
        "![a][b](c \"d  \ne\")\n\n[b]: f",
        "![a](b) ](c \"d  \ne\")",
        "](c \"d  \n![a](b)\")",
    ] {
        as_the_parser(text, &gfm());
    }
    for text in [
        "x {'](b \"c \t\nd\")'}",
        "x <i c='](b \"c \t\nd\")' e={'](b \"f \ng\")'} h {...'](b \"i \nj\")'}/>",
        "a](b \"{c \nd}\")",
    ] {
        as_the_parser(text, &mdx());
    }
}

#[test]
fn a_title_beside_what_is_none_is_read_and_the_other_kept() {
    for (text, held) in [
        (
            "x  \n[a](b \"c \nd\")",
            ["x", "a break", "c\nd", "a"].as_slice(),
        ),
        (
            "[a](b \"c  \nd\") e](f \"g  \nh\")",
            &["c\nd", "a", " e](f \"g", "a break", "h\")"],
        ),
        (
            "`](b \"c \t\nd\")` [a](b \"c  \nd\")",
            &["](b \"c \t\nd\")", " ", "c\nd", "a"],
        ),
        // Two end at one mark: the first is text, and the second a title.
        (
            "](b (c  \nd [e](f (g  \nh))",
            &["](b (c", "a break", "d ", "g\nh", "e"],
        ),
        // The first is the title, and the second is in it.
        ("[e](b (c  \nd ](f (g  \nh))", &["c\nd ](f (g\nh", "e"]),
        // A link without a word.
        (
            "[](b \"c  \nd\") e](f \"g  \nh\")",
            &["c\nd", " e](f \"g", "a break", "h\")"],
        ),
        // The image is in the link, and its own title is not the link's.
        (
            "[![a](b \"c  \nd\")](e \"f  \ng\") h](i \"j  \nk\")",
            &["f\ng", "a", "c\nd", " h](i \"j", "a break", "k\")"],
        ),
    ] {
        assert_eq!(held_in(text, &gfm()), held, "{text:?}");
    }
}

#[test]
fn a_second_parse_s_nodes_are_where_they_are_written() {
    let text = "[a](b \"c \nd\") e](f \"g  \nh\") **i**";
    let mut strong = None;
    tree::walk(read(text, &gfm()).tree(), |node, _| {
        if matches!(node, Node::Strong(_)) {
            strong = span(node);
        }
    });
    assert_eq!(strong, text.find("**").map(|at| at..text.len()));
}

#[test]
fn a_text_is_parsed_again_only_where_something_is_no_title() {
    let options = gfm();
    let parser = || options.parser();
    for (text, first, second) in [
        ("[a](b \"c\nd\")", "[a](b \"c\nd\")", None),
        ("[a](b \"c \nd\")", "[a](b \"c\nd\")", None),
        (
            "[a](b \"c \nd\") ](e \"f \ng\")",
            "[a](b \"c\nd\") ](e \"f\ng\")",
            Some("[a](b \"c\nd\") ](e \"f \ng\")"),
        ),
    ] {
        let titles = Titles::find(text, &parser, &options).expect("it is clear");
        let cut = titles.cut();
        assert_eq!(cut.text(), first);
        // What holds no such blank is nothing to look at again.
        assert_eq!(titles.found.is_empty(), first == text, "{text:?}");
        let root = parsed(cut.text(), &parser, &options).expect("it is read");
        let told = titles.told(&root, &cut).expect("it is clear");
        assert_eq!(told.as_ref().map(Cut::text), second, "{text:?}");
    }
}

#[test]
fn a_title_in_an_image_s_description_is_refused() {
    for (text, at) in [
        ("![[a](b \"c \nd\")](e)", 4),
        ("x ![`](b \"c \nd\")`](e \"f\")", 5),
        ("![[a](b \"c \nd\")][e]\n\n[e]: f", 4),
        ("![a\\](b \"c \nd\")]\n\n[a\\](b \"c \nd\")]: f", 4),
        // The image has no title, and the one that ends where it does is in
        // its description.
        ("![`](b 'c \nd` ](e')", 3),
        // Either bracket may end the description.
        ("![a](b (c \nd ](e (f))", 3),
        ("![a](b (c \nd ](e (f \ng))", 3),
        // The first of two.
        ("![[a](b \"c \nd\")](e) ![[a](b \"c \nd\")](e)", 4),
    ] {
        assert_eq!(unclear(text, &Options::new()), at, "{text:?}");
    }
    for text in [
        // None has a blank before a line end, or none is in the description.
        "![[a](b \"c\nd\")](e)",
        "![a](b (c ](e (f\ng))",
        "![a](b \"c ](d 'e \nf') \ng\")",
        "![a](b) [c](d \"e \nf\")",
        "[c](d \"e \nf\") ![a](b \"g \nh\")",
        "[c](d (e \n![a](b (g \nh))",
        "![a ](b \"c ](d) \ne\")",
        // The one in the description has no such blank, and another has.
        "![[a](b \"c\")](e) [f](g \"h \ni\")",
        // What may be one has such a blank, and ends past the image.
        "![`](b \"c` ](d) e \nf\")",
    ] {
        read(text, &Options::new());
    }
}

#[test]
fn a_label_that_is_one_only_without_blanks_is_refused() {
    let text = |before: &str, label: &str, length: usize| {
        let title = "http://x/\\](b \"c \nd\")";
        let filler = "e".repeat(length - title.len());
        format!("{before}{label}{title}{filler}]\n\n[a]: f")
    };
    // The parser reads a label of 999 bytes, and none of 1,000.
    for (before, label, at) in [
        ("[a]", "[", 3),
        // The bracket may be an address's own, and the widest counts.
        ("", "\\[", 1),
        ("", "\\[\\[", 1),
        ("", "[\\[", 0),
        ("[", "\\\\[", 3),
    ] {
        let inner = label.rfind('[').map_or(0, |last| last + before.len() - at);
        assert!(
            titled(&text(before, label, MOST_LABEL_BYTES - inner)),
            "{label:?}"
        );
        let refused = text(before, label, MOST_LABEL_BYTES + 1 - inner);
        assert_eq!(unclear(&refused, &gfm()), at, "{label:?}");
    }
    let long = "e".repeat(MOST_LABEL_BYTES + 1);
    for text in [
        // It holds no blank that may be left out.
        format!("[a](b \"c \nd\") [{long}]"),
        format!("[{long}] [a](b \"c \nd\")"),
        format!("[{long} \n] [a](b \"c \nd\")"),
        // Another bracket opens the label, or closes the one before.
        format!("[{long}[a](b \"c \nd\")"),
        format!("[a]{long}](b \"c \nd\")"),
        // No bracket closes it.
        format!("[a\\](b \"c \nd\"){long}"),
        // It ends behind a backslash that is escaped itself.
        format!("[a\\\\](b \"c \nd\"){long}]"),
    ] {
        read(&text, &gfm());
    }
}

/// Whether `text` is read, and not refused.
fn titled(text: &str) -> bool {
    parse(text, &gfm()).is_ok()
}

#[test]
fn an_address_in_an_image_s_title_over_two_lines_is_refused() {
    for (text, at) in [
        ("![a](b \"c\n(d@e.f\")", 3),
        ("![a](b \"c@d.e\nf\")", 3),
        ("x\n\n![a](b \"c\rd+@e.f\")", 6),
        ("![a](b \"c\nd_@e.f\")", 3),
        ("![a](b \"c\nd.@e.f\")", 3),
        ("![a](b \"c\nd-@e.f\")", 3),
        // What may be the image's, as no one looks further.
        ("![a](b) [c](d \"e\nf@g.h\")", 10),
    ] {
        assert_eq!(unclear(text, &gfm()), at, "{text:?}");
        // Addresses written bare are GitHub's.
        read(text, &Options::new());
    }
    for text in [
        "![a](b \"c (d@e.f)\")",
        "![a](b \"c\n(d\") e@f.g",
        "![a](b \"c\n@d\") ",
        "![a](b \"c\n\\@d.e\") ",
        "[a](b \"c\n(d@e.f\")",
        "[a](b \"c \n(d@e.f\")",
        // The image is of another paragraph, or after the title.
        "![a](b)\n\n[a](b \"c\n(d@e.f\")",
        "[a](b \"c\n(d@e.f\") ![a](b)",
        "    ![a](b \"c\n    (d@e.f\")",
    ] {
        read(text, &gfm());
    }
}

#[test]
fn what_may_be_a_title_follows_a_bracket_a_destination_and_a_blank() {
    for (text, found) in [
        ("[a](b \"c\")", ["\"c\""].as_slice()),
        ("a](b 'c' ) ](d (e) )", &["'c'", "(e)"]),
        (
            "](b \"c\\\\\") ](b \"c\\\"d\")",
            &["\"c\\\\\"", "\"c\\\"d\""],
        ),
        // The bracket is escaped, and may be a link's yet.
        ("[a\\](b \"c\")", &["\"c\""]),
        // A `>` may be a block quote's or the destination.
        ("](\n> \"c\")", &["\"c\""]),
        ("](\n> \"c \"d\")", &["\"d\""]),
        ("](\n> (c (d))", &["(c (d)", "(d)"]),
        ("](\nb (c)", &[]),
        ("](\nb (c))", &["(c)"]),
        // No blank before the mark, no mark, and no destination.
        ("](<b>\"c\")", &[]),
        ("](b c)", &[]),
        ("](b c))", &[]),
        ("](\"c\")", &[]),
        ("](\"c \"d\")", &["\"d\""]),
        ("](b", &[]),
        ("](<b", &[]),
        ("](<b \"c\")", &[]),
        ("](<b \nc> \"c\")", &[]),
        ("](<b \rc> \"c\")", &[]),
        ("](<b <c> \"c\")", &[]),
        ("](<b \\<c> \"c\")", &["\"c\""]),
        ("](<b \\>c> \"c\")", &["\"c\""]),
        ("](<b \\\\> \"c\")", &["\"c\""]),
        // Not closed, or not where the link closes.
        ("](b \"c)", &[]),
        ("](b \"c\" e)", &[]),
        ("](b \"c\"", &[]),
        // Two line ends are a blank line.
        ("](b\n\n\"c\")", &[]),
        ("](b\r\n\"c\"\r\n)", &["\"c\""]),
        // What one blank and one mark end, and what they do not.
        ("](](b (c)) ](d (e))", &["(c)", "(c)", "(e)"]),
        ("](b (](c (d))", &["(](c (d)", "(d)"]),
        ("](b (](c (d)", &[]),
        // The mark of the second is before that of the first.
        ("](<](b 'c')> 'd')", &["'d'", "'c'"]),
    ] {
        assert_eq!(written(text), found, "{text:?}");
    }
}

#[test]
fn what_was_read_is_not_read_again() {
    // What is known says other than the bytes do, so its answer is seen.
    let bytes = b"](b (c) ) (d";
    let mut read = Read {
        destination: 2..6,
        mark: Some(9),
        ..Read::default()
    };
    assert_eq!(read.opened(bytes, 2), [None, Some(9)]);
    assert_eq!(read.opened(bytes, 6), [None, None]);
    let mut read = Read {
        paren: Closed {
            read: 4..8,
            end: Some(9),
        },
        ..Read::default()
    };
    assert_eq!(read.closed(bytes, 4), Some((8, 9)));
    assert_eq!(read.closed(bytes, 10), None);
    assert_eq!(read.closed(bytes, 4), Some((6, 9)));
    assert_eq!(read.closed(bytes, bytes.len()), None);
}

#[test]
fn the_blanks_that_end_each_line_are_found() {
    let blanks = ending(" a \n\t \r\nb\rc \t\r \nd ");
    assert_eq!(blanks, [2..3, 4..6, 11..13, 14..15]);
}

#[test]
fn what_is_in_a_range_is_told_by_its_ends() {
    let sorted = [1, 3, 5];
    for (range, found) in [(1..5, 0..2), (2..6, 1..3), (4..5, 2..2), (0..1, 0..0)] {
        assert_eq!(numbers(&sorted, |at| *at, &range), found, "{range:?}");
    }
}

#[test]
fn each_blank_is_left_out_once_whichever_titles_overlap() {
    let text = "a \nb \nc \nd \ne";
    let title = |blanks| Title {
        label: 0,
        end: 0,
        written: 0..0,
        blanks,
    };
    let titles = Titles {
        text,
        blanks: ending(text),
        found: [1..4, 0..1, 2..3, 3..4].map(title).to_vec(),
        carets: Vec::new(),
    };
    let cut = titles.cut();
    assert_eq!(cut.text(), "a\nb\nc\nd\ne");
    // A byte after what is left out, and the line end that is straight
    // after it, are where they are written; what ends there ends before.
    assert_eq!([0, 1, 2, 3, 8].map(|at| cut.place(at)), [0, 2, 3, 5, 12]);
    assert_eq!(cut.written(&(0..1)), 0..1);
    assert_eq!(cut.written(&(0..3)), 0..4);
    assert_eq!(cut.written(&(1..2)), 2..3);
}

#[test]
fn what_is_refused_is_where_it_is_written() {
    for (text, kind, at) in [
        ("[a](b \"c \nd\")\n\n<X>\n", Kind::Syntax, 19),
        ("[a](b \"c \nd\") </X>", Kind::Syntax, 15),
        ("[a](b \"c \nd\") [<X>a](b)</X>", Kind::Crossing, 15),
    ] {
        let error = parse(text, &mdx()).expect_err("it is refused");
        assert_eq!((error.reason(), error.at()), (kind, at), "{text:?}");
    }
}

#[test]
fn a_link_that_starts_with_a_caret_and_an_image_is_read() {
    for (text, held) in [
        ("[^![a](b)](c)", ["^", "a"].as_slice()),
        ("[^![]()]()", &["^", ""]),
        ("[^![a](b) d](c)", &["^", "a", " d"]),
        ("[^![a][r]][r]\n\n[r]: u", &["^"]),
        ("# [^![a](b)](c)", &["^", "a"]),
        ("|a|\n|-|\n|[^![b](c)](d)|", &["a", "^", "b"]),
        // No image starts, and the `^` is text all the same.
        ("[^![]]()", &["^![]"]),
        // The `!` before it starts no image.
        ("x![^![a](b)](c)", &["x!", "^", "a"]),
        ("%[^![a](b)](c)", &["%", "^", "a"]),
        ("[^![^![a](b)](c)](d)", &["[^!", "^", "a", "](d)"]),
        // Beside what is code, and what is no link.
        (
            "`![^![` [^![a](b)](c) [^![a](b) d",
            &["![^![", " ", "^", "a", " [^", "a", " d"],
        ),
        // With a title whose blanks are left out.
        (
            "[a](b \"c \nd\") [^![a](b)](c)",
            &["c\nd", "a", " ", "^", "a"],
        ),
        ("[^![a](b \"c \nd\")](c)", &["^", "a", "c\nd"]),
    ] {
        assert_eq!(held_in(text, &gfm()), held, "{text:?}");
    }
    let places = |text: &str| {
        let mut found = Vec::new();
        tree::walk(read(text, &gfm()).tree(), |node, _| {
            found.push(node.position().cloned());
        });
        found
    };
    // Where nothing stands for the `^`, each node is at the same place.
    assert_eq!(places("x![^![a](b)](c)\td"), places("x-[-![a](b)](c)\td"));
    // Without footnotes, nothing is handed over as another mark.
    as_the_parser("[^![a](b)](c)", &Options::new());
}

#[test]
fn what_stands_for_a_caret_is_told_of_each() {
    for (text, found, as_handed) in [
        ("[^![a", [1].as_slice(), "[%![a"),
        ("x![^![a [^![", &[3, 9], "x%[%![a [%!["),
        ("[^![^![", &[4], "[^%[%!["),
        ("^![ [^!a [^ ![ [a![", &[], "^![ [^!a [^ ![ [a!["),
    ] {
        let carets = carets(text);
        assert_eq!(carets, found, "{text:?}");
        assert_eq!(marked(text, &carets), as_handed);
    }
    let options = gfm();
    let parser = || options.parser();
    let text = "`[^![` [^![a](b)](c)";
    let titles = Titles::find(text, &parser, &options).expect("it is clear");
    let cut = titles.cut();
    let root = parsed(cut.text(), &parser, &options).expect("it is read");
    let told = titles.told(&root, &cut).expect("it is clear");
    assert_eq!(told.as_ref().map(Cut::text), Some("`[^![` [%![a](b)](c)"));
    // In a code block nothing stands for one.
    let text = "~~~\n[^![a](b)](c)\n~~~";
    let titles = Titles::find(text, &parser, &options).expect("it is clear");
    assert_eq!(titles.cut().text(), text);
}

#[test]
fn a_link_in_an_image_s_description_that_starts_with_an_image_is_refused() {
    for (text, at) in [
        ("![[^![a](b)](c)](d)", 2),
        ("x ![e [^![a](b)](c)][r]\n\n[r]: u", 6),
        // What it shows could be another's, or none's.
        ("![`[^![` [^![a](b)![](c)](e)](d)", 3),
        ("![&#91;&#91; [^![a](b)](c)](d)", 13),
    ] {
        let error = parse(text, &gfm()).expect_err("it is refused");
        assert_eq!(
            (error.reason(), error.at()),
            (Kind::UnclearLink, at),
            "{text:?}"
        );
    }
    assert_eq!(held_in("![`[^![`](a)", &gfm()), ["[^![",]);
    assert_eq!(held_in("![a](b) `[^![`", &gfm()), ["a", " ", "[^!["]);
}
