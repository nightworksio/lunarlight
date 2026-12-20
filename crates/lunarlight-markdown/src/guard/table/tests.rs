use super::start::width;
use super::*;
use crate::{Options, parse};

fn gfm() -> Constructs {
    Options::new().gfm().parser().constructs
}

fn mdx() -> Constructs {
    Options::new().gfm().mdx().parser().constructs
}

/// Where `text` is refused, read with GitHub's additions, by the guard
/// and by `parse`.
fn refused(text: &str) -> usize {
    let error = unended(text, &gfm()).expect_err(text);
    assert_eq!(error.reason(), Kind::UnendedTable, "{text:?}");
    let parsed = parse(text, &Options::new().gfm()).expect_err(text);
    assert_eq!(
        (parsed.reason(), parsed.at()),
        (Kind::UnendedTable, error.at())
    );
    error.at()
}

/// Asserts that neither the guard nor `parse` refuses `text`, read with
/// GitHub's additions.
fn read(text: &str) {
    assert_eq!(line(text, &gfm()), None, "{text:?}");
    assert!(parse(text, &Options::new().gfm()).is_ok(), "{text:?}");
}

#[test]
fn a_container_opened_on_the_last_line_after_a_table_is_refused() {
    for (text, at) in [
        // What the fuzz target found.
        ("<1. ~~~\n-|\n><", 11),
        ("a\n-|\n><", 5),
        ("a\n-|\n><x", 5),
        ("a\n-|\n><a", 5),
        ("a\n-|\n>  <", 5),
        ("a\n-|\n- <", 5),
        ("a\n-|\n1. <a b", 5),
        ("a\n-|\n[^x]: <", 5),
        ("a\n-|\n>--", 5),
        ("a\n-|\n> -- ", 5),
        ("a\n-|\n2) --", 5),
        ("a\n-|\n> \t~", 5),
        ("a\n-|\n>\t~", 5),
        ("a\n-|\n>  `", 5),
        ("a\n-|\n>  _", 5),
        ("a\n-|\n>  **", 5),
        ("a\n-|\n-      ~", 5),
        ("a|b\n:-|-:\nc|d\n><", 14),
        ("> a\n> -|\n> ><", 9),
        ("> a\n> -|\n> > <", 9),
        ("> a\n> -|\n- <", 9),
        ("- a\n  -|\n- <", 9),
        ("- > a\n  > -|\n> <", 13),
        // The parser's HTML overflows a count on the same events.
        ("a|b\n-|-\n  - [^x]: \t<", 8),
    ] {
        assert_eq!(refused(text), at, "{text:?}");
    }
}

#[test]
fn the_same_line_with_a_line_end_or_a_blank_line_before_it_is_read() {
    for text in [
        "a\n-|\n><\n",
        "a\n-|\n><\r",
        "a\n-|\n><\r\n",
        "a\n-|\n--\n",
        "a\n-|\n\n><",
        "a\n-|\n>\n><",
        "a\n-|\n\t\n- <",
        "> a\n> -|\n>\n> ><",
    ] {
        read(text);
    }
}

#[test]
fn a_last_line_the_parser_reads_whole_is_read() {
    for text in [
        "a\n-|\n> b",
        "a\n-|\n- item",
        "a\n-|\n> ",
        "a\n-|\n- ",
        "a\n-|\n>",
        "a\n-|\n> #",
        "a\n-|\n> {x}",
        "a\n-|\n> --a",
        "a\n-|\n> =",
        "a\n-|\nb\n> c",
        // A fence or a thematic break the end leaves long enough.
        "a\n-|\n> ```",
        "a\n-|\n>  ```",
        "a\n-|\n> ~~~ x",
        "a\n-|\n> ***",
        "a\n-|\n>  ---",
        // One the parser tries for by its first character alone, and
        // then reads as a paragraph.
        "a\n-|\n> **",
        "a\n-|\n> ``",
        "a\n-|\n> ~~",
        "a\n-|\n> _",
        "a\n-|\n> -_",
        "a\n-|\n>  ` ",
        "a\n-|\n- ~",
        "a\n-|\n- \t~",
        "a\n-|\n-\t~",
    ] {
        read(text);
    }
}

#[test]
fn a_line_that_opens_no_container_is_read() {
    for text in [
        "a\n-|\n<",
        "a\n-|\n<b",
        "a\n-|\n  <x",
        "a\n-|\n--",
        "a\n-|\n\\><",
    ] {
        read(text);
    }
    // Within the block quote that holds the table, `>` opens nothing.
    read("> a\n> -|\n> <");
    read("> a\n> -|\n> <b");
    // Nor where a row of one table is the header of the next, both in the
    // one block quote.
    read("> a\n> -|\n> b\n> -|\n> <b");
    // A blank line within a fence closes none of it.
    read("```\n\na\n-|\n- <");
    read("> > a\n> > -|\n> > <");
    // Where the delimiter row starts past what the `>`s take, what holds
    // the table is not told, and a line with no marker still opens nothing.
    read("a\n  -|\n<");
    read("a\n -|\nb\n<");
}

#[test]
fn a_delimiter_row_opens_a_table_under_a_header_of_as_many_cells() {
    for (text, found) in [
        ("a\n-|\n><", Some(5)),
        ("a\n|-\n><", Some(5)),
        ("a\n:-\n><", Some(5)),
        ("a\n|-|\n><", Some(6)),
        ("a|b\n-|-\n><", Some(8)),
        ("|a|b|\n|:-|-:|\n><", Some(14)),
        ("a\\|b\n-|\n><", Some(8)),
        ("a||\n-|-\n><", Some(8)),
        ("x\n2. |a\n-|-\n> <", Some(12)),
        // A header the delimiter row does not match.
        ("a|b\n-|\n> <", None),
        ("a\n-|-\n> <", None),
        ("|\n-|\n><", None),
        // No `-`, no `:` or `|`, or something else beside them.
        ("a\n||\n><", None),
        ("a\n--\n><", None),
        ("a\n-|x\n><", None),
        ("a\n-=|\n><", None),
        ("a\n:|\n><", None),
        ("a\n-:-\n><", None),
        ("a\n- -\n><", None),
        // No header: a blank line, nothing, or a block the parser reads
        // first.
        ("x\n\n-|\n> <", None),
        ("-|\n><", None),
        ("a\n-|\n# h\n-|\n><", None),
        ("```\nx\n```\n-|\n> <", None),
        ("***\n-|\n><", None),
        // A delimiter row that starts a list item or a footnote.
        ("a\n- -|\n> <", None),
        ("a\n[^x]: -|\n> <", None),
        // A container with no table before it, or a blank line between.
        ("> <", None),
        ("> <\n\na\n-|\nb", None),
    ] {
        assert_eq!(line(text, &gfm()), found, "{text:?}");
    }
}

#[test]
fn a_row_after_spaces_may_be_in_what_takes_them() {
    // Spaces may continue a list item, so a row after them may be one.
    assert_eq!(line("x\n   -|\n> <", &gfm()), Some(8));
    assert_eq!(line("x\n\t-|\n> <", &gfm()), Some(6));
    assert_eq!(line("- a\n    -|\n> <", &gfm()), Some(11));
}

#[test]
fn a_footnote_s_label_the_parser_refuses_opens_nothing() {
    // The label is no footnote's, so the line is the table's row.
    for (text, at) in [
        ("a\n-|\n[^a b]:\n> <", 13),
        ("a\n-|\n[^]:\n> <", 10),
        ("a\n-|\n[^a[b]:\n> <", 13),
        ("a\n-|\n[^a\tb]: # h\n> <", 17),
    ] {
        assert_eq!(refused(text), at, "{text:?}");
    }
    // A label that is one, escapes and all, opens one, ending the table.
    read("a\n-|\n[^a\\[b]:\n> <");
    read("a\n-|\n[^x]: # h\n> <");
    let long = format!("a\n-|\n[^{}]:\n> <", "x".repeat(999));
    read(&long);
    let longer = format!("a\n-|\n[^{}]:\n> <", "x".repeat(1000));
    assert_eq!(line(&longer, &gfm()), Some(1010));
}

#[test]
fn a_line_that_starts_another_block_ends_the_table() {
    for text in [
        "a\n-|\n# h\n> <",
        "a\n-|\n###### h\n> <",
        "a\n-|\n#\n> <",
        "a\n-|\n> # h\n> <",
        "a\n-|\n***\n> <",
        "a\n-|\n_ _ _\n> <",
        "a\n-|\n-- -\n> <",
        "a\n-|\n~~~\n> <",
        "a\n-|\n``` x\n> <",
        "a\n-|\n    x\n> <",
        "a\n-|\n\tx\n> <",
        "a\n-|\n- b\n> <",
        "a\n-|\n> b\n- <",
        "a\n-|\n> b\n> <",
    ] {
        read(text);
    }
    // What is not one of those is a row.
    for (text, at) in [
        ("a\n-|\n####### h\n> <", 15),
        ("a\n-|\n#h\n> <", 8),
        ("a\n-|\n**\n> <", 8),
        ("a\n-|\n*-*\n> <", 9),
        ("a\n-|\n``` `\n> <", 11),
        ("a\n-|\nb\n> <", 7),
        ("a\n-|\n   x\n> <", 10),
        ("> a\n> -|\n> b\n> ><", 13),
    ] {
        assert_eq!(refused(text), at, "{text:?}");
    }
}

#[test]
fn a_table_held_by_block_quotes_ends_where_a_line_leaves_them() {
    for text in [
        "> a\n> -|\nb\n- <",
        "> a\n> -|\n> > b\n- <",
        "> a\n> -|\n> - b\n> <",
    ] {
        assert_eq!(line(text, &gfm()), None, "{text:?}");
    }
    // Where what holds the table is not told, a `>` may continue it.
    assert_eq!(line("- a\n  -|\n  > b\n- <", &gfm()), Some(15));
    // A row that is a delimiter row too, after spaces, leaves what holds
    // the table untold.
    assert_eq!(refused("a\n-|\nb\n  -|\n> c\n- <"), 16);
    assert_eq!(line(">  a\n>  -|\n> b\n- <", &gfm()), Some(15));
}

#[test]
fn the_constructs_turned_off_open_nothing() {
    let mut constructs = gfm();
    constructs.block_quote = false;
    assert_eq!(line("> a\n> -|\n> ><", &constructs), None);
    let mut constructs = gfm();
    constructs.list_item = false;
    assert_eq!(line("a\n-|\n- b\n> <", &constructs), Some(9));
    let mut constructs = gfm();
    constructs.heading_atx = false;
    assert_eq!(line("a\n-|\n# h\n> <", &constructs), Some(9));
    let mut constructs = gfm();
    constructs.thematic_break = false;
    assert_eq!(line("a\n-|\n***\n> <", &constructs), Some(9));
    let mut constructs = gfm();
    constructs.code_fenced = false;
    assert_eq!(line("a\n-|\n~~~\n> <", &constructs), Some(9));
    assert_eq!(line("```\na\n-|\n> <", &constructs), Some(9));
}

#[test]
fn a_fence_at_the_top_holds_its_lines_until_it_closes() {
    for text in [
        "```\na|b\n-|-\n```\n> <",
        "```\na\n-|\n> <",
        "~~~~\na\n-|\n~~~\n> <",
        "```\n```\n",
        "```js\na\n-|\n><",
    ] {
        read(text);
    }
    for (text, at) in [
        // Closed, the lines after it are read again.
        ("```\n```\na\n-|\n><", 13),
        ("~~~\n~~~~ \na\n-|\n><", 15),
        // A fence of backticks with a backtick after it is none.
        ("``` `\na\n-|\n><", 11),
    ] {
        assert_eq!(line(text, &gfm()), Some(at), "{text:?}");
    }
}

#[test]
fn a_fence_that_may_be_held_by_something_else_holds_nothing() {
    for (text, at) in [
        // Indented, it may be in a list item that the next line leaves.
        ("- x\n  ```\na\n-|\n><", 15),
        ("  ```\n```\na\n-|\n><", 15),
        // After one that may be open, no fence is known to open.
        ("> ```\n```\na\n-|\n><", 15),
        // Its closing fence indented, the fence may be open after it.
        ("```\n  ```\n```\na\n-|\n><", 19),
        // In an HTML block, it is the block's.
        ("<!--\n```\n-->\na\n-|\n><", 18),
        ("<div>\n```\n\na\n-|\n><", 16),
        ("<script>\n\n```\n</script>\na\n-|\n><", 29),
    ] {
        assert_eq!(line(text, &gfm()), Some(at), "{text:?}");
    }
    // A blank line, or the block's own closing mark, ends what may hold
    // a fence.
    read("<div>\n\n```\na\n-|\n><");
    read("<!--\n-->\n\n```\na\n-|\n><");
    read("<script>\n\n</script>\n\n```\na\n-|\n><");
    // A line that starts with `<` may open a block that ends at a blank
    // line, whatever else it closes.
    assert_eq!(line("<!-- -->\n```\na\n-|\n><", &gfm()), Some(18));
    // MDX holds lines in its tags and expressions.
    let mdx_text = "```\na\n-|\n> <";
    assert_eq!(line(mdx_text, &mdx()), Some(9));
    let mut math = gfm();
    math.math_flow = true;
    assert_eq!(line(mdx_text, &math), Some(9));
}

#[test]
fn the_first_of_several_such_lines_is_where_it_is_refused() {
    let text = "a\n-|\n> <x\n> <y\n- <z";
    assert_eq!(line(text, &mdx()), Some(5));
    // Without MDX, the first is read whole and ends the table.
    assert_eq!(line(text, &gfm()), None);
    assert_eq!(line("a\n-|\nb\nc\n><", &gfm()), Some(9));
}

#[test]
fn mdx_reads_on_past_any_line_for_a_tag_or_an_expression() {
    for (text, at) in [
        ("a\n-|\n- <a b\n", 5),
        ("a\n-|\n> <A>\nb\n", 5),
        ("a\n-|\nb\n- <A\nc\n", 7),
        ("a\n-|\n>  {x\n", 5),
    ] {
        assert_eq!(line(text, &mdx()), Some(at), "{text:?}");
        let options = Options::new().gfm().mdx();
        let error = parse(text, &options).expect_err(text);
        assert_eq!((error.reason(), error.at()), (Kind::UnendedTable, at));
        // Without MDX, a line with a line end is read whole.
        assert_eq!(line(text, &gfm()), None, "{text:?}");
    }
    // An expression only after spaces of its own, which the parser tries
    // as a table's row, and a line that ends with its marks only where it
    // is the last.
    assert_eq!(line("a\n-|\n> {x\n", &mdx()), None);
    assert_eq!(line("a\n-|\n> {x", &gfm()), None);
    assert_eq!(line("a\n-|\n> --\nb", &mdx()), None);
}

#[test]
fn mdx_reads_a_row_on_into_the_lines_after_it() {
    for (text, at) in [
        // Where what holds the table is not told, at the line itself,
        // which may leave it.
        ("1. | - |\n\t:-\n<a b\n>1. ***\n<a b", 13),
        ("1. a\n   -|\n<a b\nx", 11),
        ("> a\n> -|\n<a b\nx", 9),
        ("> a\n> -|\n<a b\n> x", 9),
        // Where it is, at a line after it that opens a container.
        ("a\n-|\n<a\nb\n- c", 10),
        ("a\n-|\n<a b='>'\n- c", 14),
        ("a\n-|\n  {a\n- c", 10),
        ("> a\n> -|\n> <a b\n>> x", 16),
        // Past the end of the tag, which is the parser's to find, any
        // line that opens a container.
        ("a\n-|\n<a b\nx\n\n- c", 13),
        ("a\n-|\n<a b=\"\nx>\n- d", 15),
        ("a\n-|\n  {a {\nb}\n- c", 15),
        // A later table's line is held to its own containers.
        ("a\n-|\n<a b\nx\n\nc\n  -|\n<d e\nx", 20),
        // A row that starts a tag within one a row before it left open
        // tells the end of neither, so one close ends nothing.
        ("a\n-|\n<a b\n<c d\n/>\n- e", 18),
        // An expression that ends in `}` with fewer of them than `{` is
        // read on past its line.
        ("a\n-|\n {{a}\n- c", 11),
        // A `}` in a tag, with no brace open, closes nothing.
        ("a\n-|\n<a b\n}\n- c", 12),
        // A line out of the block quotes that hold the table is let
        // through only where it closes what it opens: a string may hide
        // the `}` that closes an expression.
        ("> a\n> -|\n {\"a\"}", 9),
    ] {
        assert_eq!(line(text, &mdx()), Some(at), "{text:?}");
    }
    // A tag or an expression closed on its own line ends there, where
    // the parser closes it: a `>` in braces, or a `}` after `//`, closes
    // nothing but the expression.
    for text in [
        "a\n-|\n<a b={1}>\n- c",
        "a\n-|\n  {a // }\n}\n- c",
        // Nor does a line after the one it closes on open one.
        "a\n-|\n<a b\nc/>\n\n- d",
        "a\n-|\n  {a\nb}\n\n- c",
        "a\n-|\n<a b=\"\nx>\"\nc/>\n\n- d",
        "a\n-|\n<a />\n- c",
        "a\n-|\n<a> <b>\n- c",
        "a\n-|\n  {a}\n- c",
        "a\n-|\n{a\n- c",
        "a\n-|\n\n<a\n- c",
        // Out of the table's block quotes, a line that closes what it
        // opens: a tag at its last `>`, an expression at a last `}` after
        // as many `{`.
        "> a\n> -|\n<a/>",
        "> a\n> -|\n {a}",
        // In the table's own containers, a line after it opens none.
        "a\n-|\n<a b\nx\ny",
        "> a\n> -|\n> <a b\nx",
        "> a\n> -|\n> <a b\n> x",
    ] {
        assert_eq!(line(text, &mdx()), None, "{text:?}");
    }
}

#[test]
fn without_tables_nothing_is_refused() {
    let text = "a\n-|\n><";
    assert_eq!(line(text, &Options::new().parser().constructs), None);
    assert_eq!(line(text, &Options::new().mdx().parser().constructs), None);
    assert!(parse(text, &Options::new()).is_ok());
}

#[test]
fn a_footnote_s_label_takes_no_space_a_backslash_does_not_keep() {
    let label = |rest: &str| {
        let length = rest.find("]:").map_or(0, |at| at.saturating_add(2));
        taken(rest.as_bytes(), length, Mark::Note, &gfm())
    };
    assert!(label("[^a\\]b]: <"));
    assert!(!label("[^a\\ b]: <"));
    assert!(!label("[^a b]: <"));
}

#[test]
fn a_footnote_s_definition_opens_one_only_where_footnotes_are_read() {
    let mut constructs = gfm();
    assert_eq!(line("a\n-|\n[^x]: <", &constructs), Some(5));
    constructs.gfm_footnote_definition = false;
    assert_eq!(line("a\n-|\n[^x]: <", &constructs), None);
}

#[test]
fn either_of_mdx_s_flow_constructs_reads_on_past_a_line() {
    for jsx in [false, true] {
        let mut constructs = mdx();
        constructs.mdx_jsx_flow = jsx;
        constructs.mdx_expression_flow = !jsx;
        for (text, at) in [
            ("a\n-|\n> <x\n", 5),
            // At the line, which may read on whole.
            ("a\n-|\n- <x>\n", 5),
            // At the line after a row read on into it.
            ("a\n-|\n<a b\n- c", 10),
            ("a\n-|\n  {a\n- c", 10),
        ] {
            assert_eq!(line(text, &constructs), Some(at), "{jsx} {text:?}");
        }
    }
}

#[test]
fn a_header_s_cells_are_counted_as_the_parser_counts_them() {
    for (row, cells) in [
        ("a", Some(1)),
        ("  a  ", Some(1)),
        ("a|b", Some(2)),
        ("|a|b|", Some(2)),
        ("a|", Some(1)),
        ("|a", Some(1)),
        ("||", Some(1)),
        ("a||b", Some(3)),
        ("a | b c | d", Some(3)),
        ("a\\|b", Some(1)),
        ("a\\\\|b", Some(2)),
        ("\\", Some(1)),
        ("|", None),
        (" | ", None),
        ("", None),
    ] {
        assert_eq!(row::header(row.as_bytes()), cells, "{row:?}");
    }
}

#[test]
fn a_delimiter_row_s_cells_are_counted_as_the_parser_counts_them() {
    for (row, cells) in [
        ("-|", Some(1)),
        ("|-", Some(1)),
        ("|-|", Some(1)),
        (":-", Some(1)),
        ("-:", Some(1)),
        (":-:", Some(1)),
        (" - | :--: | ---: ", Some(3)),
        ("|", Some(0)),
        ("-", None),
        ("--", None),
        ("||", None),
        ("-|-x", None),
        (":", None),
        (":|", None),
        ("-:-", None),
        ("- -|", None),
        ("x", None),
        ("", None),
    ] {
        assert_eq!(row::delimiter(row.as_bytes()), cells, "{row:?}");
    }
}

#[test]
fn a_line_s_start_is_read_both_ways() {
    let constructs = gfm();
    let start = Start::of(b"> - [^a b]: > x", &constructs);
    assert_eq!(start.rest, b"x");
    assert_eq!((start.marks, start.leading), (4, 1));
    assert_eq!(start.certain, b"[^a b]: > x");
    assert_eq!((start.quotes, start.opening), (1, true));
    let start = Start::of(b">> b", &constructs);
    assert_eq!((start.marks, start.leading, start.quotes), (2, 2, 2));
    assert!(!start.opening);
    let start = Start::of(b"-\x0cx", &constructs);
    assert_eq!((start.marks, start.quotes, start.opening), (1, 0, false));
    assert_eq!(start.certain, b"-\x0cx");
}

#[test]
fn what_a_marker_leaves_to_a_line_is_told() {
    let constructs = gfm();
    for (line, spaced) in [
        ("> x", false),
        (">x", false),
        (">  x", true),
        (">\tx", true),
        ("- x", false),
        ("-    x", false),
        ("-     x", true),
        ("-\tx", false),
        ("-\t  x", true),
        ("-\t\tx", true),
        ("1.\t  x", false),
        ("[^x]:x", false),
        ("[^x]: x", true),
        ("x", false),
        ("  x", false),
    ] {
        assert_eq!(
            Start::of(line.as_bytes(), &constructs).spaced,
            spaced,
            "{line:?}"
        );
    }
}

#[test]
fn a_run_of_spaces_and_tabs_is_measured_in_columns() {
    assert_eq!(width(b"\tx", 0, 2), 4);
    assert_eq!(width(b"  \tx", 0, 4), 4);
    assert_eq!(width(b"- \tx", 1, 4), 3);
    assert_eq!(width(b"-\tx", 1, 3), 3);
    assert_eq!(width(b"-\t  x", 1, 5), 5);
    assert_eq!(width(b"ab  x", 2, 5), 2);
    assert_eq!(width(b"x", 0, 1), 0);
    assert_eq!(width(b"x  ", 1, 1), 0);
}

#[test]
fn a_line_is_read_after_each_marker_the_parser_may_take() {
    let constructs = gfm();
    let found: Vec<usize> = readings(b"> - x", &constructs).map(|(at, _)| at).collect();
    assert_eq!(found, [0, 1, 2, 3, 4]);
    let found: Vec<usize> = readings(b"[^a b]: - x", &constructs)
        .map(|(at, _)| at)
        .collect();
    assert_eq!(found, [0]);
    let found: Vec<usize> = readings(b"-x", &constructs).map(|(at, _)| at).collect();
    assert_eq!(found, [0]);
    // Within a run of spaces, only its start and its end are read.
    let found: Vec<usize> = readings(b">    -   x", &constructs)
        .map(|(at, _)| at)
        .collect();
    assert_eq!(found, [0, 1, 5, 6, 9]);
}

#[test]
fn a_line_of_many_spaces_is_read_twice() {
    let constructs = gfm();
    let spaces = " ".repeat(256 * 1024);
    // Read once for each space, each reading a row's again, the line took
    // time that grows with the square of its length.
    assert_eq!(readings(spaces.as_bytes(), &constructs).count(), 2);
    let text = format!("{spaces}a");
    assert_eq!(readings(text.as_bytes(), &constructs).count(), 2);
    let text = format!("{spaces}a\nb");
    assert_eq!(line(&text, &constructs), None);
    let third = " ".repeat(80 * 1024);
    let text = format!("{third}a|b\n{third}-|-\n{third}c");
    assert_eq!(line(&text, &constructs), None);
}

#[test]
fn a_short_mark_is_one_the_end_leaves_unfinished() {
    for (rest, short) in [
        ("-", true),
        ("--", true),
        ("- -", true),
        ("-- ", true),
        ("**", true),
        ("__", true),
        ("``", true),
        ("~", true),
        ("---", false),
        ("-*", false),
        ("` ", false),
        ("```", false),
        ("x", false),
        ("", false),
        ("$", false),
    ] {
        assert_eq!(super::short(rest.as_bytes(), false), short, "{rest:?}");
    }
    // Two of `$` open math, so one is short where math is read.
    for (rest, short) in [("$", true), ("$$", false), ("$ ", false), ("-", true)] {
        assert_eq!(super::short(rest.as_bytes(), true), short, "{rest:?}");
    }
}

#[test]
fn a_lone_dollar_is_unfinished_only_where_math_is_read() {
    let mut math = gfm();
    math.math_flow = true;
    assert_eq!(line("a\n-|\n>  $", &math), Some(5));
    assert_eq!(line("a\n-|\n>  $", &gfm()), None);
    assert_eq!(line("a\n-|\n>  $\n", &math), None);
}

#[test]
fn a_marker_of_what_is_not_read_opens_nothing() {
    let mut listless = gfm();
    listless.list_item = false;
    assert_eq!(line("a\n-|\n- <", &listless), None);
    assert_eq!(line("a\n-|\n- <", &gfm()), Some(5));
    let start = Start::of(b"- > x", &listless);
    assert_eq!((start.marks, start.rest), (0, b"- > x".as_slice()));
    let mut quoteless = gfm();
    quoteless.block_quote = false;
    let start = Start::of(b"> - x", &quoteless);
    assert_eq!((start.marks, start.rest), (0, b"> - x".as_slice()));
}

#[test]
fn a_tab_after_a_list_marker_leaves_the_line_every_column_it_reaches() {
    // `-` and a tab reach the fifth column, and two spaces more are left
    // to the row, which then starts with what the end leaves unfinished.
    for (text, at) in [
        ("a|b\n-|-\n-\t  `", 8),
        ("a|b\n-|-\n-\t\t`", 8),
        ("> a\n> -|\n-\t   `", 9),
    ] {
        assert_eq!(line(text, &mdx()), Some(at), "{text:?}");
        let error = parse(text, &Options::new().gfm().mdx()).expect_err(text);
        assert_eq!(error.reason(), Kind::UnendedTable, "{text:?}");
    }
    assert_eq!(line("a|b\n-|-\n1.\t  `", &mdx()), None);
}
