//! Where a key or an item is added: beside what is there, whatever its
//! neighbours are written as.

use super::*;

/// A key put beside the first of a text that starts with a byte order mark
/// stands at the column of the keys, which the mark is no part of.
#[test]
fn a_key_is_put_at_the_column_of_keys_after_a_byte_order_mark() {
    let options = Options::new();
    assert_eq!(
        put("\u{feff}: :", &["new", "web"], Scalar::Text("x"), &options),
        Ok("\u{feff}: :\nnew:\n  web: x\n".to_owned())
    );
    assert_eq!(
        put("\u{feff}a: 1\n", &["b"], Scalar::Integer(2), &options),
        Ok("\u{feff}a: 1\nb: 2\n".to_owned())
    );
}

#[test]
fn a_key_is_added_to_its_own_mapping_after_a_block_a_key_less_indented_follows() {
    assert_eq!(
        put_in(
            "- a:\n    k: |\n  b:\n    k: x\n",
            "0.a.new",
            Scalar::Integer(1)
        ),
        Ok("- a:\n    k: |\n    new: 1\n  b:\n    k: x\n".to_owned())
    );
    assert_eq!(
        put_in("-\r a: \r  k: >\r b: 1\r", "0.a.new", Scalar::Integer(1)),
        Ok("-\r a: \r  k: >\r  new: 1\r b: 1\r".to_owned())
    );
    // White space that ends the text is no line a key follows on.
    assert_eq!(
        put_in("a:\n  k: |+\n    x\n   ", "a.new", Scalar::Integer(1)),
        Ok("a:\n  k: |+\n    x\n  new: 1\n".to_owned())
    );
    // Nor is a line whose indentation a tab follows: the parser ends the
    // block before it.
    assert_eq!(
        put_in(
            "a:\n  k: |\n    x\n  \t# c\nb: 1\n",
            "a.new",
            Scalar::Integer(1)
        ),
        Ok("a:\n  k: |\n    x\n  \t# c\n  new: 1\nb: 1\n".to_owned())
    );
}

#[test]
fn a_key_is_added_after_a_key_written_as_nothing_in_an_indented_mapping() {
    // The text a fuzzer found: the last member of the mapping under `.` is
    // a key written as nothing, whose `:` has indentation alone before it.
    let text = ".!: \n?#?.!: \n.:\n .:\n :";
    let said = "\u{1}é😀";
    let options = Options::new()
        .limits(Limits::default().bytes(4096).depth(16))
        .values(1000)
        .quoting(Quoting::Yaml11);
    let written = put(text, &["new", said], Scalar::Text(said), &options).unwrap();
    assert_eq!(
        written,
        format!("{text}\nnew:\n \"\\x01é😀\": \"\\x01é😀\"\n"),
        "the keys go after the last line of the mapping before them"
    );
    let document = read(&written, &options).unwrap();
    let root = document.root();
    assert!(root.get(".!").is_some_and(crate::Node::is_null));
    assert!(root.get("?#?.!").is_some_and(crate::Node::is_null));
    let inner = root.get(".").unwrap();
    assert!(inner.get(".").is_some_and(crate::Node::is_null));
    assert!(
        inner.get("").is_some_and(crate::Node::is_null),
        "the key written as nothing stays in its own mapping"
    );
    let beside = root.get("new").and_then(|node| node.get(said));
    assert_eq!(beside.and_then(crate::Node::as_str), Some(said));
}

#[test]
fn a_key_is_added_after_a_value_written_as_nothing_on_a_line_of_the_mapping() {
    // A key written as nothing, in the mapping the key is added to.
    assert_eq!(
        put_in("a:\n  b: 1\n  :\nc: 2\n", "a.new", Scalar::Integer(1)),
        Ok("a:\n  b: 1\n  :\n  new: 1\nc: 2\n".to_owned())
    );
    // The `:` of a key after `?`, on a line of its own.
    assert_eq!(
        put_in("x:\n  ? a\n  :\ny: 1\n", "x.new", Scalar::Integer(1)),
        Ok("x:\n  ? a\n  :\n  new: 1\ny: 1\n".to_owned())
    );
}

#[test]
fn a_key_is_added_before_what_is_less_indented_than_a_value_written_as_nothing() {
    // A key without a `:` has its value where the next thing is written,
    // which is a line of the mapping around its own.
    assert_eq!(
        put_in("x:\n  a:\n    ? k\n  b: 1\n", "x.a.new", Scalar::Integer(1)),
        Ok("x:\n  a:\n    ? k\n    new: 1\n  b: 1\n".to_owned())
    );
    assert_eq!(
        put_in("x:\n  a:\n   ? k\n  b: 1\n", "x.a.new", Scalar::Integer(1)),
        Ok("x:\n  a:\n   ? k\n   new: 1\n  b: 1\n".to_owned()),
        "one column less deep than the mapping's keys is outside it"
    );
    // So is a `:` there, which is the next mapping's key written as nothing
    // and no `:` of the key before it.
    assert_eq!(
        put_in("x:\n  a:\n   ? k\n  : 1\n", "x.a.new", Scalar::Integer(1)),
        Ok("x:\n  a:\n   ? k\n   new: 1\n  : 1\n".to_owned())
    );
    // An item written as nothing is in no mapping.
    assert_eq!(
        put_in(
            "x:\n  a:\n    k:\n      -\n  b: 1\n",
            "x.a.new",
            Scalar::Integer(1)
        ),
        Ok("x:\n  a:\n    k:\n      -\n    new: 1\n  b: 1\n".to_owned())
    );
}

#[test]
fn a_key_is_added_before_a_comment_a_block_ends_at() {
    // A block's span ends at a comment less indented than its lines, which
    // is deeper than the mapping's keys and no line of the block.
    assert_eq!(
        put_in(
            "a:\n  k: |\n    x\n   # c\nb: 1\n",
            "a.new",
            Scalar::Integer(1)
        ),
        Ok("a:\n  k: |\n    x\n  new: 1\n   # c\nb: 1\n".to_owned())
    );
}

#[test]
fn a_written_text_that_says_more_than_the_edit_is_not_kept() {
    let three = Tree::from(Scalar::Integer(3));
    let check = |text: &str, written: &str, at: Range<usize>, pieces: Vec<Piece<'_>>| {
        let made = Made {
            written: written.to_owned(),
            pieces,
            events: at,
            at: 0,
        };
        let document = text.starts_with('a');
        kept(&events(text), &made, document, Quoting::Core)
    };
    let text = "a: 1\nb: 2\n";
    // Of `a`'s value, the fifth event.
    let set = |written| check(text, written, 4..5, pieces(&[], &three));
    assert!(set("a: 3\nb: 2\n"));
    assert!(!set("a: 3\nb: 4\n"));
    assert!(!set("a: 1\nb: 3\n"));
    // Before the mapping's end, the eighth.
    let keys = |written, path: &[&str]| check(text, written, 7..7, inner(&pieces(path, &three)));
    assert!(keys("a: 1\nb: 2\nc: 3\n", &["c"]));
    assert!(!keys("a: 1\nb: 4\nc: 3\n", &["c"]));
    assert!(!keys("a: 1\nc: 3\nb: 2\n", &["c"]));
    assert!(!keys("a: 1\nb: 2\nc: 3\n", &["x"]));
    // Before the end of the stream, of a text that holds no document.
    let whole = |written| check("# none\n", written, 1..1, pieces(&["c"], &three));
    assert!(whole("# none\nc: 3\n"));
    assert!(!whole("# none\nc: 4\n"));
    assert!(!whole("# none\n- c\n"));
    assert!(!whole("# none\n"));
}

#[test]
fn a_mapping_with_a_key_twice_is_refused_once_it_is_read_back() {
    let one = || Tree::from(Scalar::Integer(1));
    let mut yaml = Yaml::read("a: 1\n", &Options::new()).unwrap();
    let twice = Tree::Mapping(vec![("k", one()), ("k", one())]);
    let refused = yaml.set(&["a"], twice).unwrap_err();
    assert_eq!(refused.reason(), Kind::DuplicateKey);
    assert_eq!(yaml.text(), "a: 1\n");
}

#[test]
fn a_key_is_put_before_the_member_at_an_index_or_after_the_last() {
    assert_eq!(Adds::Last.before(2), Ok(None));
    assert_eq!(Adds::Nothing.before(2), Ok(None));
    assert_eq!(Adds::At(0).before(2), Ok(Some(0)));
    assert_eq!(Adds::At(1).before(2), Ok(Some(1)));
    assert_eq!(Adds::At(2).before(2), Ok(None));
    assert_eq!(Adds::At(3).before(2), Err(Kind::NoPath));
    let options = Options::new();
    let mut yaml = Yaml::read("# none", &options).unwrap();
    let refused = yaml.put_at::<&str>(&[], 0, Scalar::Null).unwrap_err();
    assert_eq!((refused.reason(), refused.at()), (Kind::Empty, 6));
    yaml.put_at(&["b"], 0, Scalar::Null).unwrap();
    yaml.put_at(&["a"], 0, Scalar::Null).unwrap();
    assert_eq!(yaml.text(), "a: null\n# none\nb: null\n");
}

#[test]
fn a_key_is_added_after_a_key_written_as_nothing_whose_colon_starts_its_line() {
    for (text, written) in [
        (":", ":\nnew: 1\n"),
        ("a: 1\n:\nb: 2\n", "a: 1\n:\nb: 2\nnew: 1\n"),
        ("\r:", "\r:\rnew: 1\r"),
        (": \n\r", ": \nnew: 1\n\r"),
    ] {
        let put = put_in(text, "new", Scalar::Integer(1));
        assert_eq!(put.as_deref(), Ok(written), "{text:?}");
    }
}
