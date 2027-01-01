//! The statements of one transaction, one after the other.

use lunarlight_store::{Answer, Answers, Statement, StoreError, Value};
use lunarlight_store_sqlite_dialect as sqlite;

/// The rows a statement returned.
pub(crate) type Rows = Vec<Vec<Value>>;

/// What a statement returned: the names of its columns, as the storage
/// reports them, and its rows.
pub(crate) type Returned = (Vec<String>, Rows);

/// How many rows were changed since the database was opened, and by the last
/// statement that changes any.
const COUNTS: &str = "SELECT total_changes(), changes()";

/// The first row whose foreign key is wrong, of the tables that have one which may
/// be wrong until the transaction ends.
const WRONG: &str = "
    SELECT 1 FROM sqlite_schema AS tables, pragma_foreign_key_check(tables.name)
    WHERE tables.type = 'table' AND (
        tables.sql LIKE '%DEFERRED%'
        OR (SELECT defer_foreign_keys FROM pragma_defer_foreign_keys)
    ) LIMIT 1";

/// Runs `statements` with `run`, which answers what one returned, and answers
/// each.
///
/// The transaction of the one who calls this is to be rolled back where it fails.
pub(crate) fn transacted(
    statements: &[Statement],
    run: &dyn Fn(&Statement) -> Result<Returned, StoreError>,
) -> Result<Vec<Answer>, StoreError> {
    let asked = |sql: &str| run(&Statement::query(sql, vec![])).map(|(_, rows)| rows);
    let begun = asked(COUNTS)?;
    let mut before = begun.clone();
    let mut answers = Vec::new();
    for (place, statement) in (1..).zip(statements) {
        let (names, rows) = run(statement).map_err(|error| error.at_statement(place))?;
        let after = asked(COUNTS)?;
        answers.push(match statement.answers {
            Answers::Rows => Answer::named(names, rows),
            Answers::Changes => {
                let changed = changed(&before, &after);
                Answer::changed(changed.map_err(|error| error.at_statement(place))?)
            }
        });
        before = after;
    }
    // An object is reset when its transaction ends with a wrong foreign key, and
    // the code in it is not told. So it is looked for before that.
    if before != begun && !asked(WRONG)?.is_empty() {
        return Err(StoreError::refused("FOREIGN KEY constraint failed"));
    }
    Ok(answers)
}

/// How many rows a statement changed itself, of the counts `before` and `after`
/// it, as SQLite's rule for them says.
///
/// # Errors
///
/// Where the counts are other than integers, so no count can be told: the
/// statement ran, and is rolled back with the rest.
fn changed(before: &Rows, after: &Rows) -> Result<u64, StoreError> {
    let count = |rows: &Rows, index: usize| {
        let count = rows.first().and_then(|row| row.get(index));
        count.cloned().unwrap_or(Value::Null)
    };
    let moved = sqlite::moved(&count(before, 0), &count(after, 0))?;
    sqlite::changed(moved, &count(after, 1))
}

// Over a SQLite of its own, which needs a C compiler no worker has.
#[cfg(not(target_family = "wasm"))]
#[cfg(test)]
mod tests {
    use lunarlight_store::FailedKind;
    use rusqlite::Connection;

    use super::*;

    /// A SQLite whose keys are kept, as an object's are.
    fn database(made: &str) -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = on")
            .unwrap();
        connection.execute_batch(made).unwrap();
        connection.execute_batch("BEGIN").unwrap();
        connection
    }

    fn run(connection: &Connection, one: &Statement) -> Result<Returned, StoreError> {
        let mut prepared = connection.prepare(&one.sql).map_err(StoreError::refused)?;
        let columns = prepared.column_count();
        let names = prepared.column_names();
        let names: Vec<String> = names.map(str::to_owned).collect();
        let rows = prepared
            .query_map([], |row| {
                (0..columns)
                    .map(|at| row.get(at).map(Value::Integer))
                    .collect()
            })
            .map_err(StoreError::refused)?;
        let rows = rows.collect::<Result<_, _>>();
        Ok((names, rows.map_err(StoreError::refused)?))
    }

    fn transact(made: &str, statements: &[Statement]) -> Result<Vec<Answer>, StoreError> {
        let connection = database(made);
        transacted(statements, &|one| run(&connection, one))
    }

    fn change(sql: &str) -> Statement {
        Statement::change(sql, vec![])
    }

    const NOTES: &str = "
        CREATE TABLE notes (id INTEGER PRIMARY KEY,
            parent INTEGER REFERENCES notes (id) ON DELETE CASCADE);
        CREATE TABLE late (id INTEGER PRIMARY KEY,
            note INTEGER REFERENCES notes (id) DEFERRABLE INITIALLY DEFERRED);
        INSERT INTO notes VALUES (1, NULL), (2, 1), (3, 1);";

    #[test]
    fn each_statement_answers_its_rows_or_its_own_count() {
        let statements = [
            change("CREATE INDEX parents ON notes (parent)"),
            change("DELETE FROM notes WHERE id = 1"),
            change("DELETE FROM notes"),
            Statement::query("INSERT INTO notes (id) VALUES (7) RETURNING id", vec![]),
            change("INSERT INTO notes (id) VALUES (8), (9) RETURNING id"),
            Statement::query("SELECT id, id AS note FROM notes WHERE id > 99", vec![]),
        ];
        // Rows come under the names of their columns, a statement that
        // returned none too, and a count under none whatever it returned.
        let answers = vec![
            Answer::changed(0),
            Answer::changed(1),
            Answer::changed(0),
            Answer::named(["id"], vec![vec![7.into()]]),
            Answer::changed(2),
            Answer::named(["id", "note"], vec![]),
        ];
        assert_eq!(transact(NOTES, &statements), Ok(answers));
    }

    #[test]
    fn a_statement_that_fails_says_which_it_is() {
        let statements = [change("DELETE FROM notes"), change("DELETE FROM old")];
        let error = transact(NOTES, &statements).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        assert!(
            error.reason().starts_with("statement 2: no such table"),
            "{error}"
        );
    }

    #[test]
    fn a_foreign_key_that_is_wrong_at_the_end_is_refused() {
        let wrong = Err(StoreError::refused("FOREIGN KEY constraint failed"));
        let late = change("INSERT INTO late (id, note) VALUES (1, 99)");
        assert_eq!(transact(NOTES, std::slice::from_ref(&late)), wrong);
        let righted = [late, change("INSERT INTO notes (id) VALUES (99)")];
        assert_eq!(
            transact(NOTES, &righted).map(|answers| answers.len()),
            Ok(2)
        );
        let put_off = [
            change("PRAGMA defer_foreign_keys = on"),
            change("INSERT INTO notes (id, parent) VALUES (4, 99)"),
        ];
        assert_eq!(transact(NOTES, &put_off), wrong);
        let dropped = [
            change("PRAGMA defer_foreign_keys = on"),
            change("DROP TABLE notes"),
        ];
        let others = format!("{NOTES} INSERT INTO late VALUES (1, 2);");
        assert_eq!(transact(&others, &dropped), wrong);
    }

    #[test]
    fn a_count_that_is_not_an_integer_is_no_count() {
        let connection = database(NOTES);
        let delete = change("DELETE FROM notes WHERE id = 3");
        let asked = transacted(std::slice::from_ref(&delete), &|one| {
            if one.sql == COUNTS {
                return Ok((vec![], vec![vec![Value::Null, Value::Integer(1)]]));
            }
            run(&connection, one)
        });
        let uncounted = "statement 1: the database did not answer how many rows were changed";
        assert_eq!(asked, Err(StoreError::unavailable(uncounted)));
        let unanswered = transacted(&[delete], &|one| {
            if one.sql == COUNTS {
                return Ok((vec![], vec![]));
            }
            run(&connection, one)
        });
        assert_eq!(unanswered, Err(StoreError::unavailable(uncounted)));
    }

    /// Reading asks no key: the tables that have one to be looked at may be large.
    #[test]
    fn a_transaction_that_changed_nothing_looks_at_no_foreign_key() {
        let connection = database(NOTES);
        let read = Statement::query("SELECT id FROM notes", vec![]);
        let asked = transacted(&[read], &|one| {
            assert!(!one.sql.contains("foreign_key_check"));
            run(&connection, one)
        });
        assert_eq!(asked.map(|answers| answers.len()), Ok(1));
    }
}
