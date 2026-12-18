use std::error::Error as _;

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
                wanted: "text",
            },
            "unfit",
            "column 1 of a row holds no text",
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
    let database = Database::new(lunarlight_testkit::ScriptedSql::new(Dialect::Sqlite));
    assert_eq!(format!("{database:?}"), "Database { .. }");
    assert_eq!(database.dialect(), Dialect::Sqlite);
    assert_eq!(database.sql().dialect(), Dialect::Sqlite);
    database.sql().finish().unwrap();
}
