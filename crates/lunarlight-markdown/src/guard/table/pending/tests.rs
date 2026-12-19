use super::*;

/// Where `rows`, a row and the lines after it, close what the row opens:
/// the line it closes on, or none.
fn closes(rows: &[&str]) -> Option<usize> {
    let (first, after) = rows.split_first()?;
    let Some(mut pending) = Pending::of(first.as_bytes()) else {
        return Some(0);
    };
    after
        .iter()
        .position(|line| pending.read(line.as_bytes()))
        .map(|at| at.saturating_add(1))
}

#[test]
fn a_row_that_starts_no_tag_or_expression_opens_nothing() {
    assert_eq!(Pending::of(b"a <b"), None);
    assert_eq!(Pending::of(b""), None);
}

#[test]
fn a_tag_closes_at_its_first_angle_outside_a_value() {
    assert_eq!(closes(&["<a />"]), Some(0));
    assert_eq!(closes(&["<a b", "c>"]), Some(1));
    assert_eq!(closes(&["<a b=\"", ">\"", "c>"]), Some(2));
    assert_eq!(closes(&["<a b='\"'", ">"]), Some(1));
    assert_eq!(closes(&["<a b={", "c > d}", "/>"]), Some(2));
    assert_eq!(closes(&["<a b={{}", "}>"]), Some(1));
    // A brace that closes none, which the parser refuses, is read past.
    assert_eq!(closes(&["<a }", ">"]), Some(1));
    assert_eq!(closes(&["<a b", "c"]), None);
}

#[test]
fn an_expression_closes_at_the_brace_that_matches_it() {
    assert_eq!(closes(&["{a}"]), Some(0));
    assert_eq!(closes(&["{a {", "b}", "}"]), Some(2));
    // With no reader of JavaScript, which no parser the crate builds has,
    // the parser counts braces alone: a string, a template or a comment
    // hides none of them.
    assert_eq!(closes(&["{\"", "}\""]), Some(1));
    assert_eq!(closes(&["{a // }"]), Some(0));
    assert_eq!(closes(&["{ \"}\" a"]), Some(0));
    assert_eq!(closes(&["{ '}' a"]), Some(0));
    assert_eq!(closes(&["{ `}` a"]), Some(0));
    assert_eq!(closes(&["{ /* } */ a"]), Some(0));
    // The value ends at the first `}`, and the parser refuses the quote
    // after it: read here as one, it holds the tag open to the end.
    assert_eq!(closes(&["<a b={\"}\"}", ">"]), None);
    assert_eq!(closes(&["<a b={/* }", "*/}>"]), Some(1));
    assert_eq!(closes(&["{a >", "b"]), None);
}

#[test]
fn no_parser_the_crate_builds_reads_an_expression_s_javascript() {
    // Where one did, the parser would count no braces in an expression but
    // ask that reader where it ends, and what is read here would not hold.
    for every in 0..4 {
        let mut options = crate::Options::new();
        if every & 1 != 0 {
            options = options.gfm();
        }
        if every & 2 != 0 {
            options = options.mdx();
        }
        assert!(options.parser().mdx_expression_parse.is_none(), "{every}");
    }
}
