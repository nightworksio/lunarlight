use markdown::mdast::Node;

use super::*;
use crate::{Language, Limits};

/// Every combination of the syntaxes and front matter.
fn every() -> Vec<Options> {
    let mut all = Vec::new();
    for gfm in [false, true] {
        for mdx in [false, true] {
            for front in [false, true] {
                let mut options = Options::new();
                if gfm {
                    options = options.gfm();
                }
                if mdx {
                    options = options.mdx();
                }
                if front {
                    options = options.front_matter();
                }
                all.push(options);
            }
        }
    }
    all
}

/// The kind and the place of each node, in the order they are written.
fn nodes(text: &str, options: &Options) -> Vec<String> {
    let document = parse(text, options).expect("it is read");
    let mut found = Vec::new();
    tree::walk(document.tree(), |node, depth| {
        let at = tree::span(node).expect("every node has a place");
        let kind = format!("{node:?}");
        let kind = kind.split(['(', ' ']).next().unwrap_or_default().to_owned();
        found.push(format!("{depth} {kind} {}..{}", at.start, at.end));
    });
    found
}

#[test]
fn each_syntax_reads_what_it_has() {
    let text = "| a |\n|---|\n\n<b>c</b> ~d~\n";
    assert_eq!(
        nodes(text, &Options::new()),
        [
            "1 Root 0..26",
            "2 Paragraph 0..11",
            "3 Text 0..11",
            "2 Paragraph 13..25",
            "3 Html 13..16",
            "3 Text 16..17",
            "3 Html 17..21",
            "3 Text 21..25",
        ]
    );
    assert_eq!(
        nodes(text, &Options::new().gfm()),
        [
            "1 Root 0..26",
            "2 Table 0..11",
            "3 TableRow 0..5",
            "4 TableCell 0..5",
            "5 Text 2..3",
            "2 Paragraph 13..25",
            "3 Html 13..16",
            "3 Text 16..17",
            "3 Html 17..21",
            "3 Text 21..22",
            "3 Delete 22..25",
            "4 Text 23..24",
        ]
    );
    assert_eq!(
        nodes("<b>c</b> {d}\n\nimport e from 'f'\n", &Options::new().mdx()),
        [
            "1 Root 0..32",
            "2 Paragraph 0..12",
            "3 MdxJsxTextElement 0..8",
            "4 Text 3..4",
            "3 Text 8..9",
            "3 MdxTextExpression 9..12",
            "2 MdxjsEsm 14..31",
        ]
    );
}

#[test]
fn an_import_or_export_that_goes_on_to_the_end_is_refused() {
    let error =
        parse("export const a = {\n\nb\n", &Options::new().mdx()).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::Syntax);
    assert_eq!(error.rule(), Some("unexpected-eof"));
}

#[test]
fn front_matter_is_read_only_when_asked_for() {
    let text = "---\ntitle: a\n---\n# b\n";
    let without = parse(text, &Options::new()).expect("it is read");
    assert_eq!(without.front_matter(), None);
    let Node::Root(root) = without.tree() else {
        panic!("a tree has a root");
    };
    assert!(matches!(
        root.children.first(),
        Some(Node::ThematicBreak(_))
    ));

    let with = parse(text, &Options::new().front_matter()).expect("it is read");
    let front = with.front_matter().expect("it is found");
    assert_eq!(front.language(), Language::Yaml);
    assert_eq!(front.whole(), 0..16);
    assert_eq!(
        nodes(text, &Options::new().front_matter()),
        ["1 Root 0..21", "2 Heading 17..20", "3 Text 19..20"]
    );
    assert_eq!(with.clone().into_tree(), *with.tree());
}

#[test]
fn every_offset_is_where_the_node_is_written() {
    // Characters of two, three and four bytes, in the front matter and
    // after it, with every kind of line end.
    let text = "\u{feff}+++\r\ntitle = \"é€😀\"\r+++\n# Kop é\r\n\n€ *😀* [a](b)\n";
    for options in every() {
        let document = parse(text, &options).expect("it is read");
        tree::walk(document.tree(), |node, _| {
            let at = tree::span(node).expect("every node has a place");
            assert!(at.start <= at.end && at.end <= text.len(), "{at:?}");
            assert!(text.is_char_boundary(at.start), "{at:?}");
            assert!(text.is_char_boundary(at.end), "{at:?}");
            if let Node::Text(written) = node {
                assert_eq!(text.get(at).expect("it is in the text"), written.value);
            }
        });
    }
}

#[test]
fn a_list_after_a_fence_that_is_never_closed_is_read() {
    // The parser's own front matter stops the process on these.
    for text in ["---\n\n-", "---\na\n- b", "+++\n\n-", "---\n\n- a\n\n- b\n"] {
        for options in every() {
            let document = parse(text, &options).expect("it is read");
            assert_eq!(document.front_matter(), None, "{text:?}");
        }
    }
}

#[test]
fn what_would_stop_the_process_is_refused_in_every_syntax_that_reads_it() {
    for text in [
        "[<X>a](b)</X>\n",
        "<X>[a</X>](b)\n",
        "[a<X>](b)</X>\n",
        "[<X>a](</X>)\n",
        "<X>![a</X>](b)\n",
        "[a<X c=\"[\">](d)</X>\n",
        "[a<X b={\"]\"}>](c)</X>\n",
    ] {
        for options in every() {
            match parse(text, &options) {
                Ok(_) => assert!(!options.mdx, "{text:?} is read as MDX"),
                Err(error) => {
                    assert!(options.mdx, "{text:?} is refused without MDX");
                    assert_eq!(error.reason(), Kind::Crossing, "{text:?}");
                }
            }
        }
    }
}

#[test]
fn an_element_open_where_a_heading_ends_is_refused_in_every_syntax_that_reads_it() {
    for text in ["# <X>a #\n", "<X>a\n===\n", "<X>1]\"\n=", "- <X>a\n  ---\n"] {
        for options in every() {
            match parse(text, &options) {
                Ok(_) => assert!(!options.mdx, "{text:?} is read as MDX"),
                Err(error) => {
                    assert!(options.mdx, "{text:?} is refused without MDX");
                    assert_eq!(error.reason(), Kind::Syntax, "{text:?}");
                }
            }
        }
    }
}

#[test]
fn mdx_that_is_not_whole_is_refused_with_its_rule() {
    let error = parse("a\n\n<X>\n", &Options::new().mdx()).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::Syntax);
    assert_eq!(error.at(), 7);
    assert_eq!(error.line(), 4);
    assert_eq!(error.rule(), Some("end-tag-mismatch"));
}

#[test]
fn a_text_longer_than_the_limit_is_refused_before_it_is_read() {
    let options = Options::new()
        .mdx()
        .limits(Limits::default().bytes(4).depth(128));
    assert!(parse("<X>", &options).is_err_and(|error| error.reason() == Kind::Syntax));
    let error = parse("a\nbcd", &options).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::TooLarge { limit: 4 });
    assert_eq!(error.at(), 4);
    assert_eq!(error.line(), 2);
}

#[test]
fn a_tree_deeper_than_the_limit_is_refused() {
    let text = "*a **b** c*\n";
    let options = |depth| Options::new().limits(Limits::default().bytes(1024).depth(depth));
    assert!(parse(text, &options(5)).is_ok());
    let error = parse(text, &options(4)).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::TooDeep { limit: 4 });
    assert_eq!(error.at(), 5);
    // A line that opens more containers than the depth is refused before
    // the parse.
    let error = parse("> > > > > a\n", &options(4)).expect_err("it is refused");
    assert_eq!(error.at(), 0);
}

#[test]
fn a_tree_as_deep_as_the_text_is_long_is_refused_without_overflowing_the_stack() {
    let text = format!("{}a{}", "*".repeat(5_000), "*".repeat(5_000));
    let options = Options::new().limits(Limits::default().bytes(1 << 20).depth(128));
    // A thread with a small stack, where a recursive walk or drop would
    // overflow it.
    let refused = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || parse(&text, &options).map(|_| ()))
        .expect("a thread starts")
        .join()
        .expect("it does not panic");
    assert_eq!(
        refused.expect_err("it is refused").reason(),
        Kind::TooDeep { limit: 128 }
    );
}

#[test]
fn markdown_the_parser_stops_on_is_refused_whatever_it_is_read_as() {
    for options in every() {
        let error = parse("a\n\n1. ~~~\n-", &options).expect_err("it is refused");
        assert_eq!(
            (error.reason(), error.at(), error.line(), error.rule()),
            (Kind::OpenBlock, 10, 4, None)
        );
        let error = parse("[a]: b\n---\ntext\n---", &options).expect_err("it is refused");
        assert_eq!(
            (error.reason(), error.at(), error.line(), error.rule()),
            (Kind::LooseUnderline, 7, 2, None)
        );
        // The fence closed, and a blank line after the first underline.
        assert!(parse("a\n\n1. ~~~\n   ~~~\n-", &options).is_ok());
        assert!(parse("[a]: b\n---\n\ntext\n---", &options).is_ok());
    }
}

#[test]
fn a_container_opened_after_a_table_on_the_last_line_is_refused_with_tables() {
    // What the fuzz target found: the parser takes `><` for a row of the
    // table, inside the block quote, and stops the process on it.
    let text = "<1. ~~~\n-|\n><";
    for options in every() {
        match parse(text, &options) {
            Ok(_) => assert!(!options.gfm, "{options:?}"),
            Err(error) if options.gfm => assert_eq!(
                (error.reason(), error.at(), error.line()),
                (Kind::UnendedTable, 11, 3)
            ),
            // MDX reads `<1` as a tag with no name.
            Err(error) => assert_eq!(error.reason(), Kind::Syntax, "{options:?}"),
        }
    }
    assert!(parse("a\n-|\n><\n", &Options::new().gfm()).is_ok());
}

#[test]
fn the_lines_of_front_matter_are_no_underline_and_hold_no_list() {
    let front = Options::new().front_matter();
    let text = "---\na: b\n---\ntext\n---\n";
    assert_eq!(
        nodes(text, &front),
        ["1 Root 0..22", "2 Heading 13..21", "3 Text 13..17"]
    );
    // What follows it is held to the same as any text, where it is.
    let error = parse("---\na: b\n---\n1. ~~~\n-", &front).expect_err("it is refused");
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (Kind::OpenBlock, 20, 5)
    );
    let text = "---\na: b\n---\n[a]: b\n=\nt\n=";
    let error = parse(text, &front).expect_err("it is refused");
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (Kind::LooseUnderline, 20, 5)
    );
}
