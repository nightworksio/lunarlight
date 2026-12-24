use lunarlight_store::{FailedKind, Value};

use super::*;

#[test]
fn an_error_of_a_class_about_the_moment_may_work_later() {
    for sqlstate in [
        "08006", "08001", "40001", "40P01", "53300", "55P03", "57014", "57P01", "58030",
    ] {
        assert!(may_work_later(sqlstate), "{sqlstate}");
        assert_eq!(told(sqlstate, "why").failed(), FailedKind::Unavailable);
    }
    for sqlstate in [
        "23505", "22P02", "42601", "42P01", "25P02", "0A000", "", "4",
    ] {
        assert!(!may_work_later(sqlstate), "{sqlstate}");
        assert_eq!(told(sqlstate, "why").failed(), FailedKind::Refused);
    }
    assert_eq!(told("23505", "error 23505").reason(), "error 23505");
}

#[test]
fn an_error_is_named_by_its_code_and_its_constraint() {
    assert_eq!(named("22P02", None), "error 22P02");
    assert_eq!(
        named("23505", Some("notes_pkey")),
        "error 23505 of the constraint notes_pkey"
    );
}

/// What a server says of a key that is there already.
fn duplicate() -> Reported {
    Reported {
        severity: "ERROR".to_owned(),
        sqlstate: "23505".to_owned(),
        message: "duplicate key value violates unique constraint \"notes_pkey\"".to_owned(),
        detail: Some("Key (email)=(ada@example.com) already exists.".to_owned()),
        hint: Some("ada@example.com is taken".to_owned()),
        constraint: Some("notes_pkey".to_owned()),
    }
}

#[test]
fn what_the_server_said_is_kept_and_its_code_told() {
    let server = duplicate();
    assert_eq!(server.named(), "error 23505 of the constraint notes_pkey");
    let error = server.told(server.named());
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(error.reason(), "error 23505 of the constraint notes_pkey");
    let said = error.said().unwrap();
    assert_eq!(said.message().expose(), &server.message);
    assert_eq!(said.severity(), Some("ERROR"));
    assert_eq!(said.sqlstate(), Some("23505"));
    assert_eq!(
        said.detail().map(|detail| detail.expose().as_str()),
        server.detail.as_deref()
    );
    assert_eq!(
        said.hint().map(|hint| hint.expose().as_str()),
        server.hint.as_deref()
    );
    assert_eq!(said.constraint(), Some("notes_pkey"));

    let bare = Reported {
        severity: "FATAL".to_owned(),
        sqlstate: "57P01".to_owned(),
        message: "terminating connection due to administrator command".to_owned(),
        detail: None,
        hint: None,
        constraint: None,
    };
    let error = bare.told(bare.named());
    assert_eq!(error.failed(), FailedKind::Unavailable);
    let said = error.said().unwrap();
    assert_eq!(
        (said.detail(), said.hint(), said.constraint()),
        (None, None, None)
    );
}

/// What a server says as an administrator ends the connection.
fn terminated() -> Reported {
    Reported {
        severity: "FATAL".to_owned(),
        sqlstate: "57P01".to_owned(),
        message: "terminating connection due to administrator command".to_owned(),
        detail: Some("ada@example.com".to_owned()),
        hint: Some("ada@example.com".to_owned()),
        constraint: None,
    }
}

#[test]
fn a_message_is_quoted_only_of_a_class_that_names_no_row_s_data() {
    for sqlstate in [
        "08006", "08P01", "28000", "28P01", "53300", "53200", "57P01", "57014", "3D000",
    ] {
        assert!(quoted(sqlstate), "{sqlstate}");
    }
    for sqlstate in [
        "23505", "22P02", "42601", "42P01", "40001", "55P03", "58030", "3D001", "3F000", "XX000",
        "", "5",
    ] {
        assert!(!quoted(sqlstate), "{sqlstate}");
    }
}

#[test]
fn quoting_writes_the_message_before_the_code_and_nothing_else() {
    let ended = terminated();
    assert_eq!(ended.worded(Quoting::Codes), "error 57P01");
    assert_eq!(ended.worded(Quoting::default()), "error 57P01");
    let worded = ended.worded(Quoting::Messages);
    assert_eq!(
        worded,
        "terminating connection due to administrator command (error 57P01)"
    );
    let error = ended.told(worded);
    assert_eq!(error.failed(), FailedKind::Unavailable);
    assert_eq!(
        error.clone().at_statement(2).reason(),
        "statement 2: terminating connection due to administrator command (error 57P01)"
    );
    // The detail and the hint are kept, never written.
    let shown = format!("{error} {error:?}");
    assert!(!shown.contains("ada@example.com"), "{shown}");

    let login = Reported {
        sqlstate: "28P01".to_owned(),
        message: "password authentication failed for user \"app\"".to_owned(),
        ..terminated()
    };
    let error = login.told(login.worded(Quoting::Messages));
    assert_eq!(
        error.reason(),
        "password authentication failed for user \"app\" (error 28P01)"
    );
    let missing = Reported {
        sqlstate: "3D000".to_owned(),
        message: "database \"notes\" does not exist".to_owned(),
        ..terminated()
    };
    assert_eq!(
        missing.worded(Quoting::Messages),
        "database \"notes\" does not exist (error 3D000)"
    );
    let silent = Reported {
        message: " ".to_owned(),
        ..terminated()
    };
    assert_eq!(silent.worded(Quoting::Messages), "error 57P01");
}

#[test]
fn quoting_leaves_a_message_that_may_name_a_row_s_data_out() {
    let server = duplicate();
    let worded = server.worded(Quoting::Messages);
    assert_eq!(worded, "error 23505 of the constraint notes_pkey");
    let shown = format!("{:?}", server.told(worded));
    assert!(!shown.contains("duplicate key"), "{shown}");
    assert!(!shown.contains("ada@example.com"), "{shown}");
}

#[test]
fn what_may_quote_a_value_is_not_shown() {
    let server = duplicate();
    let shown = format!("{server:?} {:?}", server.told(server.named()));
    assert!(!shown.contains("ada@example.com"), "{shown}");
    assert!(!shown.contains("duplicate key"), "{shown}");
    assert!(shown.contains("23505"), "{shown}");
    assert!(shown.contains("notes_pkey"), "{shown}");
    assert_eq!(
        format!("{server:?}"),
        format!(
            "Reported {{ severity: \"ERROR\", sqlstate: \"23505\", message: {REDACTED:?}, \
             detail: Some({REDACTED:?}), hint: Some({REDACTED:?}), constraint: Some(\"notes_pkey\") }}"
        )
    );
}

#[test]
fn a_statement_is_given_as_many_values_as_it_has_parameters() {
    let insert = "INSERT INTO notes (id, body) VALUES ($1, $2)";
    let two = || vec![Value::Integer(1), Value::Text("$3".to_owned())];
    let fine = [
        Statement::change("SELECT '$1'", vec![]),
        Statement::change(insert, two()),
    ];
    assert_eq!(checked(&fine), Ok(()));
    let short = [
        Statement::change(insert, two()),
        Statement::change(insert, vec![Value::Null]),
    ];
    let error = checked(&short).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(
        error.reason(),
        "statement 2: it has 2 parameters and was given 1 value"
    );
    let long = [Statement::query("SELECT 1", vec![Value::Null])];
    let error = checked(&long).unwrap_err();
    assert_eq!(
        error.reason(),
        "statement 1: it has 0 parameters and was given 1 value"
    );
    // A statement that ends the transaction is refused, whatever it counts.
    let ends = [
        Statement::change(insert, two()),
        Statement::change("COMMIT", vec![]),
    ];
    for refused in [checked(&ends), uncontrolled(&ends)] {
        assert_eq!(
            refused.map_err(|error| error.reason().to_owned()),
            Err("statement 2: the statement begins or ends a transaction, \
                 which the store begins and ends itself"
                .to_owned())
        );
    }
    assert_eq!(uncontrolled(&fine), Ok(()));
    assert_eq!(uncontrolled(&short), Ok(()));
    assert_eq!(bound(3, 3), Ok(()));
    assert_eq!(
        bound(1, 0).map_err(|error| error.reason().to_owned()),
        Err("it has 1 parameter and was given 0 values".to_owned())
    );
    assert_eq!(
        bound(2, 3).map_err(|error| error.reason().to_owned()),
        Err("it has 2 parameters and was given 3 values".to_owned())
    );
}

#[test]
fn a_column_of_a_type_no_value_holds_is_refused_and_named() {
    let error = typed(1, "price", "numeric");
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(
        error.reason(),
        "a column is of the type numeric; cast it to text in the statement"
    );
    let column = error.said().and_then(Said::column).unwrap();
    assert_eq!((column.index, column.name.as_str()), (1, "price"));
    assert_eq!(column.held, Unreadable::Type("numeric".to_owned()));
}

#[test]
fn the_longest_timeout_is_the_longest_statement_timeout_postgres_holds() {
    assert_eq!(
        MOST_TIMEOUT.as_millis(),
        u128::from(i32::MAX.unsigned_abs())
    );
    assert_eq!(MOST_TIMEOUT_SIGNED.as_millis(), i128::from(i32::MAX));
    assert_eq!(
        SignedDuration::try_from(MOST_TIMEOUT).ok(),
        Some(MOST_TIMEOUT_SIGNED)
    );
}
