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
    // 8,192 marks among 8,192 bytes are 256 for each byte allowed.
    for mark in ["[", "*", "_", "~", "`", "<"] {
        let text = |count: usize| mark.repeat(count);
        assert!(held(&text(8_192)).read(&(0..8_192)).is_ok());
        assert!(held(&text(8_193)).read(&(0..8_193)).is_err());
    }
    assert_eq!(refused(&"[".repeat(8_193), &options), MARKS);
    // Fewer marks fit a longer paragraph, and letters are none.
    let long = |marks: usize| format!("{}{}", "[".repeat(marks), "a".repeat(200_000));
    assert_eq!(refused(&long(300), &options), None);
    assert_eq!(refused(&long(400), &options), MARKS);
    assert_eq!(refused(&"a]".repeat(100_000), &options), None);
    // All paragraphs together are held to it, and the first past it is told.
    let each = format!("{}\n\n", "[".repeat(5_000));
    assert_eq!(refused(&each.repeat(2), &options), None);
    let at = each.len() * 2;
    assert_eq!(
        refused(&each.repeat(4), &options),
        Some((Kind::TooManyMarks, at))
    );
    // A caller that allows more has more.
    let wide = options.limits(Limits::new().bytes(1 << 19));
    assert_eq!(refused(&"[".repeat(8_193), &wide), None);
    assert_eq!(refused(&"[".repeat(11_586), &wide), MARKS);
}

/// `text`, held to what is left by default.
fn held(text: &str) -> Work<'_> {
    Work {
        text,
        left: 1 << 26,
        cells: 6_144,
    }
}

#[test]
fn a_line_end_is_a_mark_and_the_bar_of_a_cell_is_none() {
    let mut work = held("a\r\nb|c<");
    work.read(&(0..7)).expect("it is little");
    assert_eq!((work.left, work.cells), ((1 << 26) - 21, 6_144));
    // A row has one cell more, whose line end counts.
    work.cells(&(0..7)).expect("it is little");
    assert_eq!((work.left, work.cells), ((1 << 26) - 21, 6_144 - 4));
    let mut work = held("a\nb<");
    work.cells(&(0..4)).expect("it is little");
    assert_eq!(work.cells, 6_144 - 1);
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
    // five, and the last, whose line end is not its own, for four.
    assert_eq!(refused(&table(1_227), &gfm()), None);
    assert_eq!(refused(&table(1_228), &gfm()), MARKS);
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
