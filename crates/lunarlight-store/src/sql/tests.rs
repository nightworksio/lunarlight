use std::future::{Future, ready};
use std::sync::{Arc, Mutex};

use lunarlight_testkit::sendable;

use super::*;
use crate::FailedKind;
use crate::testing::{a_credential, now};

/// A database that keeps what it was sent and answers one row for each.
#[derive(Default)]
struct Noted(Mutex<Vec<Statement>>);

impl Sql for Noted {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let answers = statements
            .iter()
            .map(|_| Answer::rows(vec![vec![Value::Integer(1)]]))
            .collect();
        *self.0.lock().unwrap() = statements;
        ready(Ok(answers))
    }
}

/// Runs `statement`, as a component generic over the port does.
async fn one(sql: impl Sql, statement: &Statement) -> Result<Vec<Answer>, StoreError> {
    assert_eq!(sql.dialect(), Dialect::Postgres);
    sql.transaction(vec![statement.clone()]).await
}

#[test]
fn a_database_answers_the_same_however_it_is_held() {
    let sql = Noted::default();
    let held = |sql: &Noted, held: &dyn Fn(&Statement) -> Result<Vec<Answer>, StoreError>| {
        sql.0.lock().unwrap().clear();
        let statement = Statement::query("SELECT $1", vec![1.into()]);
        let answers = held(&statement).unwrap();
        assert_eq!(answers, [Answer::rows(vec![vec![Value::Integer(1)]])]);
        assert_eq!(*sql.0.lock().unwrap(), [statement]);
    };
    held(&sql, &|statement| now(one(&sql, statement)));
    held(&sql, &|statement| {
        let erased: &dyn DynSql = &sql;
        now(one(erased, statement))
    });
    held(&sql, &|statement| {
        let boxed: Box<dyn DynSql + '_> = Box::new(&sql);
        now(one(boxed, statement))
    });
    held(&sql, &|statement| {
        let sendable: Box<dyn DynSql + Send + '_> = Box::new(&sql);
        now(one(sendable, statement))
    });
    let shared = Arc::new(Noted::default());
    held(&shared, &|statement| {
        now(one(Arc::clone(&shared), statement))
    });
}

#[test]
fn a_transaction_is_a_future_another_thread_may_take() {
    let shared: Arc<dyn DynSql + Send> = Arc::new(Noted::default());
    now(sendable(async move { shared.transaction(vec![]).await })).unwrap();
}

#[test]
fn a_parameter_is_named_as_its_database_writes_it() {
    assert_eq!(Dialect::Sqlite.at(12), "?12");
    assert_eq!(Dialect::Postgres.at(3), "$3");
}

#[test]
fn a_statement_says_what_it_answers_with() {
    let statement = Statement::query("SELECT 1", vec![]);
    assert_eq!(statement.sql, "SELECT 1");
    assert_eq!(statement.answers, Answers::Rows);
    let statement = Statement::change("DELETE FROM notes", vec![Value::Null]);
    assert_eq!(statement.params, [Value::Null]);
    assert_eq!(statement.answers, Answers::Changes);
    assert_eq!(Answer::changed(3).changed, 3);
    assert_eq!(Answer::changed(3).rows.len(), 0);
    assert_eq!(Answer::rows(vec![vec![]]).rows.len(), 1);
}

#[test]
fn the_first_answer_is_read_and_none_is_an_empty_one() {
    let rows = Answer::rows(vec![vec![Value::Integer(1)]]);
    assert_eq!(Answer::first(vec![rows.clone(), Answer::changed(2)]), rows);
    assert_eq!(Answer::first(vec![Answer::changed(2), rows]).changed, 2);
    assert_eq!(Answer::first(Vec::new()), Answer::default());
    assert_eq!(Answer::first(Vec::new()).changed, 0);
    assert_eq!(Answer::first(Vec::new()).rows, Vec::<Vec<Value>>::new());
}

#[test]
fn a_value_is_made_of_what_the_program_has() {
    assert_eq!(Value::from(7), Value::Integer(7));
    assert_eq!(Value::from("a"), Value::Text("a".to_owned()));
    assert_eq!(Value::from("a".to_owned()), Value::Text("a".to_owned()));
    assert_eq!(Value::from(vec![0xff]), Value::Bytes(vec![0xff]));
    assert_eq!(Value::from(Some("a")), Value::Text("a".to_owned()));
    assert_eq!(Value::from(None::<i64>), Value::Null);
}

#[test]
fn no_value_is_printed_by_a_statement_or_an_answer() {
    let credential = a_credential();
    let params = vec![
        Value::Null,
        Value::Integer(271_828),
        credential.as_str().into(),
        credential.into_bytes().into(),
    ];
    let shown = "[Null, Integer([REDACTED]), Text([REDACTED]), Bytes([REDACTED])]";
    assert_eq!(
        format!("{:?}", Answer::rows(vec![params.clone()])),
        format!("Answer {{ rows: [{shown}], changed: 0 }}")
    );
    assert_eq!(
        format!("{:?}", Statement::change("INSERT", params)),
        format!("Statement {{ sql: \"INSERT\", params: {shown}, answers: Changes }}")
    );
}

#[test]
fn a_statement_that_begins_or_ends_a_transaction_is_refused_by_its_place() {
    for dialect in [Dialect::Sqlite, Dialect::Postgres] {
        for control in ["COMMIT", "begin", "-- done\nEND", "SAVEPOINT a"] {
            let refused = Statement::change(control, vec![]).uncontrolled(2, dialect);
            assert_eq!(
                refused.map_err(|error| (error.failed(), error.reason().to_owned())),
                Err((
                    FailedKind::Refused,
                    "statement 2: the statement begins or ends a transaction, \
                     which the store begins and ends itself"
                        .to_owned()
                )),
                "{control}",
            );
        }
        // A word that is a name, or in a string, begins nothing.
        let named = Statement::change("UPDATE notes SET \"end\" = 'COMMIT'", vec![]);
        assert_eq!(named.uncontrolled(1, dialect), Ok(()));
    }
}
