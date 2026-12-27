//! `Named` derived and written by hand for the same struct read the same
//! rows alike, and refuse the same rows with the same errors.

#[cfg(test)]
mod named {
    use lunarlight_sql::{Columns, Field as _, Named, SqlError, Value};

    /// The struct as an application writes its `impl` by hand.
    mod by_hand {
        use lunarlight_sql::{Columns, Named, SqlError};

        pub struct Note {
            pub id: i64,
            pub owner: String,
            pub rank: Option<i32>,
            pub nick: Option<String>,
            pub done: bool,
            pub data: Vec<u8>,
        }

        impl Named for Note {
            fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
                Ok(Self {
                    id: columns.get("id")?,
                    owner: columns.get("owner_name")?,
                    rank: columns.get("rank")?,
                    nick: match columns.get("nick") {
                        Err(SqlError::Missing { .. }) => None,
                        read => read?,
                    },
                    done: columns.get("done")?,
                    data: columns.get("data")?,
                })
            }
        }
    }

    /// The same struct, its `impl` derived.
    mod derived {
        use lunarlight_moth_derive::Named;

        #[derive(Named)]
        pub struct Note {
            pub id: i64,
            #[column(name = "owner_name")]
            pub owner: String,
            pub rank: Option<i32>,
            #[column(optional)]
            pub nick: Option<String>,
            pub done: bool,
            pub data: Vec<u8>,
        }
    }

    /// A struct declared by a macro, its field's type handed on as one
    /// token: the derive reads through the group the type is handed in.
    macro_rules! wrapped {
        ($name:ident, $field:ident: $ty:ty) => {
            #[derive(lunarlight_moth_derive::Named)]
            struct $name {
                #[column(optional)]
                $field: $ty,
            }
        };
    }

    wrapped!(Maybe, rank: Option<i64>);

    /// What a note holds, whichever module it is of.
    type Held = (i64, String, Option<i32>, Option<String>, bool, Vec<u8>);

    /// A row of `names` and `values` read as the note of `$module`.
    macro_rules! read {
        ($module:ident, $names:expr, $values:expr) => {
            Columns::new($names, $values)
                .and_then(|mut columns| $module::Note::named(&mut columns))
                .map(|note| -> Held {
                    (
                        note.id, note.owner, note.rank, note.nick, note.done, note.data,
                    )
                })
        };
    }

    /// The same row read by both, which answer alike.
    fn both(names: &[&str], values: &[Value]) -> Result<Held, SqlError> {
        let names: Vec<String> = names.iter().map(|&name| name.to_owned()).collect();
        let written = read!(by_hand, &names, values.to_vec());
        let derived = read!(derived, &names, values.to_vec());
        assert_eq!(derived, written, "{names:?}");
        derived
    }

    fn text(text: &str) -> Value {
        Value::Text(text.to_owned())
    }

    fn missing(column: &str) -> Result<Held, SqlError> {
        Err(SqlError::Missing {
            column: column.to_owned(),
        })
    }

    #[test]
    fn a_row_is_read_by_the_names_of_its_columns_in_any_order() {
        let read = both(
            &["data", "NICK", "done", "extra", "rank", "owner_name", "Id"],
            &[
                Value::Bytes(vec![1, 2]),
                text("ad"),
                Value::Integer(1),
                text("passed over"),
                Value::Integer(3),
                text("ada"),
                Value::Integer(7),
            ],
        );
        let held: Held = (
            7,
            "ada".to_owned(),
            Some(3),
            Some("ad".to_owned()),
            true,
            vec![1, 2],
        );
        assert_eq!(read, Ok(held));
    }

    #[test]
    fn an_optional_column_the_statement_leaves_out_is_none() {
        let names = ["id", "owner_name", "rank", "done", "data"];
        let values = [
            Value::Integer(7),
            text("ada"),
            Value::Null,
            Value::Integer(0),
            Value::Bytes(Vec::new()),
        ];
        let held: Held = (7, "ada".to_owned(), None, None, false, Vec::new());
        assert_eq!(both(&names, &values), Ok(held.clone()));

        // The column there and `NULL` is none as well.
        let mut names = names.to_vec();
        names.push("nick");
        let mut values = values.to_vec();
        values.push(Value::Null);
        assert_eq!(both(&names, &values), Ok(held));
    }

    #[test]
    fn a_row_that_is_off_is_refused_alike() {
        let names = ["id", "owner_name", "rank", "done", "data", "nick"];
        let values = [
            Value::Integer(7),
            text("ada"),
            Value::Null,
            Value::Integer(0),
            Value::Bytes(Vec::new()),
            text("ad"),
        ];
        assert!(both(&names, &values).is_ok());

        // A column that is no optional one, left out: the field's own name
        // is none the row is asked for.
        let mut renamed = names;
        renamed[1] = "owner";
        assert_eq!(both(&renamed, &values), missing("owner_name"));
        // A column read as an `Option` that is not marked `optional` is
        // asked for as well.
        assert_eq!(both(&names[..2], &values[..2]), missing("rank"));

        let mut null = values.clone();
        null[0] = Value::Null;
        let column = "id".to_owned();
        assert_eq!(both(&names, &null), Err(SqlError::Null { column }));

        let mut mistyped = values.clone();
        mistyped[3] = Value::Integer(2);
        assert_eq!(
            both(&names, &mistyped),
            Err(SqlError::Mistyped {
                column: "done".to_owned(),
                wanted: bool::wanted()
            })
        );

        let mut twice = names;
        twice[2] = "ID";
        let column = "id".to_owned();
        assert_eq!(both(&twice, &values), Err(SqlError::Twice { column }));
    }

    #[test]
    fn an_optional_column_that_is_there_and_off_is_refused_and_not_none() {
        let names = ["id", "owner_name", "rank", "done", "data", "nick"];
        let mut values = vec![
            Value::Integer(7),
            text("ada"),
            Value::Null,
            Value::Integer(0),
            Value::Bytes(Vec::new()),
            Value::Integer(5),
        ];
        assert_eq!(
            both(&names, &values),
            Err(SqlError::Mistyped {
                column: "nick".to_owned(),
                wanted: String::wanted()
            })
        );

        let mut twice = names.to_vec();
        twice.push("Nick");
        values[5] = text("ad");
        values.push(text("ad"));
        let column = "nick".to_owned();
        assert_eq!(both(&twice, &values), Err(SqlError::Twice { column }));
    }

    #[test]
    fn a_type_a_macro_hands_on_is_read_as_it_is_written() {
        let names = ["rank".to_owned()];
        let mut columns = Columns::new(&names, vec![Value::Integer(4)]).unwrap();
        assert_eq!(Maybe::named(&mut columns).unwrap().rank, Some(4));
        let mut columns = Columns::new(&names[..0], Vec::new()).unwrap();
        assert_eq!(Maybe::named(&mut columns).unwrap().rank, None);
    }
}
