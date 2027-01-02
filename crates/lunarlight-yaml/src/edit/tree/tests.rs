use super::*;

/// Each of `pieces` as a test names one.
fn named(pieces: &[Piece<'_>]) -> Vec<String> {
    let named = |piece: &Piece<'_>| match piece {
        Piece::Open { mapping, empty } => {
            let bracket = if *mapping { "{" } else { "[" };
            format!("{bracket}{}", if *empty { " empty" } else { "" })
        }
        Piece::Close { mapping } => String::from(if *mapping { "}" } else { "]" }),
        Piece::Key(name) => format!("{name}:"),
        Piece::Scalar(value) => value.kind().to_owned(),
    };
    pieces.iter().map(named).collect()
}

#[test]
fn a_value_is_taken_apart_in_the_order_it_is_written_in() {
    let value = Tree::Mapping(vec![
        (
            "a",
            Tree::Sequence(vec![Scalar::Null.into(), Tree::Sequence(vec![])]),
        ),
        ("b", Tree::Mapping(vec![])),
        ("c", Scalar::Bool(true).into()),
    ]);
    let whole = "{ a: [ null [_empty ] ] b: {_empty } c: bool }";
    let expected: Vec<String> = whole
        .split(' ')
        .map(|piece| piece.replace('_', " "))
        .collect();
    assert_eq!(named(&pieces(&[], &value)), expected);
    let scalar = Scalar::Integer(1).into();
    assert_eq!(named(&pieces(&[], &scalar)), ["integer"]);
    assert_eq!(
        named(&pieces(&["x", "y"], &scalar)),
        ["{", "x:", "{", "y:", "integer", "}", "}"]
    );
}

#[test]
fn a_value_shows_its_kind_and_not_what_it_says() {
    let text = Tree::from(Scalar::Text("secret"));
    assert_eq!(format!("{text:?}"), "string");
    assert_eq!(format!("{:?}", Tree::Sequence(vec![text])), "sequence");
    let mapping = Tree::Mapping(vec![("secret", Scalar::Null.into())]);
    assert_eq!(format!("{mapping:?}"), "mapping");
}

#[test]
fn a_key_is_held_to_its_length_as_it_is_written_where_it_goes() {
    let options = Options::new();
    let plain = format!("a,{}", "k".repeat(MOST_KEY_CHARS - 2));
    let keys = |name| pieces(&[name], &Scalar::Null.into());
    assert_eq!(sound(&keys(&plain), false, &options), Ok(()));
    assert_eq!(sound(&keys(&plain), true, &options), Err(Kind::LongKey));
    let longer = format!("{plain}k");
    assert_eq!(sound(&keys(&longer), false, &options), Err(Kind::LongKey));
}

#[test]
fn a_tag_is_one_and_is_taken() {
    let tagged = |tag| [Piece::Scalar(Scalar::Tagged { tag, text: "x" })];
    let taken = Options::new().tags(true);
    assert_eq!(sound(&tagged("!t"), false, &taken), Ok(()));
    assert_eq!(sound(&tagged("t"), false, &taken), Err(Kind::Tag));
    assert_eq!(sound(&tagged("!t"), false, &Options::new()), Err(Kind::Tag));
}

#[test]
fn a_value_is_as_deep_as_the_collections_one_within_another() {
    let scalar = || Tree::from(Scalar::Null);
    assert_eq!(scalar().depth(), 0);
    assert_eq!(Tree::Sequence(Vec::new()).depth(), 1);
    assert_eq!(Tree::Mapping(Vec::new()).depth(), 1);
    let inner = Tree::Sequence(vec![scalar(), Tree::Mapping(vec![("a", scalar())])]);
    assert_eq!(inner.depth(), 2);
    let outer = Tree::Mapping(vec![("a", inner), ("b", scalar())]);
    assert_eq!(outer.depth(), 3);
}
