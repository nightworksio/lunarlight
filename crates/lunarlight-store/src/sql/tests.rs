use std::future::{Future, ready};
use std::sync::{Arc, Mutex};

use lunarlight_testkit::sendable;

use super::*;
use crate::testing::{a_credential, now};
use crate::{Current, CurrentSql, FailedKind};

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

impl Current for Noted {}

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
        format!("Answer {{ names: [], rows: [{shown}], changed: 0 }}")
    );
    // A column's name is the statement's and no value, and is shown.
    assert_eq!(
        format!("{:?}", Answer::named(["id"], vec![])),
        "Answer { names: [\"id\"], rows: [], changed: 0 }"
    );
    assert_eq!(
        format!("{:?}", Statement::change("INSERT", params)),
        format!("Statement {{ sql: \"INSERT\", params: {shown}, answers: Changes }}")
    );
}

#[test]
fn an_answer_of_rows_names_its_columns_where_the_database_reports_them() {
    let rows = vec![vec![Value::Integer(7), Value::Text("a".to_owned())]];
    let named = Answer::named(["id", "said"], rows.clone());
    assert_eq!(named.names, ["id", "said"]);
    assert_eq!((named.rows.clone(), named.changed), (rows.clone(), 0));
    // Scripted with no names, it names none, and is another answer.
    let bare = Answer::rows(rows.clone());
    assert_eq!(bare.names, Vec::<String>::new());
    assert_eq!((bare.rows.clone(), bare.changed), (rows, 0));
    assert_ne!(named, bare);
    // Two columns of one name are named twice.
    let twice = Answer::named(vec!["id".to_owned(), "id".to_owned()], vec![]);
    assert_eq!(twice.names, ["id", "id"]);
    // A statement asked what it changed names none.
    let changed = Answer::changed(3);
    assert_eq!(changed.names, Vec::<String>::new());
    assert_eq!(changed.rows, Vec::<Vec<Value>>::new());
    assert_eq!(changed.changed, 3);
    assert_eq!(Answer::default(), Answer::changed(0));
    assert_eq!(Answer::first(vec![named.clone(), bare]), named);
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

#[test]
fn a_current_database_whose_type_is_forgotten_is_asked_as_it_answers() {
    let noted = Arc::new(Noted::default());
    let sql = CurrentSql::new(Arc::clone(&noted));
    let statement = Statement::query("SELECT $1", vec![1.into()]);
    let answers = now(sendable(one(sql.clone(), &statement))).unwrap();
    assert_eq!(answers, [Answer::rows(vec![vec![Value::Integer(1)]])]);
    assert_eq!(*noted.0.lock().unwrap(), [statement]);
    assert_eq!(format!("{sql:?}"), "CurrentSql { dialect: Postgres, .. }");
}

#[test]
fn what_a_statement_answers_with_is_named_both_ways() {
    for answers in [Answers::Rows, Answers::Changes] {
        assert_eq!(Answers::named(answers.name()), Some(answers));
    }
    assert_eq!(Answers::Rows.name(), "rows");
    assert_eq!(Answers::Changes.name(), "changes");
    for name in ["", "Rows", "row", "count"] {
        assert_eq!(Answers::named(name), None, "{name}");
    }
}
