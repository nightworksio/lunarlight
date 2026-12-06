use super::*;
use crate::{Options, parse};

fn commonmark() -> Constructs {
    Options::new().parser().constructs
}

fn gfm() -> Constructs {
    Options::new().gfm().parser().constructs
}

fn mdx() -> Constructs {
    Options::new().mdx().parser().constructs
}

/// What the lines of `text` say, read as `CommonMark`.
fn found(text: &str) -> Option<usize> {
    candidate(text, &commonmark())
}

/// Where `text` is refused, read as `options` say.
fn refused(text: &str, options: &Options) -> usize {
    let error = open(text, options.parser()).expect_err(text);
    assert_eq!(error.reason(), Kind::OpenBlock, "{text:?}");
    error.at()
}

/// Where line `number` of `text` starts, the first being one.
fn line(text: &str, number: usize) -> usize {
    text.split_inclusive('\n')
        .take(number.saturating_sub(1))
        .map(str::len)
        .sum()
}

/// Where the last line of `text` starts.
fn last_line(text: &str) -> usize {
    line(text, text.lines().count())
}

/// That the lines of `text`, read as `CommonMark`, say a list item at line
/// `number` could end an open block, and none before it.
fn shown(text: &str, number: usize) {
    assert_eq!(found(text), Some(line(text, number)), "{text:?}");
}

/// That they say no list item could.
fn clear(text: &str) {
    assert_eq!(found(text), None, "{text:?}");
}

#[test]
fn an_item_of_the_other_kind_that_ends_an_open_block_is_refused() {
    for text in [
        "1. ~~~\n-",
        "- ~~~\n1.",
        "1. ```\n- a",
        "1) ~~~~\n+ a\n",
        " 1. ~~~\n-",
        "1. ~~~\n  -",
        "1. ~~~\n\n-",
        "1. ~~~\n   code\n\n-",
        "1. a\n   ~~~\n-",
        "1. a\n\n   ```rust\n   code\n- b",
        "a\n1. ~~~\n-",
        "1. > ~~~\n-",
        "1. - ~~~\n-",
        "- - ~~~\n1.",
        "-\t~~~\n1.",
        "1. <!--\n-",
        "1. <!-- a\n   b\n-",
        "1. <?x\n-",
        "1. <!X\n-",
        "1. <![CDATA[\n-",
        "1. <script>\n-",
        "1. <pre>\n-",
        "1. <STYLE\n-",
        "1. <textarea>\n-",
    ] {
        for options in [Options::new(), Options::new().gfm()] {
            assert_eq!(refused(text, &options), last_line(text), "{text:?}");
            let error = parse(text, &options).expect_err("it is refused");
            assert_eq!(error.reason(), Kind::OpenBlock, "{text:?}");
            assert_eq!(error.at(), last_line(text), "{text:?}");
        }
    }
}

#[test]
fn the_error_is_at_the_first_line_that_could_end_a_block() {
    // The second line ends the fenced block in a list of its own kind,
    // which the parser reads. The fourth ends the one after it.
    let text = "- ~~~\n- a\n  ~~~\n1.";
    assert_eq!(refused(text, &Options::new()), 6);
}

#[test]
fn mdx_has_no_html_block_to_leave_open() {
    let mdx = Options::new().mdx();
    assert_eq!(refused("1. ~~~\n-", &mdx), 7);
    assert_eq!(refused("- ```\n1. a", &mdx.gfm()), 6);
    assert_eq!(candidate("1. <!--\n-", &mdx.parser().constructs), None);
}

#[test]
fn what_the_parser_reads_is_read() {
    for text in [
        // An item of the same kind of list.
        "1. ~~~\n2.",
        "1. ~~~\n1)",
        "- ~~~\n*",
        // An item within the block, which is code.
        "1. ~~~\n   -",
        "1. ~~~\n   - a\n   ~~~\n-",
        // A block that is closed, or that a line of text ends.
        "1. ~~~\n   ~~~\n-",
        "1. ~~~\nx\n-",
        "1. <!-- a -->\n-",
        "1. <!--\n   -->\n-",
        // An HTML block that a blank line ends.
        "1. <div>\n-",
        // A line that is no list item.
        "1. ~~~\n***",
        "1. ~~~\n# a",
        "1. ~~~\n>",
        // An item after a block quote's mark or an item's indent, which
        // is between the two.
        "> 1. ~~~\n> -",
        "- 1. ~~~\n  -",
        // A list between two of the other kind.
        "1. ~~~\n- ~~~\n1.",
    ] {
        for options in [Options::new(), Options::new().gfm()] {
            assert!(open(text, options.parser()).is_ok(), "{text:?}");
            assert!(parse(text, &options).is_ok(), "{text:?}");
        }
    }
}

#[test]
fn a_text_the_parser_refuses_is_left_for_it_to_refuse() {
    let mdx = Options::new().mdx();
    let text = "1. ~~~\n- {";
    assert_eq!(candidate(text, &mdx.parser().constructs), Some(7));
    assert!(open(text, mdx.parser()).is_ok());
    let error = parse(text, &mdx).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::Syntax);
}

#[test]
fn a_document_with_no_list_item_is_no_candidate() {
    clear("");
    clear("~~~\n- a\n");
    clear("- a\n- b\n1. c\n");
    let without = Constructs {
        list_item: false,
        ..commonmark()
    };
    assert_eq!(candidate("1. ~~~\n-", &without), None);
    let unfenced = Constructs {
        code_fenced: false,
        ..commonmark()
    };
    assert_eq!(candidate("1. ~~~\n-", &unfenced), None);
    shown("1. ~~~\n-", 2);
}

#[test]
fn a_fence_alone_on_its_line_is_open_until_its_closing_fence() {
    // Every line that starts as the fence's line does is code.
    clear("1. a\n   ~~~\n   - x\n   ~~~\n2. b\n");
    clear("1. a\n   ~~~\n\n     - x\n\n   ~~~\n2. b\n");
    shown("1. a\n   ~~~\n   - x\n2. b\n", 4);
    // A closing fence is as long as the opening one, of its character,
    // with nothing but spaces after it.
    clear("1. a\n   ~~~\n   ~~~~ \t\n2. b\n");
    shown("1. a\n   ~~~~\n   ~~~\n2. b\n", 4);
    shown("1. a\n   ~~~\n   ```\n2. b\n", 4);
    shown("1. a\n   ~~~\n   ~~~ x\n2. b\n", 4);
    clear("1. a\n   ```\n   ```\n2. b\n");
}

#[test]
fn a_closing_fence_indented_further_may_be_code() {
    shown("1. a\n   ~~~\n    ~~~\n2. b\n", 4);
    shown("1. a\n   ~~~\n   \t~~~\n2. b\n", 4);
}

#[test]
fn a_line_that_starts_otherwise_may_end_the_fence() {
    // The third line may leave the list item, and the fourth may then
    // open a block rather than close one.
    shown("1. a\n   ~~~\nb\n   ~~~\n2. c\n", 5);
    shown("1. a\n   ~~~\n  b\n   ~~~\n2. c\n", 5);
}

#[test]
fn a_fence_in_a_block_quote_is_open_while_each_line_starts_with_its_mark() {
    clear("- a\n\n> ~~~\n> - b\n> ~~~\n- c\n");
    clear(">~~~\n> - b\n");
    // A blank line ends the block quote, and the fence with it: the fence
    // after it opens a block, which the last line ends.
    let text = "- a\n  > ~~~\n\n  > ~~~\n1.";
    shown(text, 5);
    assert_eq!(refused(text, &Options::new()), line(text, 5));
    clear("- a\n  > ~~~\n  > ~~~\n1.");
    // A tab before the fence is as a `>` is: its column is not told.
    shown("\t~~~\n\n\t- b\n", 3);
    clear("\t~~~\n\t- b\n");
}

#[test]
fn a_fence_after_a_marker_may_be_open_from_then_on() {
    // The closing fence may be an opening one, in a block that the item's
    // first line did not open.
    shown("- ~~~\n  ~~~\n- b\n", 3);
    // An item at the fence's column or further in is within what holds
    // the fence.
    clear("- ~~~\n  ~~~\n  - b\n");
    clear("- ~~~\n  ~~~\n   - b\n");
    shown("- ~~~\n  ~~~\n - b\n", 3);
    // The fence furthest in counts.
    shown("- ~~~\n  ~~~\n    - ~~~\n   - b\n", 4);
    shown("         - ~~~\n  ~~~\n     - b\n", 3);
}

#[test]
fn a_column_is_not_told_after_a_block_quote_s_mark_or_a_tab() {
    // The fence's.
    shown("> - ~~~\n         - b\n", 2);
    shown("-\t~~~\n         - b\n", 2);
    // The item's, after a tab.
    shown("- ~~~\n \t - b\n", 2);
    clear("- ~~~\n     - b\n");
    // A fence that starts its line is in no list item.
    clear("<div>\n~~~\n\t- b\n");
}

#[test]
fn only_an_item_that_starts_its_line_ends_a_block() {
    // After a `>` it is within a block quote, and after another marker
    // within that item.
    clear("- ~~~\n> - b\n");
    clear("- ~~~\n>- b\n");
    shown("- ~~~\n- > b\n", 2);
    shown("-    ~~~\n - - b\n", 2);
    clear("-    ~~~\n      - b\n");
}

#[test]
fn a_backtick_after_a_fence_of_backticks_makes_it_no_fence() {
    clear("- ```a`\n- b\n");
    shown("- ```a\n- b\n", 2);
    shown("- ~~~a~\n- b\n", 2);
    clear("- ``\n- b\n");
    clear("- ~~\n- b\n");
    clear("- a```\n- b\n");
}

#[test]
fn a_fence_is_told_from_its_line_only_as_commonmark() {
    let text = "1. a\n   ~~~\n   ~~~\n2. b\n";
    assert_eq!(found(text), None);
    assert_eq!(candidate(text, &gfm()), None);
    assert_eq!(candidate(text, &mdx()), Some(line(text, 4)));
    for constructs in [
        Constructs {
            code_indented: false,
            ..commonmark()
        },
        Constructs {
            mdx_esm: true,
            ..commonmark()
        },
        Constructs {
            mdx_expression_flow: true,
            ..commonmark()
        },
        Constructs {
            mdx_jsx_flow: true,
            ..commonmark()
        },
    ] {
        assert_eq!(candidate(text, &constructs), Some(line(text, 4)));
    }
}

#[test]
fn an_html_block_is_open_until_a_line_holds_its_closing_mark() {
    for (opens, closes, other) in [
        ("<!--", "-->", "]]>"),
        ("<![CDATA[", "]]>", "-->"),
        ("<?", "?>", "-->"),
        ("<!a", ">", "x"),
        ("<script>", "</SCRIPT>", "-->"),
        ("<pre", "</style>", "</div>"),
        ("<STYLE", "</textarea>", "</ style>"),
        ("<textarea>", "</pre>", "?>"),
    ] {
        let open = format!("1. {opens}\n   x\n- b\n");
        assert_eq!(found(&open), Some(line(&open, 3)), "{opens}");
        let unclosed = format!("1. {opens}\n   x {other}\n- b\n");
        assert_ne!(found(&unclosed), None, "{opens} {other}");
        let closed = format!("1. {opens}\n   x {closes} y\n- b\n");
        assert_eq!(found(&closed), None, "{opens} {closes}");
        let at_once = format!("1. {opens} x {closes}\n- b\n");
        assert_eq!(found(&at_once), None, "{opens} {closes}");
    }
}

#[test]
fn what_opens_an_html_block_does_not_close_it() {
    shown("1. <!-->\n- b\n", 2);
    shown("1. <?>\n- b\n", 2);
    shown("1. <!a\n- b\n", 2);
    // Nor does a mark in what holds the line.
    shown("1. <!a\n   > x\n- b\n", 3);
}

#[test]
fn only_the_blocks_that_end_at_a_mark_of_their_own_stay_open() {
    for text in [
        "1. <div>\n- b\n",
        "1. <!-x\n- b\n",
        "1. <!1\n- b\n",
        "1. <scrip\n- b\n",
        "1. <\n- b\n",
        "1. a <!--\n- b\n",
        "1. <\u{e9}cript\n- b\n",
    ] {
        assert_eq!(found(text), None, "{text:?}");
    }
}

#[test]
fn an_html_block_s_column_counts_as_a_fence_s_does() {
    clear("1. <!--\n   - b\n");
    shown("1. <!--\n  - b\n", 2);
    shown("1. <!--\n     <!--\n    - b\n", 3);
    shown("     - <!--\n  <!--\n    - b\n", 3);
    shown("> 1. <!--\n       - b\n", 2);
}

#[test]
fn a_fence_after_an_html_line_may_be_within_its_block() {
    // The block of `<div>` ends at the blank line, so the second fence
    // opens a block, which the last line ends.
    let text = "1. <div>\n   ~~~\n\n   ~~~\n- a";
    shown(text, 5);
    assert_eq!(refused(text, &Options::new()), line(text, 5));
    // Past a blank line, a fence is alone again.
    clear("<div>\n\n1. a\n   ~~~\n   ~~~\n2. b\n");
    // A fence beside a block that may be open may be within it.
    shown("1. <!--\n\n   ~~~\n   ~~~\n   -->\n- a\n", 6);
}

#[test]
fn a_footnote_s_definition_opens_what_a_list_marker_does() {
    // Its mark is a marker: a fence after it is not alone on its line.
    assert_eq!(candidate("[^a]: ~~~\n      ~~~\n- c\n", &gfm()), Some(20));
    clear("- a\n\n~~~\n[^a]: ~~~\n~~~\n- c\n");
    // An item after it is within the definition, and ends nothing before
    // the definition.
    assert_eq!(candidate("-       ~~~\n[^a]: - c\n", &gfm()), None);
    assert_eq!(candidate("-       ~~~\n- [^a]: c\n", &gfm()), Some(12));
    assert_eq!(candidate("-       ~~~\n  [^a]:\n  - c\n", &gfm()), Some(20));
}

#[test]
fn a_list_within_a_definition_is_never_one_of_the_two() {
    // An item that ends an open block continues nothing, so both lists
    // are at the top of the document, where the parser's HTML has them
    // whether or not anything refers to the definition.
    let gfm = Options::new().gfm();
    for text in [
        "- [^a]: ~~~\n1.",
        "- [^a]: 1. ~~~\n1.",
        "1. [^a]: [^b]: <!--\n- c",
    ] {
        assert_eq!(refused(text, &gfm), last_line(text), "{text:?}");
        assert!(parse(text, &gfm).is_err(), "{text:?}");
    }
    for text in [
        "[^a]: 1. ~~~\n    -",
        "[^a]: 1. ~~~\n-",
        "[^a]: b\n\n[^a]: 1. ~~~\n    - c\n      ~~~\n    1.",
        "- ~~~\n[^a]: b\n- c\n",
    ] {
        assert!(open(text, gfm.parser()).is_ok(), "{text:?}");
        assert!(parse(text, &gfm).is_ok(), "{text:?}");
    }
}

#[test]
fn lists_nest_when_each_closes_before_the_one_it_is_in() {
    assert!(nests(""));
    assert!(nests("<p>a</p>"));
    assert!(nests("<ol>\n<li>a</li>\n</ol>"));
    assert!(nests(
        "<ol start=\"2\">\n<li><ul><li></li></ul></li>\n</ol>\n<ul></ul>"
    ));
    assert!(nests("<ul><ul></ul></ul><ol><ol></ol></ol>"));
    assert!(nests("<ol>"));
    assert!(!nests("<ol><ul></ol></ul>"));
    assert!(!nests("<ul><ol></ul></ol>"));
    assert!(!nests("</ol>"));
    assert!(!nests("<ol></ol></ul>"));
    assert!(!nests("<ul>&lt;</ol>"));
}
