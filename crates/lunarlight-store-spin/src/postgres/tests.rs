use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_store::FailedKind;
use lunarlight_store_postgres_dialect::Reported;

use super::*;

/// What a scripted host answers a statement with.
type Script = Box<dyn Fn(&str) -> Result<Returned, Unserved> + Send + Sync>;

/// A host that answers as its script says, and keeps each call it was asked
/// and the values each statement was given.
struct Scripted {
    opened: Result<(), Unserved>,
    script: Script,
    asked: Mutex<Vec<String>>,
    given: Mutex<Vec<Vec<Value>>>,
}

impl Scripted {
    fn new(script: impl Fn(&str) -> Result<Returned, Unserved> + Send + Sync + 'static) -> Self {
        Self {
            opened: Ok(()),
            script: Box::new(script),
            asked: Mutex::default(),
            given: Mutex::default(),
        }
    }

    /// A host that answers every statement with no rows.
    fn empty() -> Self {
        Self::new(|_| Ok(Returned::default()))
    }

    /// A host that cannot connect, for `unserved`.
    fn unconnected(unserved: Unserved) -> Self {
        Self {
            opened: Err(unserved),
            ..Self::empty()
        }
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    /// Keeps `call`, and answers what the script says of `sql`. Where it says
    /// nothing of whether the server is a standby, it is none.
    fn answer(&self, call: &str, sql: &str, params: &[Value]) -> Result<Returned, Unserved> {
        self.asked.lock().unwrap().push(format!("{call} {sql}"));
        self.given.lock().unwrap().push(params.to_vec());
        let answered = (self.script)(sql)?;
        if sql == postgres::IN_RECOVERY && answered == Returned::default() {
            return Ok(one_row(&["int4"], vec![Held::Integer(0)]));
        }
        Ok(answered)
    }
}

impl Server for Scripted {
    type Connection = ();

    fn open(&self) -> Result<(), Unserved> {
        self.asked.lock().unwrap().push("open".to_owned());
        self.opened.clone()
    }

    fn query(&self, (): &(), sql: &str, params: &[Value]) -> Result<Returned, Unserved> {
        self.answer("query", sql, params)
    }

    /// As many rows changed as the script returns.
    fn execute(&self, (): &(), sql: &str, params: &[Value]) -> Result<u64, Unserved> {
        let returned = self.answer("execute", sql, params)?;
        Ok(u64::try_from(returned.rows.len()).unwrap())
    }
}

fn ran<S: Server>(
    sql: &SpinPostgresSql<S>,
    statements: Vec<Statement>,
) -> Result<Vec<Answer>, StoreError> {
    lunarlight_testkit::answered(sql.transaction(statements)).unwrap()
}

/// A column of `kind`, called `name`.
fn field(name: &str, kind: &str) -> Field {
    Field {
        name: name.to_owned(),
        kind: kind.to_owned(),
    }
}

/// What a statement returns where one row of it is `held`, in columns of
/// `kinds`.
fn one_row(kinds: &[&str], held: Vec<Held>) -> Returned {
    let columns = kinds.iter().enumerate();
    Returned {
        columns: columns
            .map(|(at, kind)| field(&format!("c{at}"), kind))
            .collect(),
        rows: vec![held],
    }
}

/// What a server says of a key that is there already.
fn duplicate() -> Reported {
    Reported {
        severity: "ERROR".to_owned(),
        sqlstate: "23505".to_owned(),
        message: "duplicate key value violates unique constraint \"notes_pkey\"".to_owned(),
        detail: Some("Key (email)=(ada@example.com) already exists.".to_owned()),
        hint: None,
        constraint: Some("notes_pkey".to_owned()),
    }
}

/// What a server says of a transaction that could not be serialized.
fn conflict() -> Reported {
    Reported {
        severity: "ERROR".to_owned(),
        sqlstate: "40001".to_owned(),
        message: "could not serialize access due to concurrent update".to_owned(),
        detail: None,
        hint: None,
        constraint: None,
    }
}

#[test]
fn a_transaction_is_rolled_back_to_nothing_begun_and_committed_on_its_connection() {
    let sql = SpinPostgresSql::new(Scripted::new(|sql| {
        Ok(match sql {
            "UPDATE notes SET body = $1" => Returned {
                columns: vec![],
                rows: vec![vec![]; 3],
            },
            "SELECT id FROM notes WHERE id = $1" => one_row(&["int8"], vec![Held::Integer(7)]),
            _ => Returned::default(),
        })
    }));
    assert_eq!(sql.dialect(), Dialect::Postgres);
    let statements = vec![
        Statement::query("SELECT id FROM notes WHERE id = $1", vec![7.into()]),
        Statement::change("UPDATE notes SET body = $1", vec!["a".into()]),
    ];
    let answers = ran(&sql, statements).unwrap();
    assert_eq!(
        answers,
        [
            Answer::named(["c0"], vec![vec![7.into()]]),
            Answer::changed(3)
        ]
    );
    assert_eq!(
        sql.server.asked(),
        [
            "open",
            "execute ROLLBACK",
            "query SELECT CAST(pg_is_in_recovery() AS integer)",
            "execute BEGIN",
            "query SELECT id FROM notes WHERE id = $1",
            "execute UPDATE notes SET body = $1",
            "execute COMMIT",
        ]
    );
    let given = sql.server.given.lock().unwrap().clone();
    let none: Vec<Value> = vec![];
    assert_eq!(
        given,
        [
            none.clone(),
            none.clone(),
            none.clone(),
            vec![7.into()],
            vec!["a".into()],
            none
        ]
    );
}

#[test]
fn a_statement_given_too_few_or_too_many_values_is_refused_before_the_host_is_asked() {
    let sql = SpinPostgresSql::new(Scripted::empty());
    for params in [vec![], vec![1.into(), 2.into()]] {
        let statements = vec![
            Statement::change("DELETE FROM notes", vec![]),
            Statement::change("INSERT INTO notes (id) VALUES ($1)", params),
        ];
        let error = ran(&sql, statements).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        assert!(
            error
                .reason()
                .starts_with("statement 2: it has 1 parameter and")
        );
    }
    assert_eq!(sql.server.asked(), Vec::<String>::new());
}

/// A `BEGIN` among them would leave the pooled connection inside a
/// transaction, and a `COMMIT` would keep what came before it.
#[test]
fn a_statement_that_begins_or_ends_a_transaction_is_refused_before_the_host_is_asked() {
    let sql = SpinPostgresSql::new(Scripted::empty());
    for control in ["BEGIN", "COMMIT"] {
        let statements = vec![
            Statement::change("DELETE FROM notes", vec![]),
            Statement::change(control, vec![]),
        ];
        let error = ran(&sql, statements).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        assert!(
            error
                .reason()
                .starts_with("statement 2: the statement begins or ends a transaction"),
            "{control}"
        );
    }
    assert_eq!(sql.server.asked(), Vec::<String>::new());
}

#[test]
fn a_standby_is_refused_before_a_transaction_begins() {
    for said in [vec![Held::Integer(1)], vec![Held::Other], vec![]] {
        let sql = SpinPostgresSql::new(Scripted::new(move |sql| {
            Ok(match sql {
                postgres::IN_RECOVERY => one_row(&["int4"], said.clone()),
                _ => Returned::default(),
            })
        }));
        let refused = ran(&sql, vec![Statement::query("SELECT 1", vec![])]).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Standby);
        let asked = sql.server.asked();
        assert_eq!(asked.len(), 3, "{asked:?}");
        assert_eq!(asked[1], "execute ROLLBACK");
    }
}

#[test]
fn a_statement_the_server_refused_is_told_by_its_code_and_rolled_back() {
    let sql = SpinPostgresSql::new(Scripted::new(|sql| match sql {
        "INSERT INTO notes (id) VALUES (1)" => Err(Unserved::Server(Box::new(duplicate()))),
        "UPDATE notes SET n = n + 1" => Err(Unserved::Server(Box::new(conflict()))),
        _ => Ok(Returned::default()),
    }));
    let statements = vec![
        Statement::change("DELETE FROM notes", vec![]),
        Statement::change("INSERT INTO notes (id) VALUES (1)", vec![]),
    ];
    let error = ran(&sql, statements).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(
        error.reason(),
        "statement 2: error 23505 of the constraint notes_pkey"
    );
    let said = error.said().unwrap();
    assert_eq!(said.sqlstate(), Some("23505"));
    assert_eq!(said.constraint(), Some("notes_pkey"));
    let shown = format!("{error} {error:?}");
    assert!(!shown.contains("ada@example.com"), "{shown}");
    assert_eq!(
        sql.server.asked(),
        [
            "open",
            "execute ROLLBACK",
            "query SELECT CAST(pg_is_in_recovery() AS integer)",
            "execute BEGIN",
            "execute DELETE FROM notes",
            "execute INSERT INTO notes (id) VALUES (1)",
            "execute ROLLBACK",
        ]
    );

    let statements = vec![Statement::query("UPDATE notes SET n = n + 1", vec![])];
    let error = ran(&sql, statements).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert_eq!(error.reason(), "statement 1: error 40001");
}

#[test]
fn a_message_that_names_no_row_s_data_is_written_beside_its_code_where_asked() {
    let ended = Reported {
        severity: "FATAL".to_owned(),
        sqlstate: "57P01".to_owned(),
        message: "terminating connection due to administrator command".to_owned(),
        detail: Some("ada@example.com".to_owned()),
        hint: Some("ada@example.com".to_owned()),
        constraint: None,
    };
    let script = move |sql: &str| match sql {
        "INSERT INTO notes (id) VALUES (1)" => Err(Unserved::Server(Box::new(duplicate()))),
        "SELECT 1" => Err(Unserved::Server(Box::new(ended.clone()))),
        _ => Ok(Returned::default()),
    };
    let coded = SpinPostgresSql::new(Scripted::new(script.clone()));
    let quoting = SpinPostgresSql::new(Scripted::new(script)).quoting(Quoting::Messages);
    for (sql, statement, reason) in [
        (&coded, "SELECT 1", "statement 1: error 57P01"),
        (
            &quoting,
            "SELECT 1",
            "statement 1: terminating connection due to administrator command (error 57P01)",
        ),
        (
            &quoting,
            "INSERT INTO notes (id) VALUES (1)",
            "statement 1: error 23505 of the constraint notes_pkey",
        ),
    ] {
        let error = ran(sql, vec![Statement::change(statement, vec![])]).unwrap_err();
        assert_eq!(error.reason(), reason);
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains("ada@example.com"), "{shown}");
        assert!(!shown.contains("duplicate key"), "{shown}");
    }
}

#[test]
fn a_transaction_refused_as_it_ends_is_rolled_back_and_names_no_statement() {
    let orphan = Reported {
        sqlstate: "23503".to_owned(),
        constraint: Some("notes_parent_fkey".to_owned()),
        ..duplicate()
    };
    let sql = SpinPostgresSql::new(Scripted::new(move |sql| match sql {
        "COMMIT" => Err(Unserved::Server(Box::new(orphan.clone()))),
        _ => Ok(Returned::default()),
    }));
    let statements = vec![Statement::change(
        "INSERT INTO notes (id) VALUES (2)",
        vec![],
    )];
    let error = ran(&sql, statements).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(
        error.reason(),
        "error 23503 of the constraint notes_parent_fkey"
    );
    assert_eq!(
        sql.server.asked().last().map(String::as_str),
        Some("execute ROLLBACK")
    );
}

#[test]
fn a_rollback_that_fails_leaves_the_error_that_came_first() {
    let sql = SpinPostgresSql::new(Scripted::new(|sql| match sql {
        "SELECT broken" => Err(Unserved::Server(Box::new(duplicate()))),
        "ROLLBACK" => Err(Unserved::Unrun("connection closed".to_owned())),
        _ => Ok(Returned::default()),
    }));
    let error = ran(&sql, vec![Statement::query("SELECT broken", vec![])]).unwrap_err();
    // The first rollback, before the transaction begins, fails as well, so
    // nothing is begun on a connection that may hold what another left.
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert_eq!(error.reason(), "the host could not run the statement");
    assert_eq!(sql.server.asked(), ["open", "execute ROLLBACK"]);

    let rolled = AtomicUsize::new(0);
    let sql = SpinPostgresSql::new(Scripted::new(move |sql| match sql {
        "SELECT broken" => Err(Unserved::Server(Box::new(duplicate()))),
        "ROLLBACK" => {
            if rolled.fetch_add(1, Ordering::Relaxed) == 0 {
                Ok(Returned::default())
            } else {
                Err(Unserved::Unrun("connection closed".to_owned()))
            }
        }
        _ => Ok(Returned::default()),
    }));
    let error = ran(&sql, vec![Statement::query("SELECT broken", vec![])]).unwrap_err();
    assert_eq!(
        error.reason(),
        "statement 1: error 23505 of the constraint notes_pkey"
    );
}

#[test]
fn each_type_a_value_holds_whole_is_read() {
    let kinds = [
        "int2", "int4", "int8", "text", "varchar", "bpchar", "name", "bytea", "int8", "text",
    ];
    let held = vec![
        Held::Integer(-2),
        Held::Integer(4),
        Held::Integer(i64::MAX),
        Held::Text("h\u{e9}llo".to_owned()),
        Held::Text("v".to_owned()),
        Held::Text("b ".to_owned()),
        Held::Raw(b"lunarlight".to_vec()),
        Held::Bytes(vec![0, 0xff]),
        Held::Null,
        Held::Null,
    ];
    let read = rows(one_row(&kinds, held)).unwrap();
    assert_eq!(
        read.rows,
        [vec![
            (-2).into(),
            4.into(),
            i64::MAX.into(),
            "h\u{e9}llo".into(),
            "v".into(),
            "b ".into(),
            "lunarlight".into(),
            vec![0, 0xff].into(),
            Value::Null,
            Value::Null,
        ]]
    );
}

#[test]
fn a_column_of_another_type_is_refused_and_named_where_a_row_has_it() {
    let sql = SpinPostgresSql::new(Scripted::new(|sql| {
        Ok(match sql {
            "SELECT 1 AS id, 1.5 AS price" => Returned {
                columns: vec![field("id", "int4"), field("price", "numeric")],
                rows: vec![vec![Held::Integer(1), Held::Other]],
            },
            "SELECT price FROM notes" => Returned {
                columns: vec![field("price", "numeric")],
                rows: vec![],
            },
            _ => Returned::default(),
        })
    }));
    let statements = vec![
        Statement::query("SELECT price FROM notes", vec![]),
        Statement::query("SELECT 1 AS id, 1.5 AS price", vec![]),
    ];
    let error = ran(&sql, statements).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(
        error.reason(),
        "statement 2: a column is of the type numeric; cast it to text in the statement"
    );
    let column = error.said().and_then(Said::column).unwrap();
    assert_eq!((column.index, column.name.as_str()), (1, "price"));
    assert_eq!(column.held, Unreadable::Type("numeric".to_owned()));
    // A null of the type is refused as well: the type is what is read.
    let null = rows(one_row(&["bool"], vec![Held::Null])).unwrap_err();
    assert_eq!(null.failed(), FailedKind::Refused);
}

#[test]
fn a_name_that_is_not_utf8_is_refused_and_named() {
    let error = rows(one_row(&["name"], vec![Held::Raw(vec![0xff])])).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    let column = error.said().and_then(Said::column).unwrap();
    assert_eq!((column.index, column.name.as_str()), (0, "c0"));
    assert_eq!(column.held, Unreadable::TextNotUtf8);
}

#[test]
fn a_value_unlike_its_column_is_not_read() {
    for (kind, held) in [
        ("int8", Held::Text("1".to_owned())),
        ("text", Held::Raw(b"a".to_vec())),
        ("name", Held::Text("a".to_owned())),
        ("bytea", Held::Other),
    ] {
        let error = rows(one_row(&[kind], vec![held])).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable, "{kind}");
        assert_eq!(
            error.reason(),
            "the host answered a value unlike its column"
        );
    }
    let more = Returned {
        columns: vec![],
        rows: vec![vec![Held::Null]],
    };
    assert_eq!(rows(more).unwrap_err().failed(), FailedKind::Unavailable);
}

#[test]
fn the_host_s_own_words_are_kept_and_told_where_they_quote_nothing() {
    let address = "postgres://ada:correct-horse@db.example:5432";
    let cases = [
        (
            format!("address {address} is not permitted"),
            FailedKind::Refused,
            "the component is not given the server's address",
        ),
        (
            "Unix sockets are not supported on WebAssembly".to_owned(),
            FailedKind::Refused,
            "the component is not given the server's address",
        ),
        (
            format!("invalid connection string: {address}"),
            FailedKind::Unaddressed,
            "the server's address cannot be read",
        ),
        (
            format!("error connecting to {address}"),
            FailedKind::Unavailable,
            "the host could not connect to the server",
        ),
        (
            "too many connections".to_owned(),
            FailedKind::Unavailable,
            "the host could not connect to the server",
        ),
    ];
    for (words, failed, reason) in cases {
        let unserved = Unserved::Unconnected(words.clone());
        let sql = SpinPostgresSql::new(Scripted::unconnected(unserved));
        let error = ran(&sql, vec![Statement::query("SELECT 1", vec![])]).unwrap_err();
        assert_eq!((error.failed(), error.reason()), (failed, reason));
        assert_eq!(error.said().unwrap().message().expose(), &words);
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains("correct-horse"), "{shown}");
        assert_eq!(sql.server.asked(), ["open"]);
    }
}

#[test]
fn what_failed_as_a_statement_ran_is_told_at_it() {
    let cases = [
        (
            Unserved::Unconverted("cannot convert 'correct horse'".to_owned()),
            FailedKind::Refused,
            "statement 1: the host could not bind or read a value",
        ),
        (
            Unserved::Unrun("query result exceeds limit of 1000 bytes\n\nStack".to_owned()),
            FailedKind::Refused,
            "statement 1: query result exceeds limit of 1000 bytes",
        ),
        (
            Unserved::Unrun("Error { kind: ToSql(0), cause: None }".to_owned()),
            FailedKind::Refused,
            "statement 1: a value is not of its parameter's type; cast the parameter in the statement",
        ),
        // The server's error in the driver's words is told by its SQLSTATE:
        // a constraint will refuse it again, and a conflict may not.
        (
            Unserved::Unrun(
                "Error { kind: Db, cause: Some(DbError { severity: \"ERROR\", \
                 code: SqlState(E23505), message: \"duplicate key value\" }) }"
                    .to_owned(),
            ),
            FailedKind::Refused,
            "statement 1: error 23505",
        ),
        (
            Unserved::Unrun(
                "Error { kind: Db, cause: Some(DbError { code: SqlState(E40001) }) }".to_owned(),
            ),
            FailedKind::Unavailable,
            "statement 1: error 40001",
        ),
        (
            Unserved::Unrun("code: SqlState(E2BP01)".to_owned()),
            FailedKind::Refused,
            "statement 1: error 2BP01",
        ),
        // Words that name no code, or not one Postgres writes, are the host's.
        (
            Unserved::Unrun("code: SqlState(E235050)".to_owned()),
            FailedKind::Unavailable,
            "statement 1: the host could not run the statement",
        ),
        (
            Unserved::Unrun("code: SqlState(E2350)".to_owned()),
            FailedKind::Unavailable,
            "statement 1: the host could not run the statement",
        ),
        (
            Unserved::Unrun("code: SqlState(Ea3505)".to_owned()),
            FailedKind::Unavailable,
            "statement 1: the host could not run the statement",
        ),
        (
            Unserved::Unrun("code: SqlState(E2350".to_owned()),
            FailedKind::Unavailable,
            "statement 1: the host could not run the statement",
        ),
        (
            Unserved::Unrun("Error { kind: Closed, cause: None }".to_owned()),
            FailedKind::Unavailable,
            "statement 1: the host could not run the statement",
        ),
        (
            Unserved::Other("correct horse".to_owned()),
            FailedKind::Unavailable,
            "statement 1: the host failed",
        ),
    ];
    for (unserved, failed, reason) in cases {
        let answered = unserved.clone();
        let sql = SpinPostgresSql::new(Scripted::new(move |sql| match sql {
            "SELECT 1" => Err(answered.clone()),
            _ => Ok(Returned::default()),
        }));
        let error = ran(&sql, vec![Statement::query("SELECT 1", vec![])]).unwrap_err();
        assert_eq!((error.failed(), error.reason()), (failed, reason));
        assert!(error.said().is_some());
        let shown = format!("{error:?} {unserved:?}");
        assert!(!shown.contains("correct horse"), "{shown}");
    }
}

#[test]
fn nothing_shows_a_value() {
    let shown = format!(
        "{:?} {:?} {:?} {:?} {:?}",
        Held::Text("correct horse".to_owned()),
        Held::Raw(b"correct horse".to_vec()),
        Unserved::Unconnected("correct horse".to_owned()),
        Unserved::Server(Box::new(Reported {
            message: "correct horse".to_owned(),
            ..conflict()
        })),
        SpinPostgresSql::new(Scripted::empty()),
    );
    assert!(!shown.contains("correct horse"), "{shown}");
    assert!(shown.contains("40001"), "{shown}");
    assert_eq!(
        format!("{:?}", SpinPostgresSql::new(Scripted::empty())),
        "SpinPostgresSql { .. }"
    );
    let redacted = lunarlight_secret::REDACTED;
    for (held, shown) in [
        (Held::Null, "Null".to_owned()),
        (Held::Other, "Other".to_owned()),
        (Held::Integer(7), format!("Integer({redacted})")),
        (
            Held::Text("hunter2".to_owned()),
            format!("Text({redacted})"),
        ),
        (
            Held::Bytes(b"hunter2".to_vec()),
            format!("Bytes({redacted})"),
        ),
        (Held::Raw(b"hunter2".to_vec()), format!("Raw({redacted})")),
    ] {
        assert_eq!(format!("{held:?}"), shown);
    }
}

#[test]
fn an_answer_names_its_columns_as_the_host_does() {
    let sql = SpinPostgresSql::new(Scripted::new(|sql| {
        Ok(match sql {
            "TWICE" => Returned {
                columns: vec![
                    field("id", "int8"),
                    field("id", "int4"),
                    field("?column?", "text"),
                ],
                rows: vec![vec![
                    Held::Integer(1),
                    Held::Integer(2),
                    Held::Text("a".to_owned()),
                ]],
            },
            // A statement that returned no row names its columns too, one
            // of a type no value holds among them.
            "NONE" => Returned {
                columns: vec![field("said", "text"), field("price", "numeric")],
                rows: vec![],
            },
            _ => Returned::default(),
        })
    }));
    let statements = vec![
        Statement::query("TWICE", vec![]),
        Statement::query("NONE", vec![]),
    ];
    let answers = ran(&sql, statements).unwrap();
    let twice = vec![vec![1.into(), 2.into(), "a".into()]];
    assert_eq!(
        answers,
        [
            Answer::named(["id", "id", "?column?"], twice),
            Answer::named(["said", "price"], vec![]),
        ]
    );
}
