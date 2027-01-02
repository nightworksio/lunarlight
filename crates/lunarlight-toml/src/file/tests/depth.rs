//! A value deeper than the bound, refused before anything is written, and
//! one as deep as it, written.

use super::*;

/// `inner` within `levels` lists, each its one item.
fn listed(levels: usize, inner: Value) -> Value {
    (0..levels).fold(inner, |inner, _| Value::List(vec![inner]))
}

/// `inner` within `levels` tables, each its one key `k`.
fn tabled(levels: usize, inner: Value) -> Value {
    (0..levels).fold(inner, |inner, _| {
        Value::Table(vec![("k".to_owned(), inner)])
    })
}

/// Takes `value` apart a level at a time, so that a test's value deeper
/// than its stack goes without recursion.
fn dismantle(mut value: Value) {
    while let Value::List(mut items) = value {
        value = items.pop().unwrap_or(Value::Bool(false));
    }
}

#[test]
fn a_value_far_past_the_depth_is_refused_before_anything_is_written() {
    let start = "x = 1\nl = [1]\n";
    let mut file = read(start);
    let value = listed(100_000, text("v"));
    let refusals = [
        file.set(&["x"], &value).unwrap_err(),
        file.put(&["a"], &value).unwrap_err(),
        file.insert(none(), "a", &value).unwrap_err(),
        file.insert_at(none(), 0, "a", &value).unwrap_err(),
        file.push(&["a"], &value).unwrap_err(),
        file.push(&["l"], &value).unwrap_err(),
    ];
    dismantle(value);
    let seen: Vec<_> = refusals
        .iter()
        .map(|error| {
            (
                error.reason(),
                error.at(),
                error.path().map(|path| path.join(".")),
            )
        })
        .collect();
    let refused = |path: &str| {
        (
            Kind::TooDeep {
                most: crate::MOST_DEPTH,
            },
            None::<usize>,
            Some(path.to_owned()),
        )
    };
    let expected = ["x", "a", "a", "a", "a", "l.1"].map(refused);
    assert_eq!(seen, expected);
    assert_eq!(file.text(), start);
}

#[test]
fn a_value_as_deep_as_the_bound_is_written_and_one_deeper_is_refused() {
    let start = "x = 1\n";
    let refused = |value: &Value| {
        let error = read(start).put(&["a"], value).unwrap_err();
        (error.reason(), error.at(), error.fix())
    };
    let deep = (
        Kind::TooDeep {
            most: crate::MOST_DEPTH,
        },
        None,
        None,
    );
    // Lists are written in brackets, which a TOML reader reads as deep as
    // the bound and no deeper.
    let lists = listed(crate::MOST_DEPTH, text("v"));
    let mut file = read(start);
    file.put(&["a"], &lists).unwrap();
    assert_eq!(file.get(&["a"]), Some(lists.clone()));
    assert_eq!(refused(&listed(1, lists.clone())), deep);
    // Tables are written as sections, which a reader reads however deep,
    // but are refused past the bound all the same: no table nested past it
    // is read back.
    let tables = tabled(crate::MOST_DEPTH, text("v"));
    let mut file = read(start);
    file.put(&["a"], &tables).unwrap();
    assert_eq!(file.get(&["a"]), Some(tables.clone()));
    assert_eq!(refused(&tabled(1, tables)), deep);
    // A table written in braces is as deep as any other.
    let inline = Value::Inline(vec![("k".to_owned(), lists.clone())]);
    assert_eq!(refused(&inline), deep);
    // A list pushed where the file has none is one deeper than its item.
    let error = read(start).push(&["a"], &lists).unwrap_err();
    assert_eq!(
        (error.reason(), error.path()),
        (deep.0, Some(&["a".to_owned()][..]))
    );
    // The file's own table names no setting.
    let error = read(start).put(none(), &listed(1, lists)).unwrap_err();
    assert_eq!((error.reason(), error.path()), (deep.0, None));
}

#[test]
fn tables_written_under_a_long_header_stop_at_the_bytes() {
    // The file's header is half its bytes long, and each table written
    // within it names that header again: what is written stops once it
    // passes the bytes, and is refused for them.
    let long = "a".repeat(500_000);
    let start = format!("[{long}]\nx = 1\n");
    let table = |name: usize| {
        let inner = Value::Table(vec![("v".to_owned(), Value::Bool(true))]);
        (format!("c{name}"), inner)
    };
    let value = Value::Table((0..60).map(table).collect());
    let error = read(&start).put(&[long.as_str(), "b"], &value).unwrap_err();
    let limit = Limits::new().most_bytes();
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooLarge { most: limit }, Some(limit))
    );
}
