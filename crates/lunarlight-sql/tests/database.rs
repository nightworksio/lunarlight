//! Statements an application wrote, run over SQLite in memory: their values
//! bound by their types and their rows read back as types, one row asked
//! for and none or several found, statements run together or not at all,
//! and a statement refused alike before it is sent.

#[cfg(test)]
mod database {
    use lunarlight_sql::{Bound, Columns, Database, Field as _, Named, SqlError, Value};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::sendable;

    const NOTES: &str = "CREATE TABLE notes (id INTEGER PRIMARY KEY, owner TEXT NOT NULL, body BLOB, pinned INTEGER NOT NULL, rank INTEGER)";

    async fn notes() -> Database<SqliteSql> {
        let database = Database::new(SqliteSql::in_memory().unwrap());
        database.change(NOTES, ()).await.unwrap();
        for (id, owner, pinned) in [(1_i64, "ada", true), (2, "ada", false), (3, "bo", false)] {
            let changed = database
                .change(
                    "INSERT INTO notes (id, owner, body, pinned, rank) VALUES ($1, $2, $3, $4, $5)",
                    (id, owner, vec![1_u8, 2], pinned, None::<i32>),
                )
                .await
                .unwrap();
            assert_eq!(changed, 1);
        }
        database
    }

    /// A note's row: its id, owner, body, whether it is pinned, and rank.
    type Note = (i64, String, Option<Vec<u8>>, bool, Option<i32>);

    #[tokio::test]
    async fn the_rows_are_read_as_the_types_asked_for() {
        let database = notes().await;
        let rows: Vec<Note> = database
            .rows(
                "SELECT id, owner, body, pinned, rank FROM notes WHERE owner = $1 ORDER BY id",
                ("ada",),
            )
            .await
            .unwrap();
        assert_eq!(
            rows,
            [
                (1, "ada".to_owned(), Some(vec![1, 2]), true, None),
                (2, "ada".to_owned(), Some(vec![1, 2]), false, None),
            ]
        );
        let raw: Vec<Vec<Value>> = database
            .rows("SELECT id FROM notes WHERE id = $1", (3_u8,))
            .await
            .unwrap();
        assert_eq!(raw, [vec![Value::Integer(3)]]);
    }

    #[tokio::test]
    async fn a_parameter_named_twice_and_out_of_order_takes_its_own_value() {
        let database = notes().await;
        let rows: Vec<(i64,)> = database
            .rows(
                "SELECT id FROM notes WHERE owner = $2 AND (id = $1 OR id > $1) AND owner = $2 ORDER BY id",
                (1_i64, "ada"),
            )
            .await
            .unwrap();
        assert_eq!(rows, [(1,), (2,)]);
    }

    #[tokio::test]
    async fn one_row_is_found_or_refused() {
        let database = notes().await;
        let one: (String,) = database
            .one("SELECT owner FROM notes WHERE id = $1", (3_i64,))
            .await
            .unwrap();
        assert_eq!(one, ("bo".to_owned(),));
        let none = database
            .one::<(String,)>("SELECT owner FROM notes WHERE id = $1", (9_i64,))
            .await;
        assert_eq!(none, Err(SqlError::NoRow));
        let many = database
            .one::<(String,)>("SELECT owner FROM notes", ())
            .await;
        assert_eq!(many, Err(SqlError::Rows { found: 3 }));
        let optional: Option<(i64,)> = database
            .optional("SELECT id FROM notes WHERE id = $1", (9_i64,))
            .await
            .unwrap();
        assert_eq!(optional, None);
        let found: Option<(i64,)> = database
            .optional("SELECT id FROM notes WHERE id = $1", (2_i64,))
            .await
            .unwrap();
        assert_eq!(found, Some((2,)));
        let two = database
            .optional::<(i64,)>("SELECT id FROM notes WHERE owner = $1", ("ada",))
            .await;
        assert_eq!(two, Err(SqlError::Rows { found: 2 }));
    }

    #[tokio::test]
    async fn a_row_that_is_not_its_type_is_refused() {
        let database = notes().await;
        let unfit = database
            .rows::<(i64, i64)>("SELECT id, owner FROM notes", ())
            .await;
        assert_eq!(
            unfit,
            Err(SqlError::Unfit {
                column: 2,
                wanted: i64::wanted()
            })
        );
        let narrow = database
            .rows::<(i64,)>("SELECT id, owner FROM notes", ())
            .await;
        assert_eq!(
            narrow,
            Err(SqlError::Width {
                wanted: 1,
                found: 2
            })
        );
        let optional = database
            .optional::<(i64, i64)>("SELECT id, owner FROM notes WHERE id = 1", ())
            .await;
        assert_eq!(
            optional,
            Err(SqlError::Unfit {
                column: 2,
                wanted: i64::wanted()
            })
        );
    }

    #[tokio::test]
    async fn a_change_answers_how_many_rows_it_changed() {
        let database = notes().await;
        let changed = database
            .change(
                "UPDATE notes SET rank = $1 WHERE owner = $2",
                (5_i64, "ada"),
            )
            .await
            .unwrap();
        assert_eq!(changed, 2);
        let ranks: Vec<(Option<i64>,)> = database
            .rows("SELECT rank FROM notes ORDER BY id", ())
            .await
            .unwrap();
        assert_eq!(ranks, [(Some(5),), (Some(5),), (None,)]);
    }

    #[tokio::test]
    async fn statements_together_are_kept_all_or_none() {
        let database = notes().await;
        let refused = database
            .together(&[
                Bound::change("DELETE FROM notes WHERE id = $1", (1_i64,)),
                Bound::change(
                    "INSERT INTO notes (id, owner, pinned) VALUES ($1, $2, 0)",
                    (2_i64, "bo"),
                ),
            ])
            .await;
        assert!(matches!(refused, Err(SqlError::Store(_))), "{refused:?}");
        let left: Vec<(i64,)> = database
            .rows("SELECT id FROM notes ORDER BY id", ())
            .await
            .unwrap();
        assert_eq!(left, [(1,), (2,), (3,)]);
        let answers = database
            .together(&[
                Bound::change("DELETE FROM notes WHERE id = $1", (1_i64,)),
                Bound::rows("SELECT count(*) AS n FROM notes", ()),
            ])
            .await
            .unwrap();
        assert_eq!(answers.first().map(|answer| answer.changed), Some(1));
        assert_eq!(
            answers.get(1).map(|answer| answer.rows.clone()),
            Some(vec![vec![Value::Integer(2)]])
        );
    }

    #[tokio::test]
    async fn a_statement_whose_values_do_not_fit_is_refused_before_it_is_sent() {
        let database = notes().await;
        let unbound = database
            .change("DELETE FROM notes WHERE id = $1 OR id = $2", (1_i64,))
            .await;
        assert_eq!(unbound, Err(SqlError::Unbound { number: 2 }));
        let unused = database
            .rows::<(i64,)>("SELECT id FROM notes WHERE id = $1", (1_i64, 2_i64))
            .await;
        assert_eq!(unused, Err(SqlError::Unused { number: 2 }));
        let together = database
            .together(&[
                Bound::change("DELETE FROM notes", ()),
                Bound::change("DELETE FROM notes WHERE id = $2", (1_i64,)),
            ])
            .await;
        assert_eq!(together, Err(SqlError::Unbound { number: 2 }));
        // Nothing was sent: the first statement deleted nothing.
        let left = database
            .rows::<(i64,)>("SELECT id FROM notes", ())
            .await
            .unwrap();
        assert_eq!(left.len(), 3);
    }

    #[tokio::test]
    async fn a_dollar_in_a_string_is_text() {
        let database = notes().await;
        let rows: Vec<(String, i64)> = database
            .rows(
                "SELECT '$1 and ''$2''', id FROM notes WHERE id = $1",
                (3_i64,),
            )
            .await
            .unwrap();
        assert_eq!(rows, [("$1 and '$2'".to_owned(), 3)]);
    }

    #[tokio::test]
    async fn what_the_database_refuses_is_its_error() {
        let database = notes().await;
        let refused = database.change("DELETE FROM nowhere", ()).await;
        assert!(matches!(refused, Err(SqlError::Store(_))), "{refused:?}");
    }

    #[tokio::test]
    async fn each_future_may_move_to_another_thread() {
        let database = notes().await;
        let rows = sendable(database.rows::<(i64,)>("SELECT id FROM notes", ()));
        assert_eq!(rows.await.map(|rows| rows.len()), Ok(3));
        let one = sendable(database.one::<(i64,)>("SELECT 1 AS one", ()));
        assert_eq!(one.await, Ok((1,)));
        let changed = sendable(database.change("DELETE FROM notes WHERE id = $1", (3_i64,)));
        assert_eq!(changed.await, Ok(1));
        let together = sendable(database.together(&[Bound::rows("SELECT 1 AS one", ())]));
        assert_eq!(together.await.map(|answers| answers.len()), Ok(1));
    }

    /// A note read by the names of its columns.
    #[derive(Debug, PartialEq)]
    struct NoteRow {
        id: i64,
        owner: String,
        pinned: bool,
        rank: Option<i32>,
    }

    impl Named for NoteRow {
        fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
            Ok(Self {
                id: columns.get("id")?,
                owner: columns.get("owner")?,
                pinned: columns.get("pinned")?,
                rank: columns.get("rank")?,
            })
        }
    }

    #[tokio::test]
    async fn rows_are_read_into_a_struct_by_their_columns_names() {
        let database = notes().await;
        let ada: Vec<NoteRow> = database
            .rows_named(
                "SELECT rank, pinned, notes.owner, id FROM notes WHERE owner = $1 ORDER BY id",
                ("ada",),
            )
            .await
            .unwrap();
        assert_eq!(
            ada,
            [
                NoteRow {
                    id: 1,
                    owner: "ada".to_owned(),
                    pinned: true,
                    rank: None
                },
                NoteRow {
                    id: 2,
                    owner: "ada".to_owned(),
                    pinned: false,
                    rank: None
                },
            ]
        );
        let bo: NoteRow = database
            .one_named(
                "SELECT id, upper(owner) AS owner, pinned, id * 10 AS rank FROM notes WHERE id = $1",
                (3_i64,),
            )
            .await
            .unwrap();
        assert_eq!(
            bo,
            NoteRow {
                id: 3,
                owner: "BO".to_owned(),
                pinned: false,
                rank: Some(30)
            }
        );
        let none: Option<NoteRow> = database
            .optional_named(
                "SELECT id, owner, pinned, rank FROM notes WHERE id = $1",
                (9_i64,),
            )
            .await
            .unwrap();
        assert_eq!(none, None);
    }

    #[tokio::test]
    async fn a_named_row_that_is_not_its_struct_is_refused_by_the_column() {
        let database = notes().await;
        let missing = database
            .rows_named::<NoteRow>("SELECT id, owner, pinned FROM notes", ())
            .await;
        assert_eq!(
            missing,
            Err(SqlError::Missing {
                column: "rank".to_owned()
            })
        );
        let null = database
            .rows_named::<NoteRow>("SELECT id, owner, rank AS pinned, rank FROM notes", ())
            .await;
        assert_eq!(
            null,
            Err(SqlError::Null {
                column: "pinned".to_owned()
            })
        );
        let mistyped = database
            .one_named::<NoteRow>(
                "SELECT owner AS id, owner, pinned, rank FROM notes WHERE notes.id = 1",
                (),
            )
            .await;
        assert_eq!(
            mistyped,
            Err(SqlError::Mistyped {
                column: "id".to_owned(),
                wanted: i64::wanted()
            })
        );
        // An expression given no name has the one SQLite gives it, which
        // is no field's.
        let unnamed = database
            .rows_named::<NoteRow>("SELECT id, upper(owner), pinned, rank FROM notes", ())
            .await;
        assert_eq!(
            unnamed,
            Err(SqlError::Missing {
                column: "owner".to_owned()
            })
        );
    }

    #[tokio::test]
    async fn every_column_of_a_table_is_read_by_its_name() {
        let database = notes().await;
        // The table's order is not the struct's, and `body` is no field.
        let all: Vec<NoteRow> = database
            .rows_named("SELECT * FROM notes ORDER BY id", ())
            .await
            .unwrap();
        let ids: Vec<i64> = all.iter().map(|note| note.id).collect();
        assert_eq!(ids, [1, 2, 3]);
        assert_eq!(
            all.first(),
            Some(&NoteRow {
                id: 1,
                owner: "ada".to_owned(),
                pinned: true,
                rank: None
            })
        );
        let made: NoteRow = database
            .one_named(
                "INSERT INTO notes (owner, pinned, rank) VALUES ($1, $2, $3) RETURNING *",
                ("cy", true, 5_i32),
            )
            .await
            .unwrap();
        assert_eq!(
            made,
            NoteRow {
                id: 4,
                owner: "cy".to_owned(),
                pinned: true,
                rank: Some(5)
            }
        );
        // A statement that answers no row is read as none, by any name.
        let absent: Vec<NoteRow> = database
            .rows_named("SELECT * FROM notes WHERE id > $1", (8_i64,))
            .await
            .unwrap();
        assert_eq!(absent, Vec::<NoteRow>::new());
    }

    #[tokio::test]
    async fn a_name_two_columns_share_is_refused_where_a_field_reads_it() {
        let database = notes().await;
        let joined = "SELECT * FROM notes JOIN notes AS other ON other.id = notes.id";
        let twice = database.rows_named::<NoteRow>(joined, ()).await;
        assert_eq!(
            twice,
            Err(SqlError::Twice {
                column: "id".to_owned()
            })
        );
        // Each of the two is read where one is given a name of its own
        // and the struct asks for no name that is there twice.
        let named = "SELECT notes.id, notes.id AS other, notes.owner, notes.pinned, notes.rank \
                     FROM notes JOIN notes AS other ON other.id = notes.id ORDER BY notes.id";
        let rows: Vec<NoteRow> = database.rows_named(named, ()).await.unwrap();
        assert_eq!(rows.len(), 3);
        // A name of another case is the column all the same.
        let cased: NoteRow = database
            .one_named(
                "SELECT id AS ID, owner AS Owner, pinned, rank FROM notes WHERE id = 3",
                (),
            )
            .await
            .unwrap();
        assert_eq!(cased.owner, "bo");
    }

    #[tokio::test]
    async fn a_scalar_is_one_value() {
        let database = notes().await;
        let count: i64 = database
            .scalar("SELECT count(*) AS n FROM notes WHERE owner = $1", ("ada",))
            .await
            .unwrap();
        assert_eq!(count, 2);
        let top: Option<i64> = database
            .scalar("SELECT max(rank) AS top FROM notes", ())
            .await
            .unwrap();
        assert_eq!(top, None);
        let none = database
            .scalar::<i64>("SELECT id FROM notes WHERE id = $1", (9_i64,))
            .await;
        assert_eq!(none, Err(SqlError::NoRow));
    }

    #[tokio::test]
    async fn each_named_future_may_move_to_another_thread() {
        let database = notes().await;
        let sql = "SELECT id, owner, pinned, rank FROM notes WHERE id = 1";
        let rows = sendable(database.rows_named::<NoteRow>(sql, ()));
        assert_eq!(rows.await.map(|rows| rows.len()), Ok(1));
        let optional = sendable(database.optional_named::<NoteRow>(sql, ()));
        assert_eq!(optional.await.map(|row| row.is_some()), Ok(true));
        let one = sendable(database.one_named::<NoteRow>(sql, ()));
        assert_eq!(one.await.map(|row| row.id), Ok(1));
        let scalar = sendable(database.scalar::<i64>("SELECT count(*) AS n FROM notes", ()));
        assert_eq!(scalar.await, Ok(3));
    }
}
