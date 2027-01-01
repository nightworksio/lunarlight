use super::*;
use crate::{Limits, Quoting, Scalar, Yaml};

/// `text` with `value` pushed onto the sequence at `path`, as a file read
/// within `options` pushes it.
fn push(text: &str, path: &[&str], value: Scalar<'_>, options: &Options) -> Result<String, Error> {
    let mut yaml = Yaml::read(text, options)?;
    yaml.push(path, value)?;
    Ok(yaml.text().to_owned())
}

/// `text` with `value` added at `index` of the sequence at `path`, as a
/// file read within `options` adds it.
fn insert_at(
    text: &str,
    path: &[&str],
    index: usize,
    value: Scalar<'_>,
    options: &Options,
) -> Result<String, Error> {
    let mut yaml = Yaml::read(text, options)?;
    yaml.insert_at(path, index, value)?;
    Ok(yaml.text().to_owned())
}

/// `text` without the item at `index` of the sequence at `path`, as a file
/// read within `options` takes it out.
fn remove_at(text: &str, path: &[&str], index: usize, options: &Options) -> Result<String, Error> {
    let mut yaml = Yaml::read(text, options)?;
    yaml.remove_at(path, index)?;
    Ok(yaml.text().to_owned())
}

fn steps(path: &str) -> Vec<&str> {
    path.split('.').filter(|step| !step.is_empty()).collect()
}

fn pushed(text: &str, path: &str, value: Scalar<'_>) -> Result<String, &'static str> {
    push(text, &steps(path), value, &Options::new()).map_err(|error| error.kind())
}

fn removed(text: &str, path: &str, index: usize) -> Result<String, &'static str> {
    remove_at(text, &steps(path), index, &Options::new()).map_err(|error| error.kind())
}

/// A list a person keeps, with a comment for each item.
const KEPT: &str = "\
hosts:
  # First.
  - a # one
  # Second.
  - b

  # Third.
  - c
port: 80
";

#[test]
fn an_item_added_changes_no_other_byte() {
    for (index, before) in [(0, "  # First."), (1, "  # Second."), (3, "port: 80")] {
        let written = insert_at(
            KEPT,
            &["hosts"],
            index,
            Scalar::Text("new"),
            &Options::new(),
        )
        .unwrap();
        assert_eq!(
            written,
            KEPT.replace(before, &format!("  - new\n{before}")),
            "{index}"
        );
    }
}

#[test]
fn an_item_taken_out_leaves_every_comment_but_its_own() {
    for (index, line) in ["  - a # one\n", "  - b\n", "  - c\n"].iter().enumerate() {
        assert_eq!(
            removed(KEPT, "hosts", index).unwrap(),
            KEPT.replace(line, "")
        );
    }
}

#[test]
fn a_sequence_emptied_is_filled_again() {
    let empty = removed("a: # why\n  - x\nb: 1\n", "a", 0).unwrap();
    assert_eq!(empty, "a: [] # why\nb: 1\n");
    let filled = pushed(&empty, "a", Scalar::Text("y")).unwrap();
    assert_eq!(filled, "a: [y] # why\nb: 1\n");
}

#[test]
fn an_item_is_written_so_that_it_reads_back() {
    for text in [
        "", " ", "a: b", "- x", "1", "~", "x # y", "#", "l1\nl2\n", "'", "a, b]", "\u{85}", "...",
        "a:",
    ] {
        for list in ["- a\n", "[a]\n", "a:\n- b\n", "a: [\n  b\n]\n"] {
            let path = if list.starts_with("a:") { "a" } else { "" };
            let written = pushed(list, path, Scalar::Text(text)).unwrap();
            let document = read(&written, &Options::new()).unwrap();
            let item = steps(path)
                .iter()
                .try_fold(document.root(), |node, step| node.get(step))
                .and_then(|node| node.item(1))
                .unwrap();
            assert_eq!(item.as_str(), Some(text), "{written}");
        }
    }
    let options = Options::new().quoting(Quoting::Yaml11);
    let written = push("- a\n", &[], Scalar::Text("no"), &options).unwrap();
    assert_eq!(written, "- a\n- 'no'\n");
}

#[test]
fn a_text_that_says_anything_but_the_item_added_is_refused_at_the_sequence() {
    let text = "a:\n  - b\n";
    let old = events(text);
    let list = List::find(text, &old, &["a"]).unwrap();
    let pieces = [Piece::Scalar(Scalar::Text("c"))];
    let checked = |written: &str| {
        let options = Options::new();
        let checked = list.checked(written.to_owned(), list.close, &pieces, &options);
        let checked = checked.map(|(written, _)| written);
        checked.map_err(|error| (error.reason(), error.at()))
    };
    let right = "a:\n  - b\n  - c\n";
    assert_eq!(checked(right).as_deref(), Ok(right));
    // The item before it changed, the one added is another, or none is.
    for wrong in ["a:\n  - x\n  - c\n", "a:\n  - b\n  - x\n", text] {
        assert_eq!(checked(wrong), Err((Kind::Layout, 5)), "{wrong}");
    }
}

#[test]
fn an_edit_that_would_change_another_value_is_refused_at_the_sequence() {
    let refused = |text, path: &str, index| {
        let error = remove_at(text, &steps(path), index, &Options::new()).unwrap_err();
        (error.reason(), error.at())
    };
    // The comment would be read as a line of the block above it.
    let text = "a:\n  - |\n    x\n  - y\n      # c\n";
    assert_eq!(refused(text, "a", 1), (Kind::Layout, 5));
    // The comment is not the item's, and has nowhere to stay.
    assert_eq!(refused("- - a\n  # c\n  - b\n", "0", 0), (Kind::Layout, 2));
    // The bracket is no deeper than its key, and YAML asks for one that is.
    // The reader takes it only behind a plain scalar.
    assert_eq!(refused("a: [\n  x\n  # d\n]\n", "a", 0), (Kind::Layout, 3));
}

#[test]
fn a_path_to_no_sequence_is_refused_by_why_and_where() {
    let refused = |text, path: &str| {
        let error = push(text, &steps(path), Scalar::Null, &Options::new()).unwrap_err();
        (error.kind(), error.at())
    };
    assert_eq!(refused("a: 1\n", "a"), ("mismatch", 3));
    assert_eq!(refused("a: 1\n", "a.b"), ("mismatch", 3));
    assert_eq!(refused("x: 0\na: {b: 1}\n", "a"), ("mismatch", 8));
    assert_eq!(refused("x: 0\na: {b: 1}\n", "a.c"), ("no_path", 8));
    assert_eq!(refused("a: [[1]]\n", "a.1"), ("no_path", 3));
    assert_eq!(refused("a: [[1]]\n", "a.b"), ("mismatch", 3));
    assert_eq!(refused("a: &s [1]\nb: *s\n", "a"), ("shared", 3));
    assert_eq!(refused("a: &s [1]\nb: *s\n", "b"), ("shared", 13));
    assert_eq!(refused("a: &s [[1]]\n", "a.0"), ("shared", 3));
    assert_eq!(refused("a: &s [1]\nb: *s\n", "b.0"), ("shared", 13));
    assert_eq!(refused("# none\n", ""), ("empty", 7));
    assert_eq!(refused("[", "").0, "syntax");
}

#[test]
fn an_item_that_holds_an_anchor_is_not_taken_out() {
    let text = "a:\n  - 1\n  - {b: &b 2}\n  - &c [3]\n  - &d {}\n  - *b\n";
    for (index, at) in [(1, 17), (2, 27), (3, 38)] {
        let error = remove_at(text, &["a"], index, &Options::new()).unwrap_err();
        assert_eq!((error.kind(), error.at()), ("shared", at), "{index}");
    }
    assert_eq!(removed(text, "a", 4).unwrap(), text.replace("  - *b\n", ""));
}

#[test]
fn the_text_that_would_be_written_is_held_to_the_bounds() {
    let options = |bytes| Options::new().limits(Limits::default().bytes(bytes).depth(4));
    let added = |bytes| push("- a\n", &[], Scalar::Text("b"), &options(bytes));
    assert_eq!(added(8).unwrap(), "- a\n- b\n");
    assert_eq!(added(7).unwrap_err().reason(), Kind::TooLarge { limit: 7 });
    // `[]` is longer than an item written as nothing.
    let emptied = |bytes| remove_at("a:\n-", &["a"], 0, &options(bytes));
    assert_eq!(emptied(6).unwrap(), "a: []\n");
    assert_eq!(
        emptied(5).unwrap_err().reason(),
        Kind::TooLarge { limit: 5 }
    );
}
