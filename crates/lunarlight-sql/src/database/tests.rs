use std::error::Error as _;

use lunarlight_testkit::{ScriptedSql, answered};

use super::*;

const NOTE: &str = "SELECT body FROM notes WHERE owner = $1 AND id = $2";

#[test]
fn a_statement_is_written_as_each_dialect_names_its_parameters() {
    let bound = Bound::rows(NOTE, ("tok-4f9a", 7_i64));
    assert_eq!(
        bound.statement(Dialect::Sqlite),
        Ok(Statement::query(
            "SELECT body FROM notes WHERE owner = ?1 AND id = ?2",
            vec!["tok-4f9a".into(), 7.into()]
        ))
    );
    assert_eq!(
        bound.statement(Dialect::Postgres),
        Ok(Statement::query(NOTE, vec!["tok-4f9a".into(), 7.into()]))
    );
    let change = Bound::change("DELETE FROM notes", ());
    assert_eq!(
        change.statement(Dialect::Postgres),
        Ok(Statement::change("DELETE FROM notes", vec![]))
    );
}

#[test]
fn a_statement_that_came_written_is_handed_over_as_it_is() {
    for statement in [
        Statement::change("DELETE FROM notes WHERE id = ?1", vec![7.into()]),
        Statement::query("SELECT $2", Vec::new()),
    ] {
        for dialect in [Dialect::Sqlite, Dialect::Postgres] {
            assert_eq!(
                Bound::from(statement.clone()).statement(dialect),
                Ok(statement.clone())
            );
        }
    }
}

#[test]
fn a_parameter_without_a_value_is_refused() {
    for (sql, number) in [
        ("SELECT $1, $2", 2),
        ("SELECT $0, $1", 0),
        ("SELECT $1, $3", 3),
    ] {
        assert_eq!(
            Bound::rows(sql, (1_i64,)).statement(Dialect::Sqlite),
            Err(SqlError::Unbound { number }),
            "{sql}"
        );
    }
}

#[test]
fn a_value_without_a_parameter_is_refused() {
    for (sql, number) in [("SELECT $1", 2), ("SELECT $2", 1), ("SELECT '$1'", 1)] {
        assert_eq!(
            Bound::rows(sql, (1_i64, 2_i64)).statement(Dialect::Postgres),
            Err(SqlError::Unused { number }),
            "{sql}"
        );
    }
    assert_eq!(
        Bound::rows("SELECT $1, $1", (1_i64,)).statement(Dialect::Postgres),
        Ok(Statement::query("SELECT $1, $1", vec![1.into()]))
    );
}

#[test]
fn a_bound_statement_shows_no_value() {
    let shown = format!("{:?}", Bound::rows(NOTE, ("tok-4f9a", 7_i64)));
    assert!(!shown.contains("tok-4f9a"), "{shown}");
    assert!(shown.contains(NOTE), "{shown}");
}

#[test]
fn each_error_has_its_kind_and_says_what_went_wrong() {
    let away = StoreError::unavailable("no answer in 5s");
    for (error, kind, said) in [
        (
            SqlError::Unbound { number: 3 },
            "unbound",
            "the statement names the parameter $3, and no value is given for it",
        ),
        (
            SqlError::Unused { number: 2 },
            "unused",
            "value 2 is given, and the statement names no parameter $2",
        ),
        (
            SqlError::Width {
                wanted: 2,
                found: 3,
            },
            "width",
            "a row of 3 columns was read as one of 2",
        ),
        (
            SqlError::Unfit {
                column: 1,
                wanted: String::wanted(),
            },
            "unfit",
            "column 1 of a row holds no text",
        ),
        (
            SqlError::Unnamed,
            "unnamed",
            "the database named no column of the rows it answered",
        ),
        (
            SqlError::Twice {
                column: "id".to_owned(),
            },
            "twice",
            "a row has two columns `id`",
        ),
        (
            SqlError::Missing {
                column: "owner".to_owned(),
            },
            "missing",
            "a row has no column `owner`",
        ),
        (
            SqlError::Taken {
                column: "owner".to_owned(),
            },
            "taken",
            "the column `owner` of a row was read twice",
        ),
        (
            SqlError::Null {
                column: "rank".to_owned(),
            },
            "null",
            "the column `rank` of a row holds NULL, and is read as a value",
        ),
        (
            SqlError::Mistyped {
                column: "rank".to_owned(),
                wanted: i64::wanted(),
            },
            "mistyped",
            "the column `rank` of a row holds no an integer",
        ),
        (
            SqlError::NoRow,
            "no_row",
            "the statement answered no row, and one was asked for",
        ),
        (
            SqlError::Rows { found: 2 },
            "rows",
            "the statement answered 2 rows, and one at most was asked for",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("sql.sql.{kind}")
        );
        assert!(error.source().is_none());
    }
    let store = SqlError::from(away.clone());
    assert_eq!(store, SqlError::Store(away.clone()));
    assert_eq!(store.kind(), "store");
    assert_eq!(
        store.to_string(),
        format!("the database did not run the statement: {away}")
    );
    assert_eq!(
        store.source().map(ToString::to_string),
        Some(away.to_string())
    );
}

#[test]
fn a_database_shows_nothing_of_itself() {
    let database = Database::new(ScriptedSql::new(Dialect::Sqlite));
    assert_eq!(format!("{database:?}"), "Database { .. }");
    assert_eq!(database.dialect(), Dialect::Sqlite);
    assert_eq!(database.sql().dialect(), Dialect::Sqlite);
    database.sql().finish().unwrap();
}

/// A note as the database names its columns.
#[derive(Debug, PartialEq)]
struct Note {
    id: i64,
    owner: String,
}

impl Named for Note {
    fn named(columns: &mut crate::Columns<'_>) -> Result<Self, SqlError> {
        Ok(Self {
            id: columns.get("id")?,
            owner: columns.get("owner")?,
        })
    }
}

/// The one column `owner` of a note.
struct Owner(String);

impl Named for Owner {
    fn named(columns: &mut crate::Columns<'_>) -> Result<Self, SqlError> {
        columns.get("owner").map(Self)
    }
}

const NOTES: &str = "SELECT owner, id FROM notes WHERE owner = $1";

/// [`NOTES`], as SQLite is handed it.
const ASKED: &str = "SELECT owner, id FROM notes WHERE owner = ?1";

/// A database that answers [`NOTES`] with `rows`, their columns named as
/// the statement lists them.
fn answering(rows: Vec<Vec<Value>>) -> Database<ScriptedSql> {
    naming(&["owner", "id"], rows)
}

/// A database that answers [`NOTES`] with `rows`, their columns named
/// `names`.
fn naming(names: &[&str], rows: Vec<Vec<Value>>) -> Database<ScriptedSql> {
    let sql = ScriptedSql::new(Dialect::Sqlite);
    let answer = Answer::named(names.iter().copied(), rows);
    Database::new(sql.answering([(ASKED, answer)]))
}

fn note(id: i64) -> Vec<Value> {
    vec!["ada".into(), id.into()]
}

fn ada(id: i64) -> Note {
    Note {
        id,
        owner: "ada".to_owned(),
    }
}

#[test]
fn rows_are_read_by_the_names_the_database_reports() {
    let database = answering(vec![note(1), note(2)]);
    let rows = answered(database.rows_named::<Note>(NOTES, ("ada",)));
    assert_eq!(rows.unwrap(), Ok(vec![ada(1), ada(2)]));
    database.sql().finish().unwrap();
    // The names are the answer's and not the text's: the same statement
    // answered in another order, with a column more, is read by them.
    let wide = vec![vec![7.into(), Value::Null, "ada".into()]];
    let database = naming(&["id", "body", "owner"], wide);
    let rows = answered(database.rows_named::<Note>(NOTES, ("ada",)));
    assert_eq!(rows.unwrap(), Ok(vec![ada(7)]));
    database.sql().finish().unwrap();
    let database = naming(
        &["id", "body", "owner"],
        vec![vec![7.into(), Value::Null, "ada".into()]],
    );
    let one = answered(database.one_named::<Note>(NOTES, ("ada",)));
    assert_eq!(one.unwrap(), Ok(ada(7)));
    database.sql().finish().unwrap();
    let database = answering(vec![]);
    let none = answered(database.rows_named::<Note>(NOTES, ("ada",)));
    assert_eq!(none.unwrap(), Ok(vec![]));
    database.sql().finish().unwrap();
}

#[test]
fn one_named_row_is_found_or_refused() {
    let database = answering(vec![note(1)]);
    let one = answered(database.one_named::<Note>(NOTES, ("ada",)));
    assert_eq!(one.unwrap(), Ok(ada(1)));
    database.sql().finish().unwrap();
    let database = answering(vec![note(1)]);
    let found = answered(database.optional_named::<Note>(NOTES, ("ada",)));
    assert_eq!(found.unwrap(), Ok(Some(ada(1))));
    database.sql().finish().unwrap();
    let database = answering(vec![]);
    let none = answered(database.optional_named::<Note>(NOTES, ("ada",)));
    assert_eq!(none.unwrap(), Ok(None));
    database.sql().finish().unwrap();
    let database = answering(vec![]);
    let no_row = answered(database.one_named::<Note>(NOTES, ("ada",)));
    assert_eq!(no_row.unwrap(), Err(SqlError::NoRow));
    database.sql().finish().unwrap();
    let database = answering(vec![note(1), note(2), note(3)]);
    let many = answered(database.one_named::<Note>(NOTES, ("ada",)));
    assert_eq!(many.unwrap(), Err(SqlError::Rows { found: 3 }));
    database.sql().finish().unwrap();
}

#[test]
fn a_named_row_that_is_not_its_type_is_refused() {
    let database = answering(vec![note(1), vec![Value::Null, 2.into()]]);
    let null = answered(database.rows_named::<Note>(NOTES, ("ada",)));
    assert_eq!(
        null.unwrap(),
        Err(SqlError::Null {
            column: "owner".to_owned()
        })
    );
    database.sql().finish().unwrap();
    let database = answering(vec![vec![1.into()]]);
    let narrow = answered(database.optional_named::<Note>(NOTES, ("ada",)));
    assert_eq!(
        narrow.unwrap(),
        Err(SqlError::Width {
            wanted: 2,
            found: 1
        })
    );
    database.sql().finish().unwrap();
}

#[test]
fn rows_the_database_named_no_column_of_are_refused_as_unnamed() {
    let database = naming(&[], vec![note(1)]);
    let rows = answered(database.rows_named::<Note>(NOTES, ("ada",)));
    assert_eq!(rows.unwrap(), Err(SqlError::Unnamed));
    database.sql().finish().unwrap();
    let database = naming(&[], vec![note(1)]);
    let optional = answered(database.optional_named::<Note>(NOTES, ("ada",)));
    assert_eq!(optional.unwrap(), Err(SqlError::Unnamed));
    database.sql().finish().unwrap();
    let database = naming(&[], vec![note(1)]);
    let one = answered(database.one_named::<Note>(NOTES, ("ada",)));
    assert_eq!(one.unwrap(), Err(SqlError::Unnamed));
    database.sql().finish().unwrap();
    // No row is no row to name: a database that tells its names by its
    // rows answers none of either.
    let database = naming(&[], vec![]);
    let none = answered(database.rows_named::<Note>(NOTES, ("ada",)));
    assert_eq!(none.unwrap(), Ok(vec![]));
    database.sql().finish().unwrap();
    let database = naming(&[], vec![]);
    let none = answered(database.optional_named::<Note>(NOTES, ("ada",)));
    assert_eq!(none.unwrap(), Ok(None));
    database.sql().finish().unwrap();
}

#[test]
fn a_name_two_columns_share_is_refused_where_it_is_asked_for() {
    let twice = Err(SqlError::Twice {
        column: "id".to_owned(),
    });
    let joined = || {
        naming(
            &["owner", "id", "id"],
            vec![vec!["ada".into(), 1.into(), 2.into()]],
        )
    };
    let database = joined();
    let rows = answered(database.rows_named::<Note>(NOTES, ("ada",)));
    assert_eq!(rows.unwrap(), twice);
    database.sql().finish().unwrap();
    // A type that asks for neither of the two reads the row.
    let database = joined();
    let owner = answered(database.one_named::<Owner>(NOTES, ("ada",)));
    assert_eq!(owner.unwrap().map(|owner| owner.0), Ok("ada".to_owned()));
    database.sql().finish().unwrap();
}

#[test]
fn a_named_statement_whose_values_do_not_fit_is_not_sent() {
    let database = Database::new(ScriptedSql::new(Dialect::Postgres));
    let unbound = answered(database.one_named::<Note>(NOTES, ()));
    assert_eq!(unbound.unwrap(), Err(SqlError::Unbound { number: 1 }));
    let unbound = answered(database.rows_named::<Note>(NOTES, ()));
    assert_eq!(unbound.unwrap(), Err(SqlError::Unbound { number: 1 }));
    assert_eq!(database.sql().sent(), Vec::<Vec<Statement>>::new());
    database.sql().finish().unwrap();
}

#[test]
fn a_scalar_is_the_one_value_of_the_one_row() {
    let count = "SELECT count(*) AS n FROM notes";
    let scripted = |rows| {
        let sql = ScriptedSql::new(Dialect::Postgres);
        Database::new(sql.answering([(count, Answer::rows(rows))]))
    };
    let database = scripted(vec![vec![3.into()]]);
    let three = answered(database.scalar::<i64>(count, ()));
    assert_eq!(three.unwrap(), Ok(3));
    database.sql().finish().unwrap();
    let database = scripted(vec![vec![Value::Null]]);
    let nothing = answered(database.scalar::<Option<i64>>(count, ()));
    assert_eq!(nothing.unwrap(), Ok(None));
    database.sql().finish().unwrap();
    let database = scripted(vec![]);
    let no_row = answered(database.scalar::<i64>(count, ()));
    assert_eq!(no_row.unwrap(), Err(SqlError::NoRow));
    database.sql().finish().unwrap();
    let database = scripted(vec![vec![3.into(), 4.into()]]);
    let wide = answered(database.scalar::<i64>(count, ()));
    assert_eq!(
        wide.unwrap(),
        Err(SqlError::Width {
            wanted: 1,
            found: 2
        })
    );
    database.sql().finish().unwrap();
}
