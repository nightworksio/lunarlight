use super::*;

#[derive(Debug, PartialEq)]
struct Note {
    id: i64,
    owner: String,
    rank: Option<i32>,
}

impl Named for Note {
    fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
        Ok(Self {
            id: columns.get("id")?,
            owner: columns.get("owner")?,
            rank: columns.get("rank")?,
        })
    }
}

/// A type that reads the one column `owner`, as a number.
struct Owner(i64);

impl Named for Owner {
    fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
        columns.get("owner").map(Self)
    }
}

fn row() -> Vec<Value> {
    vec![
        Value::Text("ada".to_owned()),
        Value::Integer(4),
        Value::Integer(7),
    ]
}

#[test]
fn a_row_is_read_by_its_names_in_any_order() {
    let names = ["owner", "rank", "id"].map(str::to_owned);
    assert_eq!(
        read::<Note>(&names, row()),
        Ok(Note {
            id: 7,
            owner: "ada".to_owned(),
            rank: Some(4)
        })
    );
    let mut nulled = row();
    nulled[1] = Value::Null;
    assert_eq!(read::<Note>(&names, nulled).map(|note| note.rank), Ok(None));
    // A column no field names is passed over.
    let wider = ["owner", "rank", "id", "body"].map(str::to_owned);
    let mut wide = row();
    wide.push(Value::Bytes(vec![1]));
    assert_eq!(read::<Note>(&wider, wide).map(|note| note.id), Ok(7));
}

#[test]
fn a_row_of_another_width_than_its_names_is_refused() {
    let names = ["owner", "rank", "id"].map(str::to_owned);
    for (row, found) in [
        (vec![], 0),
        (vec![Value::Null; 2], 2),
        (vec![Value::Null; 4], 4),
    ] {
        assert_eq!(
            read::<Note>(&names, row),
            Err(SqlError::Width { wanted: 3, found })
        );
    }
}

#[test]
fn a_row_with_values_and_no_name_at_all_is_refused_as_unnamed() {
    assert_eq!(read::<Note>(&[], row()), Err(SqlError::Unnamed));
    assert_eq!(read::<Note>(&[], vec![Value::Null]), Err(SqlError::Unnamed));
    // A row of no value under no name is a row, of no column.
    assert_eq!(
        read::<Note>(&[], vec![]),
        Err(SqlError::Missing {
            column: "id".to_owned()
        })
    );
    assert!(Columns::new(&[], vec![]).is_ok());
}

#[test]
fn a_name_is_compared_whatever_the_case_of_its_letters() {
    let names = ["OWNER", "Rank", "id"].map(str::to_owned);
    assert_eq!(read::<Note>(&names, row()).map(|note| note.id), Ok(7));
    let mut columns = Columns::new(&names, row()).unwrap();
    assert_eq!(columns.get::<String>("Owner"), Ok("ada".to_owned()));
    assert_eq!(columns.get::<i64>("ID"), Ok(7));
    // A letter past ASCII is another letter in another case.
    let accented = ["\u{e9}t\u{e9}"].map(str::to_owned);
    let mut columns = Columns::new(&accented, vec![Value::Integer(1)]).unwrap();
    assert_eq!(
        columns.get::<i64>("\u{c9}t\u{e9}"),
        Err(SqlError::Missing {
            column: "\u{c9}t\u{e9}".to_owned()
        })
    );
    assert_eq!(columns.get::<i64>("\u{e9}t\u{e9}"), Ok(1));
}

#[test]
fn a_name_two_columns_share_is_refused_where_a_field_asks_for_it() {
    let twice = || SqlError::Twice {
        column: "id".to_owned(),
    };
    // As a join of two tables answers them: `a.id, owner, b.id`.
    let names = ["id", "owner", "id"].map(str::to_owned);
    let mut columns = Columns::new(&names, row()).unwrap();
    // The other columns of the row are read as ever.
    assert_eq!(columns.get::<i64>("owner"), Ok(4));
    assert_eq!(columns.get::<i64>("id"), Err(twice()));
    // Neither was handed over, so it is refused the same way again.
    assert_eq!(columns.get::<String>("id"), Err(twice()));
    // Two that differ by the case of a letter are one name.
    let cased = ["id", "owner", "ID"].map(str::to_owned);
    let mut columns = Columns::new(&cased, row()).unwrap();
    assert_eq!(columns.get::<i64>("id"), Err(twice()));
    // A type that names no such column reads the row.
    assert_eq!(read::<Owner>(&names, row()).map(|owner| owner.0), Ok(4));
    assert_eq!(read::<Note>(&names, row()), Err(twice()));
}

#[test]
fn a_column_that_cannot_be_read_is_refused_by_its_name() {
    let column = || "owner".to_owned();
    let names = ["owner", "rank", "id"].map(str::to_owned);
    let unnamed = ["who", "rank", "id"].map(str::to_owned);
    assert_eq!(
        read::<Note>(&unnamed, row()),
        Err(SqlError::Missing { column: column() })
    );
    let mut null = row();
    null[0] = Value::Null;
    assert_eq!(
        read::<Note>(&names, null),
        Err(SqlError::Null { column: column() })
    );
    let mut mistyped = row();
    mistyped[0] = Value::Bytes(b"secret-4f9a".to_vec());
    let refused = read::<Note>(&names, mistyped).unwrap_err();
    assert_eq!(
        refused,
        SqlError::Mistyped {
            column: column(),
            wanted: String::wanted()
        }
    );
    assert!(!format!("{refused:?} {refused}").contains("secret"));
    // A value of the right kind that does not fit the type is mistyped too.
    let mut wide = row();
    wide[1] = Value::Integer(i64::MAX);
    assert_eq!(
        read::<Note>(&names, wide),
        Err(SqlError::Mistyped {
            column: "rank".to_owned(),
            wanted: i32::wanted()
        })
    );
}

#[test]
fn every_column_is_found_whatever_the_order_the_names_come_in() {
    let names = ["m", "_id", "Z", "a", "id_2", "ID", "B", ""].map(str::to_owned);
    let row = || (0..8).map(Value::Integer).collect::<Vec<Value>>();
    let mut columns = Columns::new(&names, row()).unwrap();
    for (at, name) in (0_i64..).zip(&names) {
        assert_eq!(columns.get::<i64>(name), Ok(at), "{name}");
    }
    // One that would stand before, between or after them is missing.
    let mut columns = Columns::new(&names, row()).unwrap();
    for column in ["\t", "c", "i", "id_", "zz"] {
        assert_eq!(
            columns.get::<i64>(column),
            Err(SqlError::Missing {
                column: column.to_owned()
            })
        );
    }
    assert_eq!(columns.get::<i64>("z"), Ok(2));
}

#[test]
fn the_rows_of_one_answer_are_each_read_by_the_names_it_has() {
    let names = ["RANK", "owner", "id"].map(str::to_owned);
    let row = |rank: Value, owner: &str, id: i64| vec![rank, owner.into(), id.into()];
    let note = |id, owner: &str, rank| Note {
        id,
        owner: owner.to_owned(),
        rank,
    };
    let rows = vec![row(Value::Integer(4), "ada", 7), row(Value::Null, "bo", 8)];
    assert_eq!(
        read_all::<Note>(&names, rows.clone()),
        Ok(vec![note(7, "ada", Some(4)), note(8, "bo", None)])
    );
    // Each is held to the names' number, and the first refused is told.
    let mut short = rows;
    short[1].pop();
    assert_eq!(
        read_all::<Note>(&names, short),
        Err(SqlError::Width {
            wanted: 3,
            found: 2
        })
    );
    assert_eq!(
        read_all::<Note>(&[], vec![row(Value::Null, "ada", 7)]),
        Err(SqlError::Unnamed)
    );
    assert_eq!(read_all::<Note>(&[], vec![]), Ok(vec![]));
}

#[test]
fn a_column_is_handed_to_one_field() {
    let names = ["owner", "rank", "id"].map(str::to_owned);
    let mut columns = Columns::new(&names, row()).unwrap();
    assert_eq!(columns.get::<String>("owner"), Ok("ada".to_owned()));
    assert_eq!(
        columns.get::<String>("owner"),
        Err(SqlError::Taken {
            column: "owner".to_owned()
        })
    );
    // A column that could not be read is taken all the same.
    assert_eq!(
        columns.get::<String>("id"),
        Err(SqlError::Mistyped {
            column: "id".to_owned(),
            wanted: String::wanted()
        })
    );
    assert_eq!(
        columns.get::<i64>("id"),
        Err(SqlError::Taken {
            column: "id".to_owned()
        })
    );
    assert_eq!(columns.get::<Option<i64>>("rank"), Ok(Some(4)));
}

#[test]
fn a_row_shows_its_names_and_no_value() {
    let names = ["owner"].map(str::to_owned);
    let columns = Columns::new(&names, vec![Value::Text("secret-4f9a".to_owned())]).unwrap();
    let shown = format!("{columns:?}");
    assert!(shown.contains("owner"), "{shown}");
    assert!(!shown.contains("secret-4f9a"), "{shown}");
}
