//! SQLite through the suite every database passes, and what is true of SQLite
//! alone.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lunarlight_store::{Answer, Column, FailedKind, Sql, Statement, Unreadable, Value};
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::Scratch;
use lunarlight_testkit::conformance::{Spread, sql_conformance, sql_kv_conformance};

const BUSY: Duration = Duration::from_secs(30);

/// A directory of one test's own, gone with the test.
struct Directory(Scratch);

impl Directory {
    fn new(test: &str) -> Self {
        Self(Scratch::new(&format!("lunarlight-store-sqlite-{test}")).unwrap())
    }

    fn file(&self) -> PathBuf {
        self.0.join("store.sqlite")
    }
}

fn opened(path: &Path) -> SqliteSql {
    SqliteSql::open(path, BUSY).unwrap()
}

fn change(sql: &str) -> Statement {
    Statement::change(sql, vec![])
}

fn query(sql: &str) -> Statement {
    Statement::query(sql, vec![])
}

#[tokio::test]
async fn a_database_in_memory_passes_the_suite() {
    let sql = SqliteSql::in_memory().unwrap();
    sql_conformance().run(&sql).await.unwrap();
}

/// Twice over one file, as a second run of an application's tests has it.
#[tokio::test]
async fn a_database_file_passes_the_suite_from_one_connection_and_from_two() {
    let directory = Directory::new("suite");
    let path = directory.file();
    let sql = opened(&path);
    sql_conformance().run(&sql).await.unwrap();
    let sql = Spread::new(sql, opened(&path));
    sql_conformance().run(&sql).await.unwrap();
}

#[tokio::test]
async fn a_key_value_store_in_a_table_passes_its_suite_in_memory() {
    let sql = SqliteSql::in_memory().unwrap();
    sql_kv_conformance().run(&sql).await.unwrap();
}

/// Twice over one file, as a second run of an application's tests has it,
/// and then from two connections at once.
#[tokio::test]
async fn a_key_value_store_in_a_table_passes_its_suite_in_a_file() {
    let directory = Directory::new("kv");
    let path = directory.file();
    sql_kv_conformance().run(&opened(&path)).await.unwrap();
    sql_kv_conformance().run(&opened(&path)).await.unwrap();
    let spread = Spread::new(opened(&path), opened(&path));
    sql_kv_conformance().run(&spread).await.unwrap();
}

#[tokio::test]
async fn a_file_is_its_owner_s_alone_and_is_there_the_next_time() {
    let directory = Directory::new("file");
    let path = directory.file();
    let notes = [
        change("CREATE TABLE notes (id BIGINT)"),
        change("INSERT INTO notes VALUES (1)"),
    ];
    let sql = opened(&path);
    sql.transaction(notes.to_vec()).await.unwrap();
    #[cfg(unix)]
    for file in std::fs::read_dir(&directory.0).unwrap() {
        use std::os::unix::fs::PermissionsExt as _;
        let file = file.unwrap();
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{}", file.path().display());
    }
    drop(sql);
    let sql = opened(&path);
    let read = sql.transaction(vec![query("SELECT id FROM notes")]);
    assert_eq!(
        read.await.unwrap(),
        [Answer::named(["id"], vec![vec![1.into()]])]
    );
}

/// One copied in, or made by another tool for everyone to read, is made its
/// owner's alone as it is opened, and so is a log left beside it. The bits of
/// its owner's are kept.
#[cfg(unix)]
#[tokio::test]
async fn a_file_that_others_could_read_is_made_its_owner_s_alone() {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let set = |path: &Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let directory = Directory::new("loose");
    let path = directory.file();
    let sql = opened(&path);
    sql.transaction(vec![change("CREATE TABLE notes (id BIGINT)")])
        .await
        .unwrap();
    drop(sql);
    // An empty log is one SQLite reads as holding nothing, and keeps.
    let wal = directory.0.join("store.sqlite-wal");
    std::fs::write(&wal, "").unwrap();
    set(&path, 0o664);
    set(&wal, 0o646);
    let sql = opened(&path);
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(&wal), 0o600);
    for file in std::fs::read_dir(&directory.0).unwrap() {
        let file = file.unwrap().path();
        assert_eq!(mode(&file), 0o600, "{}", file.display());
    }
    let read = sql.transaction(vec![query("SELECT id FROM notes")]);
    assert_eq!(read.await.unwrap(), [Answer::named(["id"], vec![])]);
    drop(sql);
    set(&path, 0o754);
    drop(opened(&path));
    assert_eq!(mode(&path), 0o700);
}

/// A file whose mode cannot be read is not passed over, so a database or a
/// log beside it that others could read is never left as it is.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_made_its_owner_s_alone_is_not_opened() {
    let unopened = |path: &Path| {
        let error = SqliteSql::open(path, BUSY).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable);
        let made = format!("{} cannot be made its owner's alone: ", path.display());
        assert!(error.reason().starts_with(&made), "{error}");
    };
    let directory = Directory::new("looped");
    let path = directory.file();
    drop(opened(&path));
    let wal = directory.0.join("store.sqlite-wal");
    std::os::unix::fs::symlink(&wal, &wal).unwrap();
    unopened(&path);
    let looped = directory.0.join("looped.sqlite");
    std::os::unix::fs::symlink(&looped, &looped).unwrap();
    unopened(&looped);
}

#[tokio::test]
async fn an_answer_names_its_columns_as_sqlite_reports_them() {
    let sql = SqliteSql::in_memory().unwrap();
    let answers = sql
        .transaction(vec![
            change("CREATE TABLE notes (id BIGINT, said TEXT)"),
            change("INSERT INTO notes (id, said) VALUES (1, 'a') RETURNING id"),
            // Every column, in the table's order.
            query("SELECT * FROM notes"),
            // A name of a table's, a name AS gave, and an expression's text.
            query("SELECT notes.said, id AS number, id + 1, count(*) FROM notes"),
            // Two columns of one name are named twice, with both values.
            query("SELECT id, id, said AS id FROM notes"),
            // A statement that returns no row names its columns all the same.
            query("SELECT said, id FROM notes WHERE id > 8"),
            query("UPDATE notes SET said = 'b' RETURNING said AS now"),
        ])
        .await
        .unwrap();
    let names: Vec<Vec<&str>> = answers
        .iter()
        .map(|answer| answer.names.iter().map(String::as_str).collect())
        .collect();
    let none: Vec<&str> = Vec::new();
    assert_eq!(
        names,
        [
            none.clone(),
            none,
            vec!["id", "said"],
            vec!["said", "number", "id + 1", "count(*)"],
            vec!["id", "id", "id"],
            vec!["said", "id"],
            vec!["now"],
        ]
    );
    assert_eq!(
        answers[4].rows,
        [vec![1.into(), 1.into(), Value::from("a")]]
    );
    assert_eq!(answers[5].rows, Vec::<Vec<Value>>::new());
    assert_eq!(answers[6].rows, [vec![Value::from("b")]]);
    // What was asked for its count names none, whatever it returned.
    assert_eq!(answers[1], Answer::changed(1));
}

#[test]
fn a_file_that_cannot_be_made_or_is_no_database_is_not_opened() {
    let directory = Directory::new("unopened");
    let missing = directory.0.join("missing").join("store.sqlite");
    let error = SqliteSql::open(&missing, BUSY).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert!(
        error.reason().starts_with(&format!(
            "{} cannot be made its owner's alone: ",
            missing.display()
        )),
        "{error}"
    );
    let path = directory.file();
    std::fs::write(&path, "a letter, and not a database of any kind").unwrap();
    let error = SqliteSql::open(&path, BUSY).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(error.reason(), "file is not a database");
}

#[test]
fn a_database_does_not_print_where_it_is() {
    assert_eq!(
        format!("{:?}", SqliteSql::in_memory().unwrap()),
        "SqliteSql { .. }"
    );
}

/// The thread that waits is not the one the rest of the program is on.
#[tokio::test]
async fn a_transaction_waits_for_the_file_as_long_as_it_was_given_and_holds_up_nothing() {
    let directory = Directory::new("busy");
    let path = directory.file();
    let sql = SqliteSql::open(&path, Duration::from_millis(600)).unwrap();
    let holder = rusqlite::Connection::open(&path).unwrap();
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    let started = Instant::now();
    let (refused, elsewhere) = tokio::join!(
        sql.transaction(vec![change("CREATE TABLE notes (id BIGINT)")]),
        async { started.elapsed() }
    );
    let waited = started.elapsed();
    let error = refused.unwrap_err();
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert_eq!(error.reason(), "database is locked");
    assert!(waited >= Duration::from_millis(600), "{waited:?}");
    assert!(elsewhere < Duration::from_millis(600), "{elsewhere:?}");
    holder.execute_batch("COMMIT").unwrap();
    let made = sql.transaction(vec![change("CREATE TABLE notes (id BIGINT)")]);
    assert_eq!(made.await.unwrap(), [Answer::changed(0)]);
}

#[tokio::test]
async fn a_column_of_another_kind_is_refused_and_named_by_its_statement() {
    let sql = SqliteSql::in_memory().unwrap();
    for (statement, reason, column) in [
        (
            "SELECT 1, 1.5 AS price",
            "statement 2: a column holds a fraction; cast it to text in the statement",
            (1, "price", Unreadable::Fraction),
        ),
        (
            "SELECT CAST(x'ff' AS TEXT)",
            "statement 2: a column holds text that is not UTF-8",
            (0, "CAST(x'ff' AS TEXT)", Unreadable::TextNotUtf8),
        ),
    ] {
        let error = sql
            .transaction(vec![query("SELECT 1"), query(statement)])
            .await
            .unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        assert_eq!(error.reason(), reason);
        let (index, name, held) = column;
        let said = error.said().unwrap();
        let column = Column {
            index,
            name: name.to_owned(),
            held,
        };
        assert_eq!(said.column(), Some(&column));
        assert_eq!(
            said.message().expose(),
            reason.trim_start_matches("statement 2: ")
        );
        assert_eq!((said.sqlite_code(), said.statement()), (None, None));
    }
}

#[tokio::test]
async fn an_error_says_which_statement_and_what_is_wrong_with_it() {
    let sql = SqliteSql::in_memory().unwrap();
    let made = change("CREATE TABLE notes (id BIGINT PRIMARY KEY, t TEXT CHECK (t <> 'no'))");
    sql.transaction(vec![made]).await.unwrap();
    let insert = "INSERT INTO notes VALUES (1, ?1)";
    for (statement, reason) in [
        (change("NOT SQL"), "statement 2: near \"NOT\": syntax error"),
        (
            change("DELETE FROM drafts"),
            "statement 2: no such table: drafts",
        ),
        (
            Statement::change(insert, vec![Value::Null]),
            "statement 2: UNIQUE constraint failed: notes.id",
        ),
        (
            Statement::change("UPDATE notes SET t = ?1", vec!["no".into()]),
            "statement 2: CHECK constraint failed: t <> 'no'",
        ),
    ] {
        let error = sql
            .transaction(vec![
                Statement::change(insert, vec!["yes".into()]),
                statement,
            ])
            .await
            .unwrap_err();
        assert_eq!(error.reason(), reason);
    }
}

/// Each error of `error`'s chain, in order, as a reporter prints them.
fn chain(error: &dyn std::error::Error) -> Vec<String> {
    let mut chain = vec![error.to_string()];
    let mut next = error.source();
    while let Some(source) = next {
        chain.push(source.to_string());
        next = source.source();
    }
    chain
}

#[tokio::test]
async fn what_sqlite_said_is_kept_whole_beside_the_reason() {
    let sql = SqliteSql::in_memory().unwrap();
    let unread = "SELECT 1 FROM notes ORDER 1";
    let error = sql.transaction(vec![query(unread)]).await.unwrap_err();
    let said = error.said().unwrap();
    assert_eq!(said.statement(), Some(unread));
    assert_eq!(said.offset(), Some(26));
    assert_eq!(said.sqlite_code(), Some(1));
    assert_eq!(said.message().expose(), "near \"1\": syntax error");
    assert_eq!(
        chain(&error),
        [
            "the store refused: statement 1: near \"1\": syntax error",
            "near \"1\": syntax error in SELECT 1 FROM notes ORDER 1 at offset 26",
            "Error code 1: SQL logic error",
        ]
    );

    // Once a value is bound, SQLite quotes it, and only the account has it.
    let path = "ada@example.com is no path";
    let quoting = Statement::query("SELECT json_extract('{}', ?1) AS v", vec![path.into()]);
    let error = sql.transaction(vec![quoting]).await.unwrap_err();
    let said = error.said().unwrap();
    assert!(said.message().expose().contains(path), "{said:?}");
    assert_eq!(said.sqlite_code(), Some(1));
    assert_eq!(said.statement(), None);
    let printed = format!("{error:?} {}", chain(&error).join(": "));
    assert!(!printed.contains("ada@example.com"), "{printed}");
    assert_eq!(
        chain(&error).last().unwrap(),
        "Error code 1: SQL logic error"
    );
}
