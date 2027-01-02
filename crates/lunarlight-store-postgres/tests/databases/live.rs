//! A real Postgres server through the suite every database passes, and what is
//! true of Postgres alone.
//!
//! These are ignored unless they are asked for, because they need a server. Give
//! them one whose database they may do anything to:
//!
//! ```text
//! docker run --rm -d -p 5432:5432 -e POSTGRES_PASSWORD=lunarlight postgres:17-alpine
//! export LUNARLIGHT_TEST_POSTGRES='postgres://postgres:lunarlight@127.0.0.1/postgres?sslmode=disable'
//! cargo nextest run -p lunarlight-store-postgres --run-ignored only
//! ```

use std::time::Duration;

use lunarlight_secret::Secret;
use lunarlight_store::{Answer, Column, FailedKind, Sql, Statement, StoreError, Unreadable, Value};
use lunarlight_store_postgres::{Columns, Options, PostgresSql, Quoting, Timeout};
use lunarlight_testkit::conformance::{Spread, sql_conformance, sql_kv_conformance};

/// The address of the server.
const ADDRESS: &str = "LUNARLIGHT_TEST_POSTGRES";

/// A connection that sees nothing but `schema`, so that tests that run at once
/// keep out of each other's way.
async fn connected(schema: &str, options: &Options) -> PostgresSql {
    let address =
        std::env::var(ADDRESS).expect("LUNARLIGHT_TEST_POSTGRES is the address of a server");
    let address = Secret::named(
        ADDRESS,
        format!("{address}&options=-c%20search_path%3D{schema}"),
    );
    PostgresSql::connect(&address, options).await.unwrap()
}

/// A connection to `schema`, made anew.
async fn fresh(schema: &str) -> PostgresSql {
    let sql = connected(schema, &Options::default()).await;
    let made = [
        change(&format!("DROP SCHEMA IF EXISTS {schema} CASCADE")),
        change(&format!("CREATE SCHEMA {schema}")),
    ];
    sql.transaction(made.to_vec()).await.unwrap();
    sql
}

fn change(sql: &str) -> Statement {
    Statement::change(sql, vec![])
}

fn query(sql: &str) -> Statement {
    Statement::query(sql, vec![])
}

#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn a_database_passes_the_suite_from_two_connections_and_from_one() {
    let one = fresh("suite").await;
    let other = connected("suite", &Options::default()).await;
    let spread = Spread::new(&one, &other);
    sql_conformance().run(&spread).await.unwrap();
    sql_conformance().run(&one).await.unwrap();
}

/// The names of the keys are compared byte by byte whatever the database's
/// own order of text is, which the listing under a prefix proves.
#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn a_key_value_store_in_a_table_passes_its_suite_from_two_connections_and_from_one() {
    let one = fresh("kv").await;
    let other = connected("kv", &Options::default()).await;
    sql_kv_conformance()
        .run(&Spread::new(&one, &other))
        .await
        .unwrap();
    sql_kv_conformance().run(&one).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn a_value_is_bound_to_a_column_of_any_type_and_read_from_some() {
    let sql = fresh("types").await;
    let made = "CREATE TABLE notes (a SMALLINT, b INTEGER, c UUID, d TIMESTAMPTZ, e NUMERIC, f VARCHAR(9), g BOOLEAN)";
    let id = "6f1c1a52-9a3e-4f0e-8d57-0a4f1f2c3b4d";
    let params: Vec<Value> = vec![
        7.into(),
        (-8).into(),
        id.into(),
        "2026-12-04T12:00:00Z".into(),
        "1.50".into(),
        "nine".into(),
        "true".into(),
    ];
    let answers = sql
        .transaction(vec![
            change(made),
            Statement::change(
                "INSERT INTO notes VALUES ($1, $2, $3, $4, $5, $6, $7)",
                params,
            ),
            Statement::change(
                "INSERT INTO notes (a, c) VALUES ($1, $2)",
                vec![Value::Null, Value::Null],
            ),
            query("SELECT a, b, c::text, e::text, f, current_schema() FROM notes ORDER BY a"),
        ])
        .await
        .unwrap();
    let rows = [
        vec![
            7.into(),
            (-8).into(),
            id.into(),
            "1.50".into(),
            "nine".into(),
            "types".into(),
        ],
        vec![
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            "types".into(),
        ],
    ];
    assert_eq!(answers[3].rows, rows);
    // Each is named as the server describes it: a column by its name, a
    // cast by the column it casts, and a function by its own.
    assert_eq!(
        answers[3].names,
        ["a", "b", "c", "e", "f", "current_schema"]
    );
    let error = sql.transaction(vec![query("SELECT a, g FROM notes")]).await;
    let error = error.unwrap_err();
    assert_eq!(
        error.reason(),
        "statement 1: a column is of the type bool; cast it to text in the statement"
    );
    let column = Column {
        index: 1,
        name: "g".to_owned(),
        held: Unreadable::Type("bool".to_owned()),
    };
    assert_eq!(error.said().and_then(|said| said.column()), Some(&column));
}

#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn an_error_says_which_statement_and_what_is_wrong_with_it() {
    let sql = fresh("errors").await;
    let made = change("CREATE TABLE notes (id BIGINT PRIMARY KEY)");
    sql.transaction(vec![made]).await.unwrap();
    for (statement, failed, reason) in [
        (
            change("NOT SQL"),
            FailedKind::Refused,
            "statement 2: syntax error at or near \"NOT\"",
        ),
        (
            change("INSERT INTO notes VALUES (1)"),
            FailedKind::Refused,
            "statement 2: error 23505 of the constraint notes_pkey",
        ),
        (
            Statement::change("DELETE FROM notes WHERE id = $1", vec!["one".into()]),
            FailedKind::Refused,
            "statement 2: error 22P02",
        ),
        (
            query("SELECT pg_terminate_backend(pg_backend_pid())::text"),
            FailedKind::Unavailable,
            "statement 2: error 57P01",
        ),
    ] {
        let statements = vec![change("INSERT INTO notes VALUES (1)"), statement];
        let error = sql.transaction(statements).await.unwrap_err();
        assert_eq!((error.failed(), error.reason()), (failed, reason));
    }
    let count = sql.transaction(vec![query("SELECT count(*) FROM notes")]);
    assert_eq!(
        count.await.unwrap(),
        [Answer::named(["count"], vec![vec![0.into()]])],
        "a connection that closed was not made again, or kept something"
    );
}

#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn what_the_server_said_is_kept_beside_its_code_and_out_of_what_is_printed() {
    let sql = fresh("said").await;
    let made = change("CREATE TABLE people (email TEXT CONSTRAINT one_each UNIQUE)");
    sql.transaction(vec![made]).await.unwrap();
    let email = "ada@example.com";
    let insert = || Statement::change("INSERT INTO people VALUES ($1)", vec![email.into()]);
    let error = sql.transaction(vec![insert(), insert()]).await.unwrap_err();
    assert_eq!(
        error.reason(),
        "statement 2: error 23505 of the constraint one_each"
    );
    let said = error.said().unwrap();
    assert_eq!(said.severity(), Some("ERROR"));
    assert_eq!(said.sqlstate(), Some("23505"));
    assert_eq!(
        said.message().expose(),
        "duplicate key value violates unique constraint \"one_each\""
    );
    let detail = said.detail().map(|detail| detail.expose().as_str());
    assert_eq!(
        detail,
        Some("Key (email)=(ada@example.com) already exists.")
    );
    assert_eq!(said.constraint(), Some("one_each"));
    let printed = format!("{error} {error:?}");
    assert!(!printed.contains(email), "{printed}");
    assert!(std::error::Error::source(&error).is_none());

    let unread = sql.transaction(vec![query("PICK 1")]).await.unwrap_err();
    let said = unread.said().unwrap();
    assert_eq!(said.sqlstate(), Some("42601"));
    assert_eq!(said.message().expose(), "syntax error at or near \"PICK\"");
    assert_eq!(said.detail(), None);
    assert_eq!(said.hint(), None);

    let unknown = query("SELECT no_such_function(1)");
    let unknown = sql.transaction(vec![unknown]).await.unwrap_err();
    let said = unknown.said().unwrap();
    assert_eq!(said.sqlstate(), Some("42883"));
    let hint = said.hint().map(|hint| hint.expose().as_str());
    let casts = "No function matches the given name and argument types. \
                 You might need to add explicit type casts.";
    assert_eq!(hint, Some(casts));
}

#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn a_statement_runs_no_longer_than_it_was_given() {
    let options = Options {
        statement: Timeout::new(Duration::from_secs(2)).unwrap(),
        ..Options::default()
    };
    let sql = connected("public", &options).await;
    let slow = sql.transaction(vec![query("SELECT pg_sleep(30)::text")]);
    let error = slow.await.unwrap_err();
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert_eq!(error.reason(), "statement 1: error 57014");
}

/// A store that writes the server's message beside the code passes the
/// suite, whose errors quote no value, and writes the messages of a
/// cancelled statement and of a database that is not there.
#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn a_store_that_quotes_messages_quotes_those_alone() {
    let quoting = Options {
        statement: Timeout::new(Duration::from_secs(1)).unwrap(),
        quoting: Quoting::Messages,
        ..Options::default()
    };
    fresh("quoting").await;
    let sql = connected("quoting", &quoting).await;
    sql_conformance().run(&sql).await.unwrap();
    let slow = sql.transaction(vec![query("SELECT pg_sleep(30)::text")]);
    let error = slow.await.unwrap_err();
    assert_eq!(
        error.reason(),
        "statement 1: canceling statement due to statement timeout (error 57014)"
    );

    let address = std::env::var(ADDRESS).unwrap();
    let (before, after) = address.split_once('?').unwrap_or((&address, ""));
    let (server, _) = before.rsplit_once('/').unwrap();
    let missing = Secret::named(ADDRESS, format!("{server}/lunarlight_missing?{after}"));
    let error = PostgresSql::connect(&missing, &quoting).await.unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(
        error.reason(),
        "database \"lunarlight_missing\" does not exist (error 3D000)"
    );
}

/// The longest timeout made is one the server takes, so none is refused
/// only at the login.
#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn the_longest_statement_timeout_is_one_the_server_holds() {
    let options = Options {
        statement: Timeout::new(Timeout::MOST).unwrap(),
        ..Options::default()
    };
    let sql = connected("public", &options).await;
    let shown = sql.transaction(vec![query("SHOW statement_timeout")]);
    let held = Answer::named(["statement_timeout"], vec![vec!["2147483647ms".into()]]);
    assert_eq!(shown.await.unwrap(), [held]);
}

#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn an_answer_is_waited_for_no_longer_than_the_bound_the_caller_set() {
    let options = Options {
        answer: Some(Timeout::new(Duration::from_secs(1)).unwrap()),
        ..Options::default()
    };
    let sql = connected("public", &options).await;
    let slow = sql.transaction(vec![query("SELECT pg_sleep(30)::text")]);
    let error = slow.await.unwrap_err();
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert_eq!(error.reason(), "the database did not answer within 1000 ms");
    // The connection given up on is made again for the next transaction.
    let again = sql.transaction(vec![query("SELECT 1::int8")]);
    assert_eq!(
        again.await.unwrap(),
        [Answer::named(["int8"], vec![vec![1.into()]])]
    );
}

#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn a_store_held_to_integers_and_text_refuses_the_rest_and_keeps_nothing() {
    let sql = fresh("narrow").await;
    let made = change(
        "CREATE TABLE notes (a INTEGER, b BIGINT, c TEXT, d VARCHAR(9), \
         e SMALLINT, f CHAR(2), g NAME, h BYTEA)",
    );
    sql.transaction(vec![made]).await.unwrap();
    let options = Options {
        columns: Columns::IntegersAndText,
        ..Options::default()
    };
    let narrow = connected("narrow", &options).await;
    let insert = || change("INSERT INTO notes VALUES (1, 2, 'c', 'd', 5, 'f', 'g', '\\x07')");
    let read = query("SELECT a, b, c, d FROM notes");
    let answers = narrow.transaction(vec![insert(), read]).await.unwrap();
    let row = vec![1.into(), 2.into(), "c".into(), "d".into()];
    let read = Answer::named(["a", "b", "c", "d"], vec![row]);
    assert_eq!(answers, [Answer::changed(1), read]);
    for (column, kind) in [
        ("e", "int2"),
        ("f", "bpchar"),
        ("g", "name"),
        ("h", "bytea"),
    ] {
        let read = query(&format!("SELECT a, {column} FROM notes"));
        let error = narrow.transaction(vec![insert(), read]).await.unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        let column = Column {
            index: 1,
            name: column.to_owned(),
            held: Unreadable::Type(kind.to_owned()),
        };
        assert_eq!(error.said().and_then(|said| said.column()), Some(&column));
    }
    // Each refusal came before its transaction was committed, so of the
    // five inserts only the first is kept.
    let count = narrow.transaction(vec![query("SELECT count(*) FROM notes")]);
    assert_eq!(
        count.await.unwrap(),
        [Answer::named(["count"], vec![vec![1.into()]])]
    );
}

/// A role that may log in once and is then refused, so that a connection it
/// had is ended and cannot be made again. Roles are the server's, not a
/// schema's, so it has a name no other test takes.
#[tokio::test]
#[ignore = "needs a Postgres server"]
async fn a_connection_the_server_ended_keeps_why_when_none_can_be_made_again() {
    let admin = connected("public", &Options::default()).await;
    let role = "lunarlight_ended";
    let made = [
        change(&format!("DROP ROLE IF EXISTS {role}")),
        change(&format!("CREATE ROLE {role} LOGIN PASSWORD 'ended'")),
    ];
    admin.transaction(made.to_vec()).await.unwrap();
    let address = std::env::var(ADDRESS).unwrap();
    let (scheme, rest) = address.split_once("://").unwrap();
    let (_, place) = rest.split_once('@').unwrap();
    let as_role = Secret::named(ADDRESS, format!("{scheme}://{role}:ended@{place}"));
    let ended = PostgresSql::connect(&as_role, &Options::default())
        .await
        .unwrap();
    let pid = ended.transaction(vec![query("SELECT pg_backend_pid()::text")]);
    let pid = pid.await.unwrap().remove(0).rows.remove(0).remove(0);
    let ending = [
        change(&format!("ALTER ROLE {role} NOLOGIN")),
        Statement::query("SELECT pg_terminate_backend($1::int)::text", vec![pid]),
    ];
    admin.transaction(ending.to_vec()).await.unwrap();

    // A statement that went before the server ended the connection is
    // answered with why, and the transaction after it makes one again.
    let mut error = ended.transaction(vec![query("SELECT 1")]).await;
    if error.as_ref().err().map(StoreError::reason) == Some("statement 1: error 57P01") {
        error = ended.transaction(vec![query("SELECT 1")]).await;
    }
    let error = error.unwrap_err();
    assert!(
        error
            .reason()
            .starts_with("the connection ended (error 57P01)"),
        "{error}"
    );
    let closed = error.closed().unwrap();
    assert_eq!(closed.severity(), Some("FATAL"));
    assert_eq!(closed.sqlstate(), Some("57P01"));
    assert_eq!(
        closed.message().expose(),
        "terminating connection due to administrator command"
    );
    assert_eq!(error.said().unwrap().sqlstate(), Some("28000"));
    admin
        .transaction(vec![change(&format!("DROP ROLE {role}"))])
        .await
        .unwrap();
}
