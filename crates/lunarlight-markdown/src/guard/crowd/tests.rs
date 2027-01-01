use super::*;
use crate::parse;

fn refused(text: &str, options: &Options) -> Option<(Kind, usize)> {
    let parser = || options.parser();
    crowded(text, &parser, options)
        .err()
        .map(|error| (error.reason(), error.at()))
}

fn gfm() -> Options {
    Options::new().gfm()
}

const LINES: Kind = Kind::TooManyLines { limit: 10_240 };
const MARKS: Option<(Kind, usize)> = Some((Kind::TooManyMarks, 0));

#[test]
fn a_document_has_as_many_lines_as_its_size_allows() {
    let lines = |count: usize| "\n".repeat(count);
    // The last line is the one after the last line end.
    assert_eq!(refused(&lines(10_239), &gfm()), None);
    assert_eq!(refused(&lines(10_240), &gfm()), Some((LINES, 10_240)));
    // A caller that allows less has no fewer, and one that allows more has
    // more.
    let sized = |bytes| gfm().limits(Limits::new().bytes(bytes));
    assert_eq!(refused(&lines(10_239), &sized(20_000)), None);
    assert_eq!(refused(&lines(10_240), &sized(1 << 19)), None);
    assert_eq!(
        parse(&lines(10_240), &gfm()).map_err(|error| error.reason()),
        Err(LINES)
    );
}

#[test]
fn a_line_counts_once_for_each_container_it_may_open() {
    let told = |text: &str, limit: usize, notes: bool| lines(text, limit, notes).is_ok();
    assert!(told("- > a\nb", 3, true));
    assert!(!told("- > a\nb", 2, true));
    assert!(told("  - a", 1, true));
    assert!(told("[^a]: - b", 2, true));
    assert!(!told("[^a]: - b", 1, true));
    assert!(told("[^a]: - b", 1, false));
}

#[test]
fn a_run_of_lines_ends_at_a_blank_one() {
    let text = "a\nb\n \t\nc\r\n\r\nd";
    let found: Vec<&str> = runs(text).into_iter().map(|run| &text[run]).collect();
    assert_eq!(found, ["a\nb\n", "c\r\n", "d"]);
}

#[test]
fn a_paragraph_has_as_many_marks_as_its_length_allows() {
    let options = Options::new();
    // 5,792 marks among as many bytes are 128 for each byte allowed.
    for mark in ["[", "*", "_", "~", "`", "<"] {
        let text = |count: usize| mark.repeat(count);
        let told = |count: usize| {
            let mut work = held("");
            let text = text(count);
            work.text = &text;
            work.read(&(0..count)).is_ok()
        };
        // An address ends before these two, so their run counts as well.
        let most = if "_~*".contains(mark) { 4_096 } else { 5_792 };
        assert!(told(most), "{mark}");
        assert!(!told(most + 1), "{mark}");
    }
    assert_eq!(refused(&"[".repeat(5_793), &options), MARKS);
    // Fewer marks fit a longer paragraph, and letters are none.
    let long = |marks: usize| format!("{}{}", "[".repeat(marks), "a".repeat(200_000));
    assert_eq!(refused(&long(150), &options), None);
    assert_eq!(refused(&long(200), &options), MARKS);
    assert_eq!(refused(&"a]".repeat(100_000), &options), None);
    // All paragraphs together are held to it, and the first past it is told.
    let each = format!("{}\n\n", "[".repeat(3_500));
    assert_eq!(refused(&each.repeat(2), &options), None);
    let at = each.len() * 2;
    assert_eq!(
        refused(&each.repeat(4), &options),
        Some((Kind::TooManyMarks, at))
    );
    // A caller that allows more has more.
    let wide = options.limits(Limits::new().bytes(1 << 19));
    assert_eq!(refused(&"[".repeat(8_192), &wide), None);
    assert_eq!(refused(&"[".repeat(8_193), &wide), MARKS);
}

/// `text`, held to what is left by default.
fn held(text: &str) -> Work<'_> {
    Work {
        text,
        left: 1 << 25,
        cells: 6_144,
    }
}

#[test]
fn a_line_end_is_a_mark_and_the_bar_of_a_cell_is_none() {
    let mut work = held("a\r\nb|c<");
    work.read(&(0..7)).expect("it is little");
    assert_eq!((work.left, work.cells), ((1 << 25) - 21, 6_144));
    // No line of it makes it a table.
    work.cells(&(0..7)).expect("it is little");
    assert_eq!((work.left, work.cells), ((1 << 25) - 21, 6_144 - 1));
    // Two bars, and three rows.
    let mut work = held("a|b\r\n-|-\r\nc");
    work.cells(&(0..11)).expect("it is little");
    assert_eq!(work.cells, 6_144 - 5);
}

#[test]
fn a_run_of_marks_an_address_may_end_before_counts_with_its_square() {
    for (text, work) in [
        ("a", 0),
        ("a.", 1),
        ("a!\"')*,.:;?]_~b", 169),
        ("a..b...", 13),
        // A character reference is one of them, and half of one is not.
        ("a.&amp;.b", 49),
        (".&a;&b;", 49),
        (".&;", 3),
        (".&a", 3),
        ("..&ab c", 10),
        (".&a;.&bc.", 41),
        (".&1;", 3),
        ("a.é.", 2),
    ] {
        assert_eq!(trailing(text), work, "{text:?}");
    }
    let text = |count: usize| format!("http://a{}x", "!".repeat(count));
    assert_eq!(refused(&text(5_792), &gfm()), None);
    assert_eq!(refused(&text(5_793), &gfm()), MARKS);
    // Past the run, through the letters of a reference that never ends.
    let text = |count: usize| format!("http://a{}&{}", "!".repeat(count), "a".repeat(200_000));
    assert_eq!(refused(&text(167), &gfm()), None);
    assert_eq!(refused(&text(168), &gfm()), MARKS);
}

#[test]
fn the_line_under_a_table_s_head_is_told_as_the_parser_tells_it() {
    for (content, told) in [
        (":-", true),
        ("-:", true),
        ("|-", true),
        ("-|-", true),
        ("> \t :- \t|-:", true),
        // An underline or a thematic break, and what is neither.
        ("--", false),
        ("- -", false),
        ("::", false),
        ("||", false),
        ("", false),
        (":-a", false),
        ("a|-", false),
    ] {
        assert_eq!(delimits(content), told, "{content:?}");
    }
}

#[test]
fn a_table_without_a_bar_has_as_many_rows_as_cells_are_allowed() {
    let kinds = |text: &str| refused(text, &gfm()).map(|(kind, _)| kind);
    for (head, row) in [
        ("a\n:-\n", "b\n"),
        ("> a\n> -:\n", "> b\n"),
        ("- a\n  :-\n", "  b\n"),
        // A row may be written as an underline, and the head as a definition.
        ("a\n:-\n", "--\n"),
        ("[a]: b\n:-\n", "b\n"),
    ] {
        let table = |lines: usize| format!("{head}{}", row.repeat(lines - 2));
        assert_eq!(kinds(&table(6_144)), None, "{head:?}");
        let refused = kinds(&table(6_145));
        assert_eq!(refused, Some(Kind::TooManyMarks), "{head:?}");
    }
    // Each is a line of one paragraph, and no row.
    let text = format!("a\n{}", "b\n".repeat(4_000));
    assert_eq!(kinds(&text), None);
}

#[test]
fn marks_that_are_no_text_are_not_counted() {
    let marks = "*_[".repeat(4_000);
    for text in [
        format!("~~~\n{marks}\n~~~"),
        format!("    {marks}"),
        format!("<!--\n{marks}\n-->"),
    ] {
        assert_eq!(refused(&text, &gfm()), None);
    }
    for text in [format!("# {marks}"), format!("> {marks}")] {
        let at = text.find('*');
        let refused = refused(&text, &gfm()).map(|(kind, _)| kind);
        assert_eq!(refused, Some(Kind::TooManyMarks), "{at:?}");
    }
}

#[test]
fn a_table_has_as_many_cells_as_it_may() {
    let table = |rows: usize| format!("|a|b|c|\n|-|-|-|\n{}", "|_d_|*e*|[f]|\n".repeat(rows));
    // Its marks are each cell's own, which are few. Each row counts for
    // five, and so do the head and the line under it.
    assert_eq!(refused(&table(1_226), &gfm()), None);
    assert_eq!(refused(&table(1_227), &gfm()), MARKS);
    let cell = format!("|a|\n|-|\n|{}|\n", "[".repeat(8_200));
    assert_eq!(refused(&cell, &gfm()), Some((Kind::TooManyMarks, 8)));
    // All tables of a document are held to it together.
    let tables = |count: usize| format!("{}\n", table(300)).repeat(count);
    assert_eq!(refused(&tables(4), &gfm()), None);
    assert_eq!(
        refused(&tables(5), &gfm()).map(|(kind, _)| kind),
        Some(Kind::TooManyMarks)
    );
}

#[test]
fn an_mdx_document_has_few_tags_open_at_once() {
    let mdx = gfm().mdx();
    let text = |count: usize| "<A>\n\n".repeat(count);
    assert!(open(&text(2_048)).is_ok());
    let error = open(&text(2_049)).expect_err("it is refused");
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooManyMarks, 2_048 * 5)
    );
    for closed in ["<A></A>", "<A/>"] {
        assert!(open(&closed.repeat(5_000)).is_ok());
    }
    assert_eq!(
        refused(&text(2_049), &mdx).map(|(kind, _)| kind),
        Some(Kind::TooManyMarks)
    );
    assert_eq!(refused(&text(2_049), &gfm()), None);
    // Tags on one line are a block to the parser, and are counted as text.
    assert_eq!(refused(&"<A/>".repeat(8_200), &mdx), MARKS);
    assert_eq!(refused(&format!("{{{}}}", "[a]".repeat(8_200)), &mdx), None);
    assert_eq!(
        refused(
            &format!("export const a = {{{}}}", "[a]".repeat(8_200)),
            &mdx
        ),
        None
    );
}

#[test]
fn what_a_block_is_refused_for_the_document_is() {
    let text = format!("{}\n\n<A>", "[".repeat(9_000));
    assert_eq!(
        refused(&text, &Options::new().mdx()).map(|(kind, _)| kind),
        Some(Kind::Syntax)
    );
}
