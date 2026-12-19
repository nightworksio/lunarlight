use super::*;
use crate::{Options, parse};

fn gfm() -> Constructs {
    Options::new().gfm().parser().constructs
}

fn mdx() -> Constructs {
    Options::new().gfm().mdx().parser().constructs
}

/// Where `text` is refused, read with GitHub's additions.
fn refused(text: &str) -> usize {
    let error = unended(text, &gfm()).expect_err(text);
    assert_eq!(error.reason(), Kind::UnendedTable, "{text:?}");
    error.at()
}

#[test]
fn a_container_opened_on_the_last_line_after_a_table_is_refused() {
    for (text, at) in [
        // What the fuzz target found.
        ("<1. ~~~\n-|\n><", 11),
        ("a\n-|\n><", 5),
        ("a\n-|\n><x", 5),
        ("a\n-|\n>  <", 5),
        ("a\n-|\n- <", 5),
        ("a\n-|\n1. <a b", 5),
        ("a\n-|\n[^x]: <", 5),
        ("a\n-|\n>--", 5),
        ("a\n-|\n> \t~", 5),
        ("a\n-|\n>  `", 5),
        ("a\n-|\n>  _", 5),
        ("a|b\n:-|-:\nc|d\n><", 14),
        ("> a\n> -|\n> ><", 9),
        ("- a\n  -|\n- <", 9),
    ] {
        assert_eq!(refused(text), at, "{text:?}");
        let error = parse(text, &Options::new().gfm()).expect_err(text);
        assert_eq!((error.reason(), error.at()), (Kind::UnendedTable, at));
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
        assert_eq!(line(text, &gfm()), None, "{text:?}");
        assert!(parse(text, &Options::new().gfm()).is_ok(), "{text:?}");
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
    ] {
        assert_eq!(line(text, &gfm()), None, "{text:?}");
        assert!(parse(text, &Options::new().gfm()).is_ok(), "{text:?}");
    }
}

#[test]
fn a_line_that_opens_no_container_is_read() {
    for text in ["a\n-|\n<", "a\n-|\n  <x", "a\n-|\n--", "a\n-|\n\\><"] {
        assert_eq!(line(text, &gfm()), None, "{text:?}");
        assert!(parse(text, &Options::new().gfm()).is_ok(), "{text:?}");
    }
}

#[test]
fn only_a_line_that_could_be_a_delimiter_row_opens_a_table() {
    for (text, found) in [
        ("a\n-|\n><", Some(5)),
        ("a\n|-\n><", Some(5)),
        ("a\n:-\n><", Some(5)),
        ("a\n- | -\n><", Some(8)),
        // No `-`, no `:` or `|`, or something else beside them.
        ("a\n||\n><", None),
        ("a\n--\n><", None),
        ("a\n-|x\n><", None),
        ("a\n-=|\n><", None),
        // A container with no table before it, or a blank line between.
        ("> <", None),
        ("> <\n\na\n-|\nb", None),
    ] {
        assert_eq!(line(text, &gfm()), found, "{text:?}");
    }
}

#[test]
fn the_first_of_several_such_lines_is_where_it_is_refused() {
    let text = "a\n-|\n> <x\n> <y\n- <z";
    assert_eq!(line(text, &mdx()), Some(5));
    assert_eq!(line("a\n-|\n> <x\n> <y\n- <z", &gfm()), Some(15));
}

#[test]
fn mdx_reads_on_past_any_line_for_a_tag_or_an_expression() {
    for (text, at) in [
        ("a\n-|\n- <a b\n", 5),
        ("a\n-|\n> {x\n", 5),
        ("a\n-|\n> <A>\nb\n", 5),
        ("a\n-|\nb\n- <A\nc\n", 7),
    ] {
        assert_eq!(line(text, &mdx()), Some(at), "{text:?}");
        let options = Options::new().gfm().mdx();
        let error = parse(text, &options).expect_err(text);
        assert_eq!((error.reason(), error.at()), (Kind::UnendedTable, at));
        // Without MDX, a line with a line end is read whole.
        assert_eq!(line(text, &gfm()), None, "{text:?}");
    }
    // An expression only in MDX, and a line that ends with its marks only
    // where it is the last.
    assert_eq!(line("a\n-|\n> {x", &gfm()), None);
    assert_eq!(line("a\n-|\n> --\nb", &mdx()), None);
}

#[test]
fn without_tables_nothing_is_refused() {
    let text = "a\n-|\n><";
    assert_eq!(line(text, &Options::new().parser().constructs), None);
    assert_eq!(line(text, &Options::new().mdx().parser().constructs), None);
    assert!(parse(text, &Options::new()).is_ok());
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
    let text = "a\n-|\n> <x\n";
    for jsx in [false, true] {
        let mut constructs = mdx();
        constructs.mdx_jsx_flow = jsx;
        constructs.mdx_expression_flow = !jsx;
        assert_eq!(line(text, &constructs), Some(5), "{jsx}");
    }
}
