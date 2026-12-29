use lunarlight_testkit::Seeded;

use crate::{Error, Options, Scalar, Yaml, read};

/// `text` with the scalar `path` names set to `value`, as a file read
/// within `options` sets it.
fn set(text: &str, path: &[&str], value: Scalar<'_>, options: &Options) -> Result<String, Error> {
    let mut yaml = Yaml::read(text, options)?;
    yaml.set(path, value)?;
    Ok(yaml.text().to_owned())
}

/// `text` with the value at `path`, keys and indexes split at `.`, set to
/// `value`, after checking that what is written reads back as `value`. The
/// empty path names the document's own value.
fn written(text: &str, path: &str, value: &str) -> String {
    let steps: Vec<&str> = path.split('.').filter(|step| !step.is_empty()).collect();
    let written = set(text, &steps, Scalar::Text(value), &Options::new())
        .unwrap_or_else(|error| panic!("{text:?}: {}", error.kind()));
    let document = read(&written, &Options::new()).unwrap();
    let mut node = document.root();
    for step in &steps {
        node = match step.parse() {
            Ok(index) => node.item(index),
            Err(_) => node.get(step),
        }
        .unwrap();
    }
    assert_eq!(node.as_str(), Some(value), "{written:?}");
    written
}

#[test]
fn a_text_written_over_a_literal_block_stays_one_at_its_column() {
    assert_eq!(
        written("title: |\n    a\n    b\nx: y\n", "title", "c\nd\n"),
        "title: |\n    c\n    d\nx: y\n"
    );
}

#[test]
fn the_chomping_indicator_says_how_the_new_text_ends() {
    let text = "a: |+\n  x\n\nb: 1\n";
    assert_eq!(written(text, "a", "y"), "a: |-\n  y\n\nb: 1\n");
    assert_eq!(written(text, "a", "y\n"), "a: |\n  y\n\nb: 1\n");
    let text = "a: |-\n  x\nb: 1\n";
    assert_eq!(written(text, "a", "y\n\n"), "a: |+\n  y\n\nb: 1\n");
    assert_eq!(written(text, "a", "y\n\n\n"), "a: |+\n  y\n\n\nb: 1\n");
}

#[test]
fn a_text_of_nothing_or_of_line_ends_alone_is_a_block_of_no_lines() {
    let text = "a: |\n  x\nb: 1\n";
    assert_eq!(written(text, "a", ""), "a: |-\nb: 1\n");
    assert_eq!(written(text, "a", "\n"), "a: |+\n\nb: 1\n");
    assert_eq!(written(text, "a", "\n\n"), "a: |+\n\n\nb: 1\n");
}

#[test]
fn a_text_of_nothing_is_quoted_where_a_deeper_line_after_the_block_would_be_read_as_its_own() {
    // A tab is no indentation, so the line it is on holds something, a
    // space deep: the first line a block of no lines would be read from.
    assert_eq!(written("a: >\n  x\n \t\n", "a", ""), "a: ''\n \t\n");
    // So would a comment that stands deeper than the key and less deep
    // than the block's lines.
    let text = "a: |\n    x\n  # c\nb: 1\n";
    assert_eq!(written(text, "a", ""), "a: ''\n  # c\nb: 1\n");
    // A text of lines says where they start, and the comment stays one.
    assert_eq!(written(text, "a", "y"), "a: |-\n    y\n  # c\nb: 1\n");
    // A block that says its indentation reads no line less deep than that.
    assert_eq!(written("a: >2\n  x\n \t\n", "a", ""), "a: ''\n \t\n");
    // Nor does any block of no lines read a tab right after its header.
    let text = "a: |\n  x\n\t\nb: 1\n";
    assert_eq!(written(text, "a", ""), "a: ''\n\t\nb: 1\n");
    let text = "a: |\n  x\n\t# c\nb: 1\n";
    assert_eq!(written(text, "a", ""), "a: ''\n\t# c\nb: 1\n");
}

#[test]
fn a_text_that_keeps_its_line_ends_is_quoted_where_blank_lines_follow() {
    let text = "a: |\n  x\n\nb: 1\n";
    assert_eq!(written(text, "a", "y\n\n"), "a: \"y\\n\\n\"\n\nb: 1\n");
    let text = "a: |\n  x\n \nb: 1\n";
    assert_eq!(written(text, "a", "y\n\n"), "a: \"y\\n\\n\"\n \nb: 1\n");
}

#[test]
fn the_comment_after_the_mark_stays() {
    assert_eq!(
        written("a: |-  # kept\n  x\nb: 1\n", "a", "y\nz\n"),
        "a: |  # kept\n  y\n  z\nb: 1\n"
    );
}

#[test]
fn a_line_that_starts_with_a_space_is_counted_from_what_holds_the_block() {
    let text = "a:\n  b: |\n      x\n";
    assert_eq!(written(text, "a.b", "  y\n"), "a:\n  b: |4\n        y\n");
    assert_eq!(
        written(text, "a.b", "\n  y\n"),
        "a:\n  b: |4\n\n        y\n"
    );
    let text = "- |\n  x\n- a: |\n    x\n";
    assert_eq!(written(text, "0", " y\n"), "- |2\n   y\n- a: |\n    x\n");
    assert_eq!(written(text, "1.a", " y\n"), "- |\n  x\n- a: |2\n     y\n");
}

#[test]
fn an_indentation_indicator_is_kept() {
    assert_eq!(written("a: |2-\n   x\n", "a", "y\n"), "a: |2\n  y\n");
    assert_eq!(written("a:\n- |1\n  x\n", "a.0", "y"), "a:\n- |1-\n y\n");
}

#[test]
fn a_block_of_no_lines_writes_its_lines_a_step_deeper_than_what_holds_it() {
    assert_eq!(written("a: |\nb: 1\n", "a", "x\n"), "a: |\n  x\nb: 1\n");
    assert_eq!(
        written("c:\n  a: |-\n  b: 1\n", "c.a", "x\n"),
        "c:\n  a: |\n    x\n  b: 1\n"
    );
}

#[test]
fn every_line_of_the_old_block_is_written_over() {
    assert_eq!(
        written("a: |\n  x\n     \n\n  # z\nb: 1\n", "a", "y"),
        "a: |-\n  y\nb: 1\n"
    );
    assert_eq!(
        written("a: |\n  x\n     \nb: 1\n", "a", "y\n"),
        "a: |\n  y\nb: 1\n"
    );
}

#[test]
fn a_block_at_the_end_of_the_text_ends_its_empty_lines() {
    assert_eq!(written("a: |\n  x", "a", "y\n"), "a: |\n  y");
    assert_eq!(written("a: |\n  x", "a", "y"), "a: |-\n  y");
    assert_eq!(written("a: |\n  x", "a", "y\n\n"), "a: |+\n  y\n\n");
    assert_eq!(written("a: |\n  x", "a", "\n"), "a: |+\n\n");
    assert_eq!(written("a: |\n  x\n", "a", "y\n\n"), "a: |+\n  y\n\n");
}

#[test]
fn the_lines_end_as_the_text_s_first_line_does() {
    assert_eq!(
        written("a: |\r\n  x\r\n  y\r\nb: 1\r\n", "a", "c\nd\n"),
        "a: |\r\n  c\r\n  d\r\nb: 1\r\n"
    );
}

#[test]
fn a_tag_s_place_is_taken_by_the_block() {
    let options = Options::new().tags(true);
    assert_eq!(
        set("a: !t |\n  x\n", &["a"], Scalar::Text("y\n"), &options).unwrap(),
        "a: |\n  y\n"
    );
}

#[test]
fn a_text_a_block_cannot_hold_there_is_written_as_any_other_is() {
    let text = "a: |\n  x\nb: 1\n";
    assert_eq!(written(text, "a", "y\r\n"), "a: \"y\\r\\n\"\nb: 1\n");
    assert_eq!(written(text, "a", "y\u{7}\n"), "a: \"y\\a\\n\"\nb: 1\n");
    assert_eq!(written("|\n  x\n", "", "y\n"), "\"y\\n\"\n");
    assert_eq!(written("-\n  |\n   x\n", "0", "y\n"), "-\n  \"y\\n\"\n");
    let deep = "a:\n  b:\n    c:\n      d:\n        e: |\n                  x\n";
    assert_eq!(
        written(deep, "a.b.c.d.e", " y\n"),
        "a:\n  b:\n    c:\n      d:\n        e: \" y\\n\"\n"
    );
}

#[test]
fn a_text_written_over_a_folded_block_stays_one_at_its_column() {
    let text = "title: >\n    one two\n    three\nx: y\n";
    assert_eq!(
        written(text, "title", "een twee drie"),
        "title: >-\n    een twee drie\nx: y\n"
    );
    assert_eq!(
        written(text, "title", "een twee drie\n"),
        "title: >\n    een twee drie\nx: y\n"
    );
    assert_eq!(
        written("a: >-  # kept\n  x\n\nb: 1\n", "a", "y"),
        "a: >-  # kept\n  y\n\nb: 1\n"
    );
    assert_eq!(written("a: >\n  x\n", "a", "y\n\n"), "a: >+\n  y\n\n");
    assert_eq!(written("a: >\n  x\nb: 1\n", "a", "\n"), "a: >+\n\nb: 1\n");
    assert_eq!(written("a: >\n  x\nb: 1\n", "a", ""), "a: >-\nb: 1\n");
}

#[test]
fn a_folded_block_has_an_empty_line_more_for_each_line_end_it_would_join() {
    let text = "a: >\n  x\nb: 1\n";
    assert_eq!(
        written(text, "a", "c\nd\n\ne\n"),
        "a: >\n  c\n\n  d\n\n\n  e\nb: 1\n"
    );
    assert_eq!(
        written(text, "a", "\n\nc\nd"),
        "a: >-\n\n\n  c\n\n  d\nb: 1\n",
        "the line ends before the first line are read as they are"
    );
}

#[test]
fn a_folded_block_has_the_line_ends_around_a_line_that_starts_with_white_space_as_they_are() {
    let text = "a: >\n  x\nb: 1\n";
    assert_eq!(
        written(text, "a", "c\n  d\n\n\te\n\nf\ng\n"),
        "a: >\n  c\n    d\n\n  \te\n\n  f\n\n  g\nb: 1\n"
    );
    assert_eq!(
        written(text, "a", " c\nd"),
        "a: >2-\n   c\n  d\nb: 1\n",
        "a first line that starts with a space names the indentation"
    );
    assert_eq!(written(text, "a", "\tc\nd"), "a: >2-\n  \tc\n  d\nb: 1\n");
}

#[test]
fn a_text_a_folded_block_cannot_hold_there_is_written_as_any_other_is() {
    let text = "a: >\n  x\nb: 1\n";
    assert_eq!(written(text, "a", "y\r\n"), "a: \"y\\r\\n\"\nb: 1\n");
    assert_eq!(written(">\n  x\n", "", "y"), "y\n");
    let text = "a: >\n  x\n\nb: 1\n";
    assert_eq!(written(text, "a", "y\n\n"), "a: \"y\\n\\n\"\n\nb: 1\n");
}

/// Every text reads back as itself from the block that holds it, and no
/// value after the block changes.
#[test]
fn a_text_of_any_lines_reads_back_from_its_block() {
    const PIECES: [&str; 13] = [
        "word",
        "two words",
        " ",
        "  ",
        "\t",
        "\n",
        "\n",
        "\n\n",
        "é",
        "# x",
        "- a: ",
        "...",
        "'\"",
    ];
    // Each block with its path and what stands before and after it.
    let texts = [
        ("a: MARK\n  x y\n\n  z\nb: 1\n", "a", "a: ", "\nb: 1\n"),
        ("- 1\n- MARK # c\n    x\n", "1", "- 1\n- ", "\n"),
        (
            "a:\n  b: MARK2\n     x\n  c: 2",
            "a.b",
            "a:\n  b: ",
            "\n  c: 2",
        ),
        (
            "a:\r\n- b: MARK-\r\n    x\r\n- c",
            "a.0.b",
            "a:\r\n- b: ",
            "\r\n- c",
        ),
    ];
    let mut seeded = Seeded::new(41);
    for mark in ["|", ">"] {
        for _ in 0..4000 {
            let value: String = (0..seeded.below(9))
                .map(|_| PIECES[seeded.below(PIECES.len())])
                .collect();
            let (text, path, before, after) = texts[seeded.below(texts.len())];
            let text = text.replace("MARK", mark);
            let written = written(&text, path, &value);
            let start = format!("{before}{mark}");
            assert!(written.starts_with(&start), "{value:?} in {written:?}");
            assert!(written.ends_with(after), "{value:?} in {written:?}");
        }
    }
}

#[test]
fn a_tab_after_the_margin_is_part_of_a_line() {
    assert_eq!(written("a: |\n  x\n", "a", "\ty\n"), "a: |2\n  \ty\n");
}

#[test]
fn the_line_ends_are_those_that_follow_the_block() {
    // The text's first line ends in a lone `\r`, and the block's in `\n`:
    // a `\r` written last would read as one line end with that `\n`.
    assert_eq!(written("\r  <: |\n", "<", "x\n\n"), "\r  <: |+\n    x\n\n");
    assert_eq!(
        written("\r  <: |\n", "<", "\n x\ty\n\nz\nw\n\n"),
        "\r  <: |2+\n\n     x\ty\n\n    z\n    w\n\n"
    );
    assert_eq!(
        written("a: |\r  x\r\nb: 1\n", "a", "y\n\n"),
        "a: |+\r\n  y\r\n\r\nb: 1\n"
    );
    assert_eq!(
        written("a: |\n  x\rb: 1\n", "a", "y\n\n"),
        "a: |+\r  y\r\rb: 1\n"
    );
    assert_eq!(
        written("a: 1\r\nb: |\n  x", "b", "y\n\n"),
        "a: 1\r\nb: |+\r\n  y\r\n\r\n"
    );
}
