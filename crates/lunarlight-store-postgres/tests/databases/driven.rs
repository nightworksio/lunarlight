//! What this crate asks of a server and makes of its answers.

use std::time::{Duration, Instant};

use lunarlight_secret::Secret;
use lunarlight_store::{
    Answer, Closing, Column, Dialect, FailedKind, Sql as _, Statement, StoreError, Unreadable,
    Value,
};
use lunarlight_store_postgres::{Columns, Options, Postgres, Quoting, Timeout};

use crate::server::{Door, Reply, Sent, When, certified, serve, serving};

/// A connection to a server in plain text that answers with `replies`.
async fn driven(replies: Vec<(&'static str, Reply)>) -> (Postgres, Sent) {
    let (port, sent) = serve(Door::Plain, replies).await;
    let sql = connected(&format!("127.0.0.1:{port}/notes?sslmode=disable"), None).await;
    (sql.unwrap(), sent)
}

async fn connected(at: &str, roots: Option<String>) -> Result<Postgres, StoreError> {
    let options = Options {
        roots,
        ..Options::default()
    };
    connected_with(at, &options).await
}

async fn connected_with(at: &str, options: &Options) -> Result<Postgres, StoreError> {
    let address = Secret::named("DATABASE_URL", format!("postgres://ada:correct-horse@{at}"));
    Postgres::connect(&address, options).await
}

/// A timeout of `millis` milliseconds.
fn millis(millis: u64) -> Timeout {
    Timeout::new(Duration::from_millis(millis)).unwrap()
}

/// Limits short enough for a test to wait them out.
fn brief() -> Options {
    Options {
        connect: millis(300),
        statement: millis(200),
        ..Options::default()
    }
}

/// How many times the server was logged in to.
fn logins(sent: &Sent) -> usize {
    let sent = sent.lock().unwrap();
    sent.iter()
        .filter(|line| line.starts_with("client_encoding"))
        .count()
}

fn fails(when: When, code: &'static str, constraint: Option<&'static str>) -> Reply {
    Reply {
        fails: Some((when, code, constraint)),
        ..Reply::default()
    }
}

#[tokio::test]
async fn a_transaction_is_sent_whole_with_its_values_beside_the_text() {
    let insert = Reply {
        parameters: 4,
        tag: "INSERT 0 3",
        ..Reply::default()
    };
    let (sql, sent) = driven(vec![("INSERT", insert)]).await;
    assert_eq!(sql.dialect(), Dialect::Postgres);
    let params = vec![7.into(), "seven".into(), vec![b'7'].into(), Value::Null];
    let answers = sql.transaction(vec![Statement::change("INSERT", params)]);
    assert_eq!(answers.await.unwrap(), [Answer::changed(3)]);
    let sent = sent.lock().unwrap();
    assert!(sent[0].contains(" statement_timeout=30000 "), "{}", sent[0]);
    assert_eq!(
        sent[1..8],
        [
            "START TRANSACTION",
            "INSERT",
            "0 7",
            "0 seven",
            "1 7",
            "0 null",
            "COMMIT"
        ]
    );
}

/// The question a server that does not say whether it is a standby is asked.
const ASKED: &str = "SELECT CAST(pg_is_in_recovery() AS integer)";

/// What the server says of itself as it takes a login: nothing where `said` is
/// empty, as one before Postgres 14.
fn saying(said: &'static str) -> (&'static str, Reply) {
    let reply = Reply {
        tag: said,
        ..Reply::default()
    };
    ("STANDBY", reply)
}

#[tokio::test]
async fn a_server_that_says_it_is_a_standby_is_refused_and_asked_nothing() {
    let (port, sent) = serve(Door::Plain, vec![saying("on")]).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let refused = connected(&at, None).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Standby);
    assert!(!sent.lock().unwrap().iter().any(|sent| sent == ASKED));
}

#[tokio::test]
async fn a_server_that_does_not_say_what_it_is_is_asked_once_for_a_connection() {
    let answering = |answer: Option<&str>| Reply {
        columns: vec![23],
        row: answer
            .map(|answer| Some(answer.as_bytes().to_vec()))
            .into_iter()
            .collect(),
        tag: "SELECT 1",
        ..Reply::default()
    };
    let (sql, sent) = driven(vec![saying(""), (ASKED, answering(Some("0")))]).await;
    for _ in 0..2 {
        sql.transaction(vec![]).await.unwrap();
    }
    let asked = |sent: &Sent| {
        let sent = sent.lock().unwrap();
        sent.iter().filter(|sent| *sent == ASKED).count()
    };
    assert_eq!(asked(&sent), 1);
    let failing = fails(When::Run, "42883", None);
    for (answer, failed) in [
        (answering(Some("1")), FailedKind::Standby),
        // One that answers no row says nothing of itself.
        (answering(None), FailedKind::Standby),
        (failing, FailedKind::Refused),
    ] {
        let (port, sent) = serve(Door::Plain, vec![saying(""), (ASKED, answer)]).await;
        let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
        let refused = connected(&at, None).await.unwrap_err();
        assert_eq!(refused.failed(), failed);
        assert_eq!(asked(&sent), 1);
    }
}

/// Postgres reads a statement timeout of zero as none, so one shorter than
/// the millisecond it is told in is rounded up rather than down.
#[tokio::test]
async fn a_statement_timeout_shorter_than_a_millisecond_is_told_as_one() {
    let (port, sent) = serve(Door::Plain, vec![]).await;
    let options = Options {
        statement: Timeout::new(Duration::from_nanos(1)).unwrap(),
        ..Options::default()
    };
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let sql = connected_with(&at, &options).await.unwrap();
    sql.transaction(vec![]).await.unwrap();
    let login = sent.lock().unwrap()[0].clone();
    assert!(login.contains(" statement_timeout=1 "), "{login}");
}

#[tokio::test]
async fn a_row_is_read_by_the_types_of_its_columns() {
    let select = Reply {
        columns: vec![21, 23, 20, 25, 1043, 1042, 19, 17, 25],
        row: vec![
            Some(vec![0, 1]),
            Some(vec![0, 0, 0, 2]),
            Some(vec![0, 0, 0, 0, 0, 0, 0, 3]),
            Some(b"a".to_vec()),
            Some(b"b".to_vec()),
            Some(b"c".to_vec()),
            Some(b"d".to_vec()),
            Some(vec![0xff]),
            None,
        ],
        tag: "SELECT 1",
        ..Reply::default()
    };
    let another = Reply {
        columns: vec![16],
        row: vec![Some(vec![1])],
        tag: "SELECT 1",
        ..Reply::default()
    };
    let broken = Reply {
        columns: vec![23],
        ..another.clone()
    };
    let replies = vec![("SELECT", select), ("BOOL", another), ("BROKEN", broken)];
    let (sql, _) = driven(replies).await;
    let query = |sql: &str| vec![Statement::query(sql, vec![])];
    let row = vec![
        1.into(),
        2.into(),
        3.into(),
        "a".into(),
        "b".into(),
        "c".into(),
        "d".into(),
        vec![0xff].into(),
        Value::Null,
    ];
    let answers = sql.transaction(query("SELECT")).await;
    assert_eq!(Answer::first(answers.unwrap()).rows, [row]);
    let error = sql.transaction(query("BOOL")).await.unwrap_err();
    let typed = "a column is of the type bool; cast it to text in the statement";
    assert_eq!(
        (error.failed(), error.reason()),
        (FailedKind::Refused, &*format!("statement 1: {typed}"))
    );
    // The reason names no column; what was said names it, and its type.
    let said = error.said().unwrap();
    assert_eq!(said.message().expose(), typed);
    let column = Column {
        index: 0,
        name: "c".to_owned(),
        held: Unreadable::Type("bool".to_owned()),
    };
    assert_eq!(said.column(), Some(&column));
    assert_eq!(said.sqlstate(), None);
    let error = sql.transaction(query("BROKEN")).await.unwrap_err();
    assert_eq!(error.reason(), "statement 1: error deserializing column 0");
    assert_eq!(error.said().and_then(|said| said.column()), None);
}

#[tokio::test]
async fn an_error_tells_its_code_and_quotes_nothing_once_a_value_is_bound() {
    let replies = vec![
        ("UNREAD", fails(When::Read, "42601", None)),
        ("UNRUN", fails(When::Run, "22P02", None)),
        ("TWICE", fails(When::Run, "23505", Some("notes_pkey"))),
        ("CONFLICT", fails(When::Run, "40001", None)),
        ("FULL", fails(When::Run, "53100", None)),
        ("LOCKED", fails(When::Run, "55P03", None)),
        ("SLOW", fails(When::Run, "57014", None)),
        ("DISK", fails(When::Run, "58030", None)),
        ("LOST", fails(When::Run, "08006", None)),
        ("CLOSING", fails(When::ClosedReading, "", None)),
        ("CLOSED", fails(When::Closed, "", None)),
        (
            "FEW",
            Reply {
                parameters: 2,
                ..Reply::default()
            },
        ),
    ];
    let (sql, _) = driven(replies).await;
    for (statement, failed, reason) in [
        (
            "UNREAD",
            FailedKind::Refused,
            "statement 2: \"a value\" is wrong",
        ),
        ("UNRUN", FailedKind::Refused, "statement 2: error 22P02"),
        (
            "TWICE",
            FailedKind::Refused,
            "statement 2: error 23505 of the constraint notes_pkey",
        ),
        (
            "CONFLICT",
            FailedKind::Unavailable,
            "statement 2: error 40001",
        ),
        ("FULL", FailedKind::Unavailable, "statement 2: error 53100"),
        (
            "LOCKED",
            FailedKind::Unavailable,
            "statement 2: error 55P03",
        ),
        ("SLOW", FailedKind::Unavailable, "statement 2: error 57014"),
        ("DISK", FailedKind::Unavailable, "statement 2: error 58030"),
        ("LOST", FailedKind::Unavailable, "statement 2: error 08006"),
        (
            "CLOSING",
            FailedKind::Unavailable,
            "statement 2: connection closed",
        ),
        (
            "CLOSED",
            FailedKind::Unavailable,
            "statement 2: connection closed",
        ),
        (
            "FEW",
            FailedKind::Refused,
            "statement 2: it has 2 parameters and was given 0 values",
        ),
    ] {
        let first = Statement::change("FIRST", vec![]);
        let second = Statement::change(statement, vec![]);
        let error = sql.transaction(vec![first, second]).await.unwrap_err();
        assert_eq!((error.failed(), error.reason()), (failed, reason));
    }
}

#[tokio::test]
async fn what_the_server_said_is_kept_whole_beside_its_code() {
    let replies = vec![
        ("TWICE", fails(When::Run, "23505", Some("notes_pkey"))),
        ("CLOSED", fails(When::Closed, "", None)),
    ];
    let (sql, _) = driven(replies).await;
    let twice = vec![Statement::change("TWICE", vec![])];
    let error = sql.transaction(twice).await.unwrap_err();
    let said = error.said().unwrap();
    assert_eq!(said.severity(), Some("ERROR"));
    assert_eq!(said.sqlstate(), Some("23505"));
    assert_eq!(said.message().expose(), "\"a value\" is wrong");
    let detail = said.detail().map(|detail| detail.expose().as_str());
    assert_eq!(detail, Some("Key (id)=(a value) already exists."));
    let hint = said.hint().map(|hint| hint.expose().as_str());
    assert_eq!(hint, Some("Give an id other than a value."));
    assert_eq!(said.constraint(), Some("notes_pkey"));
    assert_eq!((said.statement(), said.offset()), (None, None));
    // The driver's error prints the detail, so the chain stops at the store's.
    assert!(std::error::Error::source(&error).is_none());
    let printed = format!("{error} {error:?}");
    assert!(!printed.contains("a value"), "{printed}");

    let closed = vec![Statement::change("CLOSED", vec![])];
    let error = sql.transaction(closed).await.unwrap_err();
    let said = error.said().unwrap();
    assert_eq!(said.message().expose(), "connection closed");
    assert_eq!((said.sqlstate(), said.severity()), (None, None));
    let source = std::error::Error::source(&error).map(ToString::to_string);
    assert_eq!(source.as_deref(), Some("connection closed"));

    let closed = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let away = connected(&format!("{closed}/notes?sslmode=disable"), None)
        .await
        .unwrap_err();
    let driver = std::error::Error::source(&away).unwrap();
    assert_eq!(driver.to_string(), "error connecting to server");
    assert!(driver.source().is_some(), "the socket's error is not kept");
}

#[tokio::test]
async fn a_database_that_stops_answering_is_given_up_on_and_connected_to_again() {
    let silent = fails(When::Silent, "", None);
    let (port, sent) = serve(Door::Plain, vec![("SILENT", silent)]).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let sql = connected_with(&at, &brief()).await.unwrap();
    let asked = Instant::now();
    let error = sql
        .transaction(vec![Statement::change("SILENT", vec![])])
        .await
        .unwrap_err();
    // The statement limit and the connect limit, and not a moment past them
    // that a slow machine could not account for.
    let waited = asked.elapsed();
    assert!(waited >= Duration::from_millis(500), "{waited:?}");
    assert!(waited < Duration::from_secs(5), "{waited:?}");
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert_eq!(error.reason(), "the database did not answer within 500 ms");
    // The question that went unanswered says the connection closed silent,
    // and for how long, as a reconnect after it would.
    let silent = Closing::Silent {
        waited: Duration::from_millis(500),
    };
    assert_eq!(error.closing(), Some(&silent));
    assert_eq!(error.closed(), None);
    assert_eq!(logins(&sent), 1);
    // The connection was given up on as the statement went unanswered, and
    // is made again without waiting for its check.
    let again = vec![Statement::change("FIRST", vec![])];
    let asked = Instant::now();
    assert_eq!(
        sql.transaction(again.clone()).await.unwrap(),
        [Answer::changed(0)]
    );
    let waited = asked.elapsed();
    assert!(waited < Duration::from_millis(300), "{waited:?}");
    assert_eq!(logins(&sent), 2);
    // One that answers is kept.
    assert_eq!(sql.transaction(again).await.unwrap(), [Answer::changed(0)]);
    assert_eq!(logins(&sent), 2);
}

#[tokio::test]
async fn a_database_that_never_answers_the_login_is_not_waited_for() {
    let silent = fails(When::Silent, "", None);
    let (port, _) = serve(Door::Plain, vec![("LOGIN", silent)]).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let asked = Instant::now();
    let error = connected_with(&at, &brief()).await.unwrap_err();
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert_eq!(error.reason(), "the database did not answer within 300 ms");
}

#[tokio::test]
async fn a_transaction_that_cannot_begin_or_end_says_so() {
    for (text, code, failed) in [
        ("COMMIT", "23503", FailedKind::Refused),
        ("START TRANSACTION", "57P01", FailedKind::Unavailable),
    ] {
        let (sql, _) = driven(vec![(text, fails(When::Run, code, None))]).await;
        let error = sql.transaction(vec![]).await.unwrap_err();
        assert_eq!(error.failed(), failed);
        assert_eq!(error.reason(), format!("error {code}"));
    }
}

#[tokio::test]
async fn a_connection_is_encrypted_to_a_server_whose_certificate_is_trusted() {
    let (pem, door) = certified();
    let (port, sent) = serve(door, vec![]).await;
    // A server that is not trusted is not spoken to, whether the address asks for
    // TLS or says nothing of it.
    for mode in ["", "?sslmode=prefer", "?sslmode=require"] {
        let untrusted = connected(&format!("127.0.0.1:{port}/notes{mode}"), None).await;
        let error = untrusted.unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable);
        assert_eq!(error.reason(), "error performing TLS handshake");
    }
    assert_eq!(sent.lock().unwrap().len(), 0);
    let sql = connected(&format!("127.0.0.1:{port}/notes"), Some(pem))
        .await
        .unwrap();
    assert_eq!(sql.transaction(vec![]).await.unwrap(), []);
    drop(sql);
    let end = loop {
        tokio::task::yield_now().await;
        let sent = sent.lock().unwrap();
        if sent.len() > 3 {
            break sent[1..].to_vec();
        }
    };
    let ended = [
        "START TRANSACTION",
        "COMMIT",
        "the end: unexpected end of file",
    ];
    assert_eq!(end, ended, "the connection was not closed as TLS is");
}

#[tokio::test]
async fn a_login_that_is_refused_is_told_by_its_code() {
    let (pem, door) = certified();
    let login = fails(When::Run, "28P01", None);
    let (port, sent) = serve(door, vec![("LOGIN", login)]).await;
    let refused = connected(&format!("127.0.0.1:{port}/notes"), Some(pem)).await;
    let error = refused.unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(error.reason(), "error 28P01");
    let sent = sent.lock().unwrap();
    assert!(sent[1].starts_with("SCRAM-SHA-256 "), "{}", sent[1]);
    assert!(!sent[1].contains("correct-horse"), "{}", sent[1]);
}

/// A server that answers it knows no TLS may be anyone in between.
#[tokio::test]
async fn a_server_without_tls_is_spoken_to_only_where_the_address_says_so() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let refusing = std::thread::spawn(move || {
        use std::io::{Read as _, Write as _};
        let (mut stream, _) = listener.accept().unwrap();
        let mut asked = [0; 8];
        stream.read_exact(&mut asked).unwrap();
        stream.write_all(b"N").unwrap();
        let mut rest = Vec::new();
        stream.read_to_end(&mut rest).unwrap();
        rest
    });
    let error = connected(&format!("127.0.0.1:{port}/notes"), None).await;
    assert_eq!(
        error.unwrap_err().reason(),
        "error performing TLS handshake"
    );
    assert_eq!(
        refusing.join().unwrap(),
        b"",
        "the login was sent in plain text"
    );
}

#[tokio::test]
async fn neither_an_error_nor_a_database_prints_its_address() {
    let (sql, _) = driven(vec![]).await;
    assert_eq!(format!("{sql:?}"), "Postgres { .. }");
    let unread = connected("localhost:port/notes", None).await.unwrap_err();
    assert_eq!(unread.failed(), FailedKind::Unaddressed);
    assert_eq!(unread.kind(), "unaddressed");
    assert_eq!(
        unread.reason(),
        "[REDACTED:DATABASE_URL] is not the address of a database"
    );
    let printed = format!("{unread} {unread:?}");
    for part in ["ada", "correct-horse", "localhost", "port", "notes"] {
        assert!(!printed.contains(part), "{printed}");
    }
    assert!(std::error::Error::source(&unread).is_none());
    let closed = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let away = connected(&format!("{closed}/notes?sslmode=disable"), None)
        .await
        .unwrap_err();
    assert_eq!(away.failed(), FailedKind::Unavailable);
    assert_eq!(away.reason(), "error connecting to server");
}

#[tokio::test]
async fn certificate_authorities_that_cannot_be_read_are_refused() {
    let begin = "-----BEGIN CERTIFICATE-----";
    let end = "-----END CERTIFICATE-----";
    for (roots, why) in [
        (String::new(), "there is no certificate in them"),
        (format!("{begin}\n"), "section end"),
        (format!("{begin}\nAAAA\n{end}\n"), "invalid"),
    ] {
        let error = connected("localhost/notes", Some(roots)).await.unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused);
        let reason = error.reason();
        assert!(
            reason.starts_with("the certificate authorities cannot be read: "),
            "{reason}"
        );
        assert!(reason.contains(why), "{reason}");
    }
}

/// What a transaction says once the connection it had has ended and none can
/// be made again.
fn unmade(why: &str, code: &str) -> String {
    format!("the connection ended ({why}) and could not be made again: error {code}")
}

/// Whether `error` keeps what the database said as it ended the connection
/// before: the server's message, its severity and its code, apart from what
/// the login after said.
fn kept_why_the_connection_ended(error: &StoreError, login: &str) {
    let closed = error.closed().unwrap();
    assert_eq!(error.closing(), Some(&Closing::from(closed.clone())));
    assert_eq!(
        closed.message().expose(),
        "terminating connection due to administrator command"
    );
    assert_eq!(closed.severity(), Some("FATAL"));
    assert_eq!(closed.sqlstate(), Some("57P01"));
    assert_eq!(error.said().unwrap().sqlstate(), Some(login));
}

#[tokio::test]
async fn a_connection_the_database_ended_during_a_statement_says_why_until_one_is_made_again() {
    let ended = fails(When::Terminated, "57P01", None);
    let (port, sent, refusing) = serving(Door::Plain, vec![("ENDED", ended)]).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let sql = connected(&at, None).await.unwrap();
    let first = || Statement::change("FIRST", vec![]);
    let statements = vec![first(), Statement::change("ENDED", vec![])];
    let error = sql.transaction(statements).await.unwrap_err();
    let said = (FailedKind::Unavailable, "statement 2: error 57P01");
    assert_eq!((error.failed(), error.reason()), said);
    *refusing.lock().unwrap() = Some("28000");
    // Every attempt says the same, and the database's own reason.
    for _ in 0..2 {
        let error = sql.transaction(vec![first()]).await.unwrap_err();
        let refused = unmade("error 57P01", "28000");
        assert_eq!(
            (error.failed(), error.reason()),
            (FailedKind::Refused, &*refused)
        );
        kept_why_the_connection_ended(&error, "28000");
    }
    *refusing.lock().unwrap() = None;
    let answered = sql.transaction(vec![first()]).await.unwrap();
    assert_eq!(answered, [Answer::changed(0)]);
    assert_eq!(logins(&sent), 4);
}

#[tokio::test]
async fn a_message_that_names_no_row_s_data_is_written_beside_its_code_where_asked() {
    let replies = vec![
        ("TWICE", fails(When::Run, "23505", Some("notes_pkey"))),
        ("UNRUN", fails(When::Run, "22P02", None)),
        ("SLOW", fails(When::Run, "57014", None)),
        ("LOST", fails(When::Run, "08006", None)),
        ("ENDED", fails(When::Terminated, "57P01", None)),
    ];
    let (port, _, refusing) = serving(Door::Plain, replies).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let options = Options {
        quoting: Quoting::Messages,
        ..Options::default()
    };
    let sql = connected_with(&at, &options).await.unwrap();
    // The fake server's message of every error is the same; what tells a
    // message that is written from one that is not is its code.
    for (statement, failed, reason) in [
        (
            "TWICE",
            FailedKind::Refused,
            "statement 1: error 23505 of the constraint notes_pkey",
        ),
        ("UNRUN", FailedKind::Refused, "statement 1: error 22P02"),
        (
            "SLOW",
            FailedKind::Unavailable,
            "statement 1: \"a value\" is wrong (error 57014)",
        ),
        (
            "LOST",
            FailedKind::Unavailable,
            "statement 1: \"a value\" is wrong (error 08006)",
        ),
        (
            "ENDED",
            FailedKind::Unavailable,
            "statement 1: terminating connection due to administrator command (error 57P01)",
        ),
    ] {
        let ran = sql.transaction(vec![Statement::change(statement, vec![])]);
        let error = ran.await.unwrap_err();
        assert_eq!((error.failed(), error.reason()), (failed, reason));
        // The detail and the hint are kept, and never written.
        let printed = format!("{error} {error:?}");
        assert!(!printed.contains("already exists"), "{printed}");
        assert!(!printed.contains("Give an id"), "{printed}");
    }
    *refusing.lock().unwrap() = Some("28000");
    let error = sql.transaction(vec![]).await.unwrap_err();
    let refused = "the connection ended (terminating connection due to administrator \
                   command (error 57P01)) and could not be made again: \"a value\" is \
                   wrong (error 28000)";
    assert_eq!(
        (error.failed(), error.reason()),
        (FailedKind::Refused, refused)
    );
    kept_why_the_connection_ended(&error, "28000");
}

#[tokio::test]
async fn a_connection_the_database_ended_between_transactions_says_why_as_during_one() {
    let ending = fails(When::Ending, "", None);
    let (port, _, refusing) = serving(Door::Plain, vec![("ENDING", ending)]).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let sql = connected(&at, None).await.unwrap();
    let ran = sql.transaction(vec![Statement::change("ENDING", vec![])]);
    assert_eq!(ran.await.unwrap(), [Answer::changed(0)]);
    // A database that cannot take a connection now is one to come back to.
    *refusing.lock().unwrap() = Some("57P03");
    let error = sql.transaction(vec![]).await.unwrap_err();
    let away = unmade("error 57P01", "57P03");
    assert_eq!(
        (error.failed(), error.reason()),
        (FailedKind::Unavailable, &*away)
    );
    kept_why_the_connection_ended(&error, "57P03");
}

#[tokio::test]
async fn a_connection_that_closed_without_a_word_says_so() {
    let closed = fails(When::Closed, "", None);
    let (port, _, refusing) = serving(Door::Plain, vec![("CLOSED", closed)]).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let sql = connected(&at, None).await.unwrap();
    let error = sql.transaction(vec![Statement::change("CLOSED", vec![])]);
    assert_eq!(
        error.await.unwrap_err().reason(),
        "statement 1: connection closed"
    );
    *refusing.lock().unwrap() = Some("28000");
    let error = sql.transaction(vec![]).await.unwrap_err();
    assert_eq!(error.reason(), unmade("connection closed", "28000"));
    // The driver's own words, which have no code of the server's, and no
    // silence: something was said.
    let closed = error.closed().unwrap();
    assert!(matches!(error.closing(), Some(Closing::Said(_))));
    assert_eq!(closed.message().expose(), "connection closed");
    assert_eq!((closed.severity(), closed.sqlstate()), (None, None));
}

/// A connection whose check is answered with an error that does not end it
/// is given up on all the same, and nothing ended its task: the error the
/// check was answered with is why, until one is made again.
#[tokio::test]
async fn a_connection_given_up_on_for_what_its_check_was_answered_with_says_so() {
    let checked = fails(When::Run, "XX000", None);
    let (port, sent, refusing) = serving(Door::Plain, vec![("CHECK", checked)]).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let sql = connected(&at, None).await.unwrap();
    *refusing.lock().unwrap() = Some("28000");
    for _ in 0..2 {
        let error = sql.transaction(vec![]).await.unwrap_err();
        assert_eq!(
            (error.failed(), error.reason()),
            (FailedKind::Refused, &*unmade("error XX000", "28000"))
        );
        let closed = error.closed().unwrap();
        assert_eq!(closed.message().expose(), "\"a value\" is wrong");
        assert_eq!(closed.severity(), Some("ERROR"));
        assert_eq!(closed.sqlstate(), Some("XX000"));
        assert_eq!(error.said().unwrap().sqlstate(), Some("28000"));
    }
    assert_eq!(logins(&sent), 3);
}

#[tokio::test]
async fn a_database_that_stopped_answering_says_so_when_none_can_be_made_again() {
    let silent = fails(When::Silent, "", None);
    let (port, _, refusing) = serving(Door::Plain, vec![("SILENT", silent)]).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let sql = connected_with(&at, &brief()).await.unwrap();
    let error = sql.transaction(vec![Statement::change("SILENT", vec![])]);
    let error = error.await.unwrap_err();
    assert_eq!(error.reason(), "the database did not answer within 500 ms");
    let first = error.closing().cloned();
    *refusing.lock().unwrap() = Some("28000");
    // The connection closed with nothing said past both timeouts, and every
    // attempt says so until one is made again.
    for _ in 0..2 {
        let error = sql.transaction(vec![]).await.unwrap_err();
        let silent = "the database said nothing within 500 ms, \
                      the statement and connect timeouts together";
        assert_eq!(error.reason(), unmade(silent, "28000"));
        // Nothing was said, so nothing is kept: the reason says it, and the
        // closing says it was silent for both timeouts together.
        assert_eq!(error.closed(), None);
        let waited = Duration::from_millis(500);
        assert_eq!(error.closing(), Some(&Closing::Silent { waited }));
        assert_eq!(error.closing(), first.as_ref());
        assert_eq!(error.failed(), FailedKind::Refused);
    }
}

/// A connection that is idle when its server goes silent is given up on
/// when it does not answer its check, within the connect timeout alone.
#[tokio::test]
async fn a_connection_whose_check_goes_unanswered_says_so_when_none_can_be_made_again() {
    let silent = fails(When::Silent, "", None);
    let (port, _, refusing) = serving(Door::Plain, vec![("CHECK", silent)]).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let sql = connected_with(&at, &brief()).await.unwrap();
    *refusing.lock().unwrap() = Some("28000");
    let error = sql.transaction(vec![]).await.unwrap_err();
    let unanswered = "the database did not answer within 300 ms";
    assert_eq!(error.reason(), unmade(unanswered, "28000"));
    assert_eq!(error.closed(), None);
    let waited = Duration::from_millis(300);
    assert_eq!(error.closing(), Some(&Closing::Silent { waited }));
}

/// A connection held to integers and text, to a server that answers with
/// `replies`.
async fn narrow(replies: Vec<(&'static str, Reply)>) -> (Postgres, Sent) {
    let (port, sent) = serve(Door::Plain, replies).await;
    let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
    let options = Options {
        columns: Columns::IntegersAndText,
        ..Options::default()
    };
    (connected_with(&at, &options).await.unwrap(), sent)
}

/// A reply of one row of one column of the type `kind`, holding `held`.
fn one(kind: i32, held: &[u8]) -> Reply {
    Reply {
        columns: vec![kind],
        row: vec![Some(held.to_vec())],
        tag: "SELECT 1",
        ..Reply::default()
    }
}

#[tokio::test]
async fn a_store_held_to_integers_and_text_reads_those_alone() {
    let read = Reply {
        columns: vec![23, 20, 25, 1043],
        row: vec![
            Some(vec![0, 0, 0, 2]),
            Some(vec![0, 0, 0, 0, 0, 0, 0, 3]),
            Some(b"a".to_vec()),
            None,
        ],
        tag: "SELECT 1",
        ..Reply::default()
    };
    let replies = vec![
        ("READ", read),
        ("INT2", one(21, &[0, 1])),
        ("BPCHAR", one(1042, b"c")),
        ("NAME", one(19, b"d")),
        ("BYTEA", one(17, &[0xff])),
        ("BOOL", one(16, &[1])),
    ];
    let (sql, _) = narrow(replies).await;
    let query = |sql: &str| vec![Statement::query(sql, vec![])];
    let row = vec![2.into(), 3.into(), "a".into(), Value::Null];
    let answers = sql.transaction(query("READ")).await;
    assert_eq!(Answer::first(answers.unwrap()).rows, [row]);
    for (statement, kind) in [
        ("INT2", "int2"),
        ("BPCHAR", "bpchar"),
        ("NAME", "name"),
        ("BYTEA", "bytea"),
        ("BOOL", "bool"),
    ] {
        let error = sql.transaction(query(statement)).await.unwrap_err();
        let typed = format!("a column is of the type {kind}; cast it to text in the statement");
        assert_eq!(
            (error.failed(), error.reason()),
            (FailedKind::Refused, &*format!("statement 1: {typed}"))
        );
        let said = error.said().unwrap();
        assert_eq!(said.message().expose(), &typed);
        let column = Column {
            index: 0,
            name: "c".to_owned(),
            held: Unreadable::Type(kind.to_owned()),
        };
        assert_eq!(said.column(), Some(&column));
    }
}

/// The refusal is made as the rows are read, inside the transaction, so it
/// is not committed, and a write before it is not kept.
#[tokio::test]
async fn a_column_a_narrow_store_refuses_keeps_nothing_its_transaction_wrote() {
    let insert = Reply {
        tag: "INSERT 0 1",
        ..Reply::default()
    };
    let (sql, sent) = narrow(vec![("INSERT", insert), ("INT2", one(21, &[0, 1]))]).await;
    let statements = vec![
        Statement::change("INSERT", vec![]),
        Statement::query("INT2", vec![]),
    ];
    let error = sql.transaction(statements).await.unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    // The transaction is rolled back as it is dropped, which is sent after
    // the error is answered.
    let end = loop {
        tokio::task::yield_now().await;
        let sent = sent.lock().unwrap();
        if sent.len() > 4 {
            break sent[1..].to_vec();
        }
    };
    assert_eq!(end, ["START TRANSACTION", "INSERT", "INT2", "ROLLBACK"]);
    // The same answer is read by a store that reads every column.
    let (every, _) = driven(vec![("INT2", one(21, &[0, 1]))]).await;
    let read = every.transaction(vec![Statement::query("INT2", vec![])]);
    // The server of these tests calls every column `c`.
    assert_eq!(
        read.await.unwrap(),
        [Answer::named(["c"], vec![vec![1.into()]])]
    );
}

#[tokio::test]
async fn an_answer_is_waited_for_as_long_as_the_bound_the_caller_set() {
    // Shorter than the statement and connect timeouts together, and longer.
    for bound in [150, 700] {
        let silent = fails(When::Silent, "", None);
        let (port, sent, refusing) = serving(Door::Plain, vec![("SILENT", silent)]).await;
        let at = format!("127.0.0.1:{port}/notes?sslmode=disable");
        let options = Options {
            answer: Some(millis(bound)),
            ..brief()
        };
        let sql = connected_with(&at, &options).await.unwrap();
        let asked = Instant::now();
        let error = sql.transaction(vec![Statement::change("SILENT", vec![])]);
        let error = error.await.unwrap_err();
        let waited = asked.elapsed();
        assert!(waited >= Duration::from_millis(bound), "{waited:?}");
        assert!(waited < Duration::from_secs(5), "{waited:?}");
        let unanswered = format!("the database did not answer within {bound} ms");
        assert_eq!(error.reason(), unanswered);
        let waited = Duration::from_millis(bound);
        assert_eq!(error.closing(), Some(&Closing::Silent { waited }));
        // The database still cancels a statement at the statement timeout.
        let login = sent.lock().unwrap()[0].clone();
        assert!(login.contains(" statement_timeout=200 "), "{login}");
        *refusing.lock().unwrap() = Some("28000");
        let error = sql.transaction(vec![]).await.unwrap_err();
        let silent =
            format!("the database said nothing within {bound} ms, the answer bound it was given");
        assert_eq!(error.reason(), unmade(&silent, "28000"));
        assert_eq!(error.closing(), Some(&Closing::Silent { waited }));
        assert_eq!(error.closed(), None);
    }
}
