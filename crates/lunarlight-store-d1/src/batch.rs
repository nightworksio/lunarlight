//! A transaction as the batch D1 runs, and its results as answers.

use lunarlight_store::{Answer, Answers, Statement, StoreError, Value};
use lunarlight_store_sqlite_dialect as sqlite;

/// What D1 says of one statement of a batch.
pub(crate) struct Ran {
    /// The names of the columns of its rows, which are those of its first
    /// row: D1 gives a row as an object of them, so a statement that
    /// returned no row has none, and two columns of one name are one.
    pub(crate) names: Vec<String>,
    /// The rows it returned, or why they cannot be read.
    pub(crate) rows: Result<Vec<Vec<Value>>, StoreError>,
    /// Whether any row was changed, be it by a trigger or a foreign key.
    pub(crate) changes: bool,
    /// Whether the database is another than before it.
    pub(crate) kept: bool,
}

/// `statements`, each that is asked how many rows it changed followed by one that
/// answers it. D1 counts the rows a trigger or a foreign key changed after it too,
/// and SQLite does not.
pub(crate) fn batched(statements: &[Statement]) -> Vec<Statement> {
    let mut batch = Vec::new();
    for statement in statements {
        batch.push(statement.clone());
        if statement.answers == Answers::Changes {
            batch.push(Statement::query("SELECT changes() AS changed", vec![]));
        }
    }
    batch
}

/// What each of `statements` answered, of what D1 `ran` for them.
///
/// D1 kept the batch before it was read. So where a value cannot be read and the
/// batch changed anything, the error is that of a database that went away: what it
/// was asked may have been done.
pub(crate) fn answers(statements: &[Statement], ran: Vec<Ran>) -> Result<Vec<Answer>, StoreError> {
    let kept = ran.iter().any(|ran| ran.kept);
    let mut ran = ran.into_iter();
    let answers = (1..).zip(statements).map(|(place, statement)| {
        let one = next(&mut ran)?;
        match statement.answers {
            Answers::Rows => {
                let rows = one.rows.map_err(|error| error.at_statement(place))?;
                Ok(Answer::named(one.names, rows))
            }
            Answers::Changes => {
                let counted = next(&mut ran)?.rows?;
                let counted = counted.first().and_then(|row| row.first());
                // D1 says whether any row was changed, which is whether
                // SQLite's total moved.
                let counted = sqlite::changed(one.changes, counted.unwrap_or(&Value::Null));
                let counted = counted.map_err(|error| error.at_statement(place));
                counted.map(Answer::changed)
            }
        }
    });
    answers.collect::<Result<_, _>>().map_err(|error| {
        if !kept {
            return error;
        }
        let reason = error.reason();
        let away = StoreError::unavailable(format_args!("the transaction was kept, and {reason}"));
        // What was said of the value names the column it was in.
        match error.said() {
            Some(said) => away.with_said(said.clone()),
            None => away,
        }
    })
}

fn next(ran: &mut impl Iterator<Item = Ran>) -> Result<Ran, StoreError> {
    ran.next()
        .ok_or_else(|| StoreError::unavailable("D1 did not answer each statement"))
}

/// Whether a row whose columns have these names, in this order, is in the order
/// the statement gave them. D1 gives a row as an object, and JavaScript puts the
/// names that are numbers before the others.
pub(crate) fn in_order(names: &[String]) -> Result<(), StoreError> {
    if names.len() > 1 && names.iter().any(|name| name.parse::<u32>().is_ok()) {
        return Err(StoreError::refused(
            "a column's name is a number, which D1 moves; name it with AS",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use lunarlight_store::Said;

    use super::*;

    fn ran(rows: Vec<Vec<Value>>, changed: bool) -> Ran {
        Ran {
            names: vec![],
            rows: Ok(rows),
            changes: changed,
            kept: changed,
        }
    }

    fn counted(count: i64) -> Ran {
        ran(vec![vec![count.into()]], false)
    }

    fn unreadable(kept: bool) -> Ran {
        Ran {
            names: vec!["price".to_owned()],
            rows: Err(StoreError::refused("a fraction").with_said(Said::new("a fraction"))),
            changes: kept,
            kept,
        }
    }

    fn statements() -> [Statement; 3] {
        [
            Statement::change("DELETE FROM notes WHERE id = ?1", vec![1.into()]),
            Statement::query("SELECT id FROM notes", vec![]),
            Statement::change("CREATE TABLE old (id)", vec![]),
        ]
    }

    #[test]
    fn a_statement_asked_for_its_count_is_followed_by_the_question() {
        let [delete, select, create] = statements();
        let count = Statement::query("SELECT changes() AS changed", vec![]);
        let batch = [delete, count.clone(), select, create, count];
        assert_eq!(batched(&statements()), batch);
    }

    #[test]
    fn each_statement_is_answered_by_its_own_result() {
        let rows = vec![vec![2.into()], vec![3.into()]];
        let answered = answers(
            &statements(),
            vec![
                // What it returned is not asked for, so it may be anything.
                unreadable(true),
                counted(4),
                Ran {
                    names: vec!["id".to_owned()],
                    ..ran(rows.clone(), false)
                },
                // Nor are the names of what a count's statement returned.
                Ran {
                    names: vec!["id".to_owned()],
                    ..ran(vec![], false)
                },
                Ran {
                    names: vec!["changed".to_owned()],
                    ..counted(4)
                },
            ],
        );
        let expected = vec![
            Answer::changed(4),
            Answer::named(["id"], rows),
            Answer::changed(0),
        ];
        assert_eq!(answered, Ok(expected));
    }

    #[test]
    fn a_value_that_cannot_be_read_says_whether_the_transaction_was_kept() {
        let query = &statements()[1..2];
        let said = || Said::new("a fraction");
        let refused = StoreError::refused("statement 1: a fraction").with_said(said());
        assert_eq!(answers(query, vec![unreadable(false)]), Err(refused));
        let kept = "the transaction was kept, and statement 1: a fraction";
        let kept = StoreError::unavailable(kept).with_said(said());
        assert_eq!(answers(query, vec![unreadable(true)]), Err(kept));
        let unsaid = Ran {
            names: vec![],
            rows: Err(StoreError::refused("a fraction")),
            changes: true,
            kept: true,
        };
        let kept = "the transaction was kept, and statement 1: a fraction";
        assert_eq!(
            answers(query, vec![unsaid]),
            Err(StoreError::unavailable(kept))
        );
    }

    #[test]
    fn a_count_that_is_not_an_integer_is_no_count() {
        let uncounted = "statement 1: the database did not answer how many rows were changed";
        for count in [vec![], vec![vec![]], vec![vec![Value::Null]]] {
            let answered = answers(
                &statements()[..1],
                vec![ran(vec![], false), ran(count, false)],
            );
            assert_eq!(answered, Err(StoreError::unavailable(uncounted)));
        }
        let kept = format!("the transaction was kept, and {uncounted}");
        let answered = answers(
            &statements()[..1],
            vec![ran(vec![], true), ran(vec![], false)],
        );
        assert_eq!(answered, Err(StoreError::unavailable(kept)));
    }

    #[test]
    fn a_statement_without_a_result_is_not_answered() {
        for few in [vec![], vec![ran(vec![], false)]] {
            let away = StoreError::unavailable("D1 did not answer each statement");
            assert_eq!(answers(&statements()[..1], few), Err(away));
        }
    }

    #[test]
    fn columns_that_javascript_moves_are_refused() {
        let named = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|&name| name.to_owned()).collect();
            in_order(&names)
        };
        assert_eq!(named(&["id", "n1"]), Ok(()));
        assert_eq!(named(&["1"]), Ok(()));
        assert!(named(&["1", "id"]).is_err());
    }
}
