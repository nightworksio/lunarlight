use std::path::PathBuf;
use std::sync::Mutex;

use lunarlight_store::{Column, FailedKind, Unreadable};
use lunarlight_testkit::Scratch;
use lunarlight_testkit::conformance::sql_conformance;
use rusqlite::types::{Value as Sqlite, ValueRef};
use rusqlite::{Connection, params_from_iter};

use super::*;

/// A database in a file that answers as Spin's in-process SQLite does: each
/// connection is one of its own to the file, each statement is prepared and run
/// as the host runs it, and a failure is handed over as its message alone.
struct File {
    path: PathBuf,
}

impl File {
    fn new(scratch: &Scratch) -> Self {
        Self {
            path: scratch.path().join("sqlite_db.db"),
        }
    }
}

/// What the host turns a failure of its driver into.
fn io(error: &rusqlite::Error) -> Unanswered {
    Unanswered::Io(error.to_string())
}

impl Database for File {
    type Connection = Connection;

    fn open(&self) -> Result<Connection, Unanswered> {
        Connection::open(&self.path).map_err(|error| io(&error))
    }

    fn execute(
        &self,
        connection: &Connection,
        sql: &str,
        params: &[Value],
    ) -> Result<Answered, Unanswered> {
        let mut prepared = connection.prepare(sql).map_err(|error| io(&error))?;
        let columns: Vec<String> = prepared.column_names().map(str::to_owned).collect();
        let count = columns.len();
        let bound = params.iter().map(|value| match value {
            Value::Null => Sqlite::Null,
            Value::Integer(integer) => Sqlite::Integer(*integer),
            Value::Text(text) => Sqlite::Text(text.clone()),
            Value::Bytes(bytes) => Sqlite::Blob(bytes.clone()),
        });
        let rows = prepared
            .query_map(params_from_iter(bound), |row| {
                (0..count)
                    .map(|index| {
                        Ok(match row.get_ref(index)? {
                            ValueRef::Null => Stored::Null,
                            ValueRef::Integer(integer) => Stored::Integer(integer),
                            ValueRef::Real(fraction) => Stored::Real(fraction),
                            ValueRef::Text(text) => {
                                Stored::Text(String::from_utf8(text.to_vec()).unwrap())
                            }
                            ValueRef::Blob(bytes) => Stored::Blob(bytes.to_vec()),
                        })
                    })
                    .collect()
            })
            .map_err(|error| io(&error))?;
        let rows = rows.collect::<Result<_, _>>().map_err(|error| io(&error))?;
        Ok(Answered { columns, rows })
    }
}

#[test]
fn the_host_s_sqlite_passes_the_suite() {
    let scratch = Scratch::new("store-spin-sql").unwrap();
    let sql = SpinSql::new(File::new(&scratch), Duration::from_secs(5));
    let ran = lunarlight_testkit::answered(sql_conformance().run(&sql)).unwrap();
    if let Err(failures) = ran {
        panic!("{failures}");
    }
}

/// What a scripted host answers a statement with.
type Script = Box<dyn Fn(&str) -> Result<Answered, Unanswered> + Send + Sync>;

/// A host that answers as its script says, and keeps each statement it was
/// asked, with its values.
struct Scripted {
    opened: Result<(), Unanswered>,
    script: Script,
    asked: Mutex<Vec<(String, Vec<Value>)>>,
}

impl Scripted {
    fn new(script: impl Fn(&str) -> Result<Answered, Unanswered> + Send + Sync + 'static) -> Self {
        Self {
            opened: Ok(()),
            script: Box::new(script),
            asked: Mutex::default(),
        }
    }

    /// A host whose counts move by one with each statement that changes rows.
    fn counting() -> Self {
        Self::new(|sql| Ok(counts(sql, 1)))
    }

    fn asked(&self) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        asked.iter().map(|(sql, _)| sql.clone()).collect()
    }
}

impl Database for Scripted {
    type Connection = ();

    fn open(&self) -> Result<(), Unanswered> {
        self.asked.lock().unwrap().push(("open".to_owned(), vec![]));
        self.opened.clone()
    }

    fn execute(&self, (): &(), sql: &str, params: &[Value]) -> Result<Answered, Unanswered> {
        let asked = (sql.to_owned(), params.to_vec());
        self.asked.lock().unwrap().push(asked);
        (self.script)(sql)
    }
}

/// What the counts answer where the last statement changed `changed` rows, out
/// of 10 before it.
fn counts(sql: &str, changed: i64) -> Answered {
    let integers = |row: &[i64]| Answered {
        columns: vec!["count".to_owned(); row.len()],
        rows: vec![row.iter().copied().map(Stored::Integer).collect()],
    };
    match sql {
        TOTAL => integers(&[10]),
        COUNTS => integers(&[changed.saturating_add(10), changed]),
        _ => Answered::default(),
    }
}

fn transact<D: Database>(
    sql: &SpinSql<D>,
    statements: Vec<Statement>,
) -> Result<Vec<Answer>, StoreError> {
    lunarlight_testkit::answered(sql.transaction(statements)).unwrap()
}

fn change(sql: &str) -> Statement {
    Statement::change(sql, vec![])
}

#[test]
fn a_transaction_begins_with_the_write_lock_on_a_connection_of_its_own() {
    let sql = SpinSql::new(Scripted::counting(), Duration::from_millis(1500));
    let statements = vec![
        Statement::query("SELECT ?1", vec![7.into()]),
        Statement::change("UPDATE notes SET n = ?1", vec!["a".into()]),
    ];
    let answers = transact(&sql, statements).unwrap();
    assert_eq!(answers, [Answer::rows(vec![]), Answer::changed(1)]);
    assert_eq!(
        sql.database.asked(),
        [
            "open",
            "PRAGMA busy_timeout = 1500",
            "PRAGMA foreign_keys = ON",
            "BEGIN IMMEDIATE",
            "SELECT ?1",
            TOTAL,
            "UPDATE notes SET n = ?1",
            COUNTS,
            "COMMIT",
        ]
    );
    let asked = sql.database.asked.lock().unwrap();
    let values: Vec<_> = asked.iter().map(|(_, values)| values.clone()).collect();
    assert_eq!(values[4], [7.into()]);
    assert_eq!(values[6], ["a".into()]);
    assert!(values[5].is_empty() && values[7].is_empty());
}

#[test]
fn a_wait_is_whole_milliseconds_rounded_up_to_the_most_sqlite_waits() {
    for (busy, waited) in [
        (Duration::ZERO, 0),
        (Duration::from_nanos(1), 1),
        (Duration::from_micros(1000), 1),
        (Duration::from_micros(1001), 2),
        (Duration::from_secs(5), 5000),
        (Duration::from_millis(2_147_483_647), 2_147_483_647),
        (Duration::from_millis(2_147_483_648), 2_147_483_647),
        (Duration::MAX, 2_147_483_647),
    ] {
        assert_eq!(milliseconds(busy), waited, "{busy:?}");
    }
}

#[test]
fn a_count_is_the_statement_s_own_only_where_the_total_moved() {
    for (changed, counted) in [(0, 0), (1, 1), (3, 3)] {
        let sql = SpinSql::new(
            Scripted::new(move |sql| Ok(counts(sql, changed))),
            Duration::ZERO,
        );
        let answers = transact(&sql, vec![change("DELETE FROM notes")]);
        assert_eq!(answers, Ok(vec![Answer::changed(counted)]), "{changed}");
    }
    // The total stayed, and the last count is an earlier statement's.
    let stale = Scripted::new(|sql| {
        Ok(match sql {
            COUNTS => Answered {
                columns: vec![],
                rows: vec![vec![Stored::Integer(10), Stored::Integer(4)]],
            },
            _ => counts(sql, 0),
        })
    });
    let sql = SpinSql::new(stale, Duration::ZERO);
    let answers = transact(&sql, vec![change("CREATE INDEX n ON notes (n)")]);
    assert_eq!(answers, Ok(vec![Answer::changed(0)]));
}

#[test]
fn a_count_the_host_did_not_answer_is_no_count() {
    let malformed: [fn(&str) -> Answered; 4] = [
        |_| Answered::default(),
        |sql| match sql {
            COUNTS => counts(TOTAL, 0),
            _ => counts(sql, 1),
        },
        |sql| match sql {
            TOTAL => Answered {
                columns: vec![],
                rows: vec![vec![Stored::Text("10".to_owned())]],
            },
            _ => counts(sql, 1),
        },
        |sql| match sql {
            COUNTS => Answered {
                columns: vec![],
                rows: vec![vec![Stored::Integer(11), Stored::Null]],
            },
            _ => counts(sql, 1),
        },
    ];
    for answer in malformed {
        let sql = SpinSql::new(Scripted::new(move |sql| Ok(answer(sql))), Duration::ZERO);
        let error = transact(&sql, vec![change("DELETE FROM notes")]).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable);
        assert_eq!(
            error.reason(),
            "statement 1: the database did not answer how many rows were changed"
        );
        assert_eq!(sql.database.asked().last().unwrap(), "ROLLBACK");
    }
}

#[test]
fn each_value_is_read_back_as_its_kind() {
    let sql = SpinSql::new(
        Scripted::new(|_| {
            Ok(Answered {
                columns: vec!["a".to_owned(), "b".to_owned()],
                rows: vec![
                    vec![Stored::Null, Stored::Integer(i64::MIN)],
                    vec![Stored::Text("t".to_owned()), Stored::Blob(vec![0, 0xff])],
                ],
            })
        }),
        Duration::ZERO,
    );
    let answers = transact(
        &sql,
        vec![Statement::query("SELECT a, b FROM notes", vec![])],
    );
    let rows = vec![
        vec![Value::Null, Value::Integer(i64::MIN)],
        vec![Value::Text("t".to_owned()), Value::Bytes(vec![0, 0xff])],
    ];
    assert_eq!(answers, Ok(vec![Answer::named(["a", "b"], rows)]));
}

#[test]
fn an_answer_names_its_columns_as_the_host_does() {
    let sql = SpinSql::new(
        Scripted::new(|sql| {
            let named = |names: &[&str], rows| Answered {
                columns: names.iter().map(|name| (*name).to_owned()).collect(),
                rows,
            };
            Ok(match sql {
                "TWICE" => named(
                    &["id", "id", "id + 1"],
                    vec![vec![
                        Stored::Integer(1),
                        Stored::Integer(2),
                        Stored::Integer(3),
                    ]],
                ),
                // A statement that returned no row names its columns too.
                "NONE" => named(&["said", "id"], vec![]),
                _ => Answered::default(),
            })
        }),
        Duration::ZERO,
    );
    let statements = vec![
        Statement::query("TWICE", vec![]),
        Statement::query("NONE", vec![]),
    ];
    let answers = transact(&sql, statements).unwrap();
    let twice = vec![vec![1.into(), 2.into(), 3.into()]];
    assert_eq!(
        answers,
        [
            Answer::named(["id", "id", "id + 1"], twice),
            Answer::named(["said", "id"], vec![]),
        ]
    );
}

#[test]
fn a_fraction_is_refused_and_its_column_named() {
    for (columns, name) in [(vec!["id", "price"], "price"), (vec!["id"], "")] {
        let columns: Vec<String> = columns.into_iter().map(str::to_owned).collect();
        let sql = SpinSql::new(
            Scripted::new(move |sql| {
                if !sql.contains("price") {
                    return Ok(Answered::default());
                }
                Ok(Answered {
                    columns: columns.clone(),
                    rows: vec![vec![Stored::Integer(1), Stored::Real(1.5)]],
                })
            }),
            Duration::ZERO,
        );
        let statements = vec![
            Statement::query("SELECT 1", vec![]),
            Statement::query("SELECT 1 AS id, 1.5 AS price", vec![]),
        ];
        let error = transact(&sql, statements).unwrap_err();
        let why = "a column holds a fraction; cast it to text in the statement";
        assert_eq!(error.failed(), FailedKind::Refused);
        assert_eq!(error.reason(), format!("statement 2: {why}"));
        let said = error.said().unwrap();
        assert_eq!(said.message().expose(), why);
        let column = Column {
            index: 1,
            name: name.to_owned(),
            held: Unreadable::Fraction,
        };
        assert_eq!(said.column(), Some(&column));
        assert_eq!(sql.database.asked().last().unwrap(), "ROLLBACK");
    }
}

#[test]
fn a_text_of_two_statements_is_refused_before_the_host_is_asked() {
    let sql = SpinSql::new(Scripted::counting(), Duration::ZERO);
    let statements = vec![
        change("DELETE FROM a"),
        change("DELETE FROM a; DELETE FROM b"),
    ];
    let error = transact(&sql, statements).unwrap_err();
    assert_eq!(
        error.reason(),
        "statement 2: the text holds more than one statement"
    );
    assert_eq!(sql.database.asked(), Vec::<String>::new());
}

#[test]
fn a_statement_that_ends_the_transaction_is_refused_before_the_host_is_asked() {
    let sql = SpinSql::new(Scripted::counting(), Duration::ZERO);
    let statements = vec![change("DELETE FROM a"), change("COMMIT")];
    let error = transact(&sql, statements).unwrap_err();
    assert!(
        error
            .reason()
            .starts_with("statement 2: the statement begins or ends a transaction"),
        "{error}"
    );
    assert_eq!(sql.database.asked(), Vec::<String>::new());
}

#[test]
fn a_statement_that_fails_is_rolled_back_and_told_by_its_place() {
    let sql = SpinSql::new(
        Scripted::new(|sql| match sql {
            "DELETE FROM old" => Err(Unanswered::Io("no such table: old".to_owned())),
            "ROLLBACK" => Err(Unanswered::Io("cannot rollback".to_owned())),
            _ => Ok(counts(sql, 1)),
        }),
        Duration::ZERO,
    );
    let statements = vec![change("DELETE FROM notes"), change("DELETE FROM old")];
    let error = transact(&sql, statements).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(error.reason(), "statement 2: no such table: old");
    let asked = sql.database.asked();
    assert_eq!(&asked[asked.len() - 2..], ["DELETE FROM old", "ROLLBACK"]);
    assert!(!asked.contains(&"COMMIT".to_owned()));
}

#[test]
fn a_transaction_refused_as_it_commits_is_rolled_back() {
    let sql = SpinSql::new(
        Scripted::new(|sql| match sql {
            "COMMIT" => Err(Unanswered::Io("FOREIGN KEY constraint failed".to_owned())),
            _ => Ok(counts(sql, 1)),
        }),
        Duration::ZERO,
    );
    let error = transact(&sql, vec![change("INSERT INTO late VALUES (1, 9)")]).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(error.reason(), "FOREIGN KEY constraint failed");
    let asked = sql.database.asked();
    assert_eq!(&asked[asked.len() - 2..], ["COMMIT", "ROLLBACK"]);
}

#[test]
fn what_comes_before_the_transaction_is_told_without_a_place() {
    for failing in [
        "PRAGMA busy_timeout = 0",
        "PRAGMA foreign_keys = ON",
        "BEGIN IMMEDIATE",
    ] {
        let sql = SpinSql::new(
            Scripted::new(move |sql| {
                if sql == failing {
                    return Err(Unanswered::Io("database is locked".to_owned()));
                }
                Ok(counts(sql, 1))
            }),
            Duration::ZERO,
        );
        let error = transact(&sql, vec![change("DELETE FROM notes")]).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable, "{failing}");
        assert_eq!(error.reason(), "database is locked", "{failing}");
        assert!(
            !sql.database
                .asked()
                .contains(&"DELETE FROM notes".to_owned())
        );
    }
}

#[test]
fn what_the_host_says_of_a_database_it_will_not_open_is_told() {
    for (opened, failed, reason) in [
        (
            Unanswered::NoSuchDatabase,
            FailedKind::Refused,
            "the host has no such database",
        ),
        (
            Unanswered::AccessDenied,
            FailedKind::Refused,
            "the component is not given this database",
        ),
        (
            Unanswered::InvalidConnection,
            FailedKind::Unavailable,
            "the host does not know the connection",
        ),
        (
            Unanswered::DatabaseFull,
            FailedKind::Unavailable,
            "the database is full",
        ),
        (
            Unanswered::Io("unable to open database file".to_owned()),
            FailedKind::Unavailable,
            "unable to open database file",
        ),
    ] {
        let mut database = Scripted::counting();
        database.opened = Err(opened);
        let sql = SpinSql::new(database, Duration::ZERO);
        let error = transact(&sql, vec![change("DELETE FROM notes")]).unwrap_err();
        assert_eq!((error.failed(), error.reason()), (failed, reason));
        assert_eq!(sql.database.asked(), ["open"]);
    }
}

/// What a statement that the host failed with `message` is refused with.
fn told_of(message: &str) -> StoreError {
    let statement = Statement::query("SELECT shout(id) FROM notes", vec!["a value".into()]);
    told(
        Unanswered::Io(message.to_owned()),
        std::slice::from_ref(&statement),
    )
}

#[test]
fn what_may_work_the_next_time_is_told_by_sqlite_s_own_words() {
    for (message, reason) in [
        ("database is locked", "database is locked"),
        (
            "database table is locked: notes",
            "database table is locked",
        ),
        ("disk I/O error", "disk I/O error"),
        ("database or disk is full", "database or disk is full"),
        (
            "unable to open database file",
            "unable to open database file",
        ),
        ("locking protocol", "locking protocol"),
    ] {
        let error = told_of(message);
        assert_eq!(
            (error.failed(), error.reason()),
            (FailedKind::Unavailable, reason)
        );
        assert_eq!(error.said().unwrap().message().expose(), message);
    }
}

#[test]
fn a_constraint_is_told_without_what_follows_its_words() {
    for (message, reason) in [
        (
            "UNIQUE constraint failed: notes.a value",
            "UNIQUE constraint failed",
        ),
        (
            "NOT NULL constraint failed: notes.id",
            "NOT NULL constraint failed",
        ),
        (
            "CHECK constraint failed: a value",
            "CHECK constraint failed",
        ),
        (
            "FOREIGN KEY constraint failed",
            "FOREIGN KEY constraint failed",
        ),
    ] {
        let error = told_of(message);
        assert_eq!(
            (error.failed(), error.reason()),
            (FailedKind::Refused, reason)
        );
        assert_eq!(error.said().unwrap().message().expose(), message);
    }
}

#[test]
fn what_quotes_the_statement_or_is_the_host_s_own_is_told_whole() {
    for message in [
        "no such table: notes",
        "no such function: shout",
        "near \"FROM\": syntax error",
        "Wrong number of parameters passed to query. Got 2, needed 1",
        "query result exceeds limit of 4194304 bytes",
    ] {
        let error = told_of(message);
        assert_eq!(
            (error.failed(), error.reason()),
            (FailedKind::Refused, message)
        );
    }
}

#[test]
fn what_may_quote_a_value_is_kept_and_not_shown() {
    for message in [
        "bad JSON path: 'correct horse battery staple'",
        "no such table: correct horse battery staple",
        "correct horse battery staple",
        "",
    ] {
        let error = told_of(message);
        assert_eq!(
            (error.failed(), error.reason()),
            (FailedKind::Refused, UNTOLD)
        );
        assert_eq!(error.said().unwrap().message().expose(), message);
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains("correct horse"), "{shown}");
    }
}

#[test]
fn nothing_the_host_holds_or_said_is_shown() {
    let held = [
        Stored::Null,
        Stored::Integer(7),
        Stored::Real(0.5),
        Stored::Text("hunter2".to_owned()),
        Stored::Blob(b"hunter2".to_vec()),
    ];
    assert_eq!(
        format!("{held:?}"),
        "[Null, Integer([REDACTED]), Real([REDACTED]), Text([REDACTED]), Blob([REDACTED])]"
    );
    let said = [
        Unanswered::NoSuchDatabase,
        Unanswered::AccessDenied,
        Unanswered::InvalidConnection,
        Unanswered::DatabaseFull,
        Unanswered::Io("hunter2".to_owned()),
    ];
    assert_eq!(
        format!("{said:?}"),
        "[NoSuchDatabase, AccessDenied, InvalidConnection, DatabaseFull, Io([REDACTED])]"
    );
    let sql = SpinSql::new(Scripted::counting(), Duration::from_secs(2));
    assert_eq!(format!("{sql:?}"), "SpinSql { busy: 2s, .. }");
    assert_eq!(sql.dialect(), Dialect::Sqlite);
}
