use lunarlight_store::FailedKind;

use super::*;

#[test]
fn a_primary_or_extended_code_of_the_disk_or_a_lock_may_work_later() {
    for code in MAY_WORK_LATER {
        assert!(may_work_later(code.number()), "{}", code.name());
        assert!(may_work_later_named(code.name()), "{}", code.name());
        // An extended code is the primary one with more above its low byte.
        assert!(may_work_later(code.number() | (1 << 8)), "{}", code.name());
        assert!(may_work_later_named(&format!("{}_READ", code.name())));
    }
    for number in [0, 1, 19, 26, 275, 2067] {
        assert!(!may_work_later(number), "{number}");
    }
    for name in [
        "SQLITE_ERROR",
        "SQLITE_CONSTRAINT",
        "SQLITE_NOTADB",
        "SQLITE_BUSYNESS",
        "SQLITE_BUS",
        "",
    ] {
        assert!(!may_work_later_named(name), "{name}");
    }
}

#[test]
fn only_the_constraints_of_the_table_are_about_the_table() {
    for code in OF_THE_TABLE {
        assert!(of_the_table(code.number()), "{}", code.name());
        assert!(of_the_table_named(code.name()), "{}", code.name());
        // Every one is an extended code of SQLITE_CONSTRAINT.
        assert_eq!(code.number() & 0xff, 19, "{}", code.name());
    }
    // SQLITE_CONSTRAINT itself, and SQLITE_CONSTRAINT_TRIGGER.
    for number in [19, 1811] {
        assert!(!of_the_table(number), "{number}");
    }
    for name in [
        "SQLITE_CONSTRAINT",
        "SQLITE_CONSTRAINT_TRIGGER",
        "SQLITE_CONSTRAINT_UNIQUEX",
    ] {
        assert!(!of_the_table_named(name), "{name}");
    }
}

#[test]
fn a_message_of_the_disk_or_a_lock_is_read_by_its_words() {
    for code in MAY_WORK_LATER {
        assert_eq!(
            may_work_later_said(code.said()),
            Some(&code),
            "{}",
            code.name()
        );
        let longer = format!("{}: main", code.said());
        assert_eq!(may_work_later_said(&longer), Some(&code), "{}", code.name());
        assert_eq!(of_the_table_said(code.said()), None, "{}", code.name());
    }
    for message in [
        "",
        "database is locked!",
        "database is lockedx",
        "the database is locked",
        "database is locked:main",
        "Database is locked",
        "SQL logic error",
    ] {
        assert_eq!(may_work_later_said(message), None, "{message}");
    }
}

#[test]
fn a_constraint_of_the_table_is_read_by_its_words() {
    let named = |message: &str| of_the_table_said(message).map(Code::name);
    assert_eq!(
        named("UNIQUE constraint failed: notes.id"),
        Some("SQLITE_CONSTRAINT_UNIQUE")
    );
    assert_eq!(
        named("NOT NULL constraint failed: notes.id"),
        Some("SQLITE_CONSTRAINT_NOTNULL")
    );
    assert_eq!(
        named("CHECK constraint failed: n > 0"),
        Some("SQLITE_CONSTRAINT_CHECK")
    );
    assert_eq!(
        named("FOREIGN KEY constraint failed"),
        Some("SQLITE_CONSTRAINT_FOREIGNKEY")
    );
    for message in [
        "constraint failed",
        "UNIQUE constraint failed in notes",
        "a value: UNIQUE constraint failed",
        "database is locked",
    ] {
        assert_eq!(named(message), None, "{message}");
    }
    for code in OF_THE_TABLE {
        assert!(of_the_table_said(code.said()).is_some(), "{}", code.name());
    }
}

#[test]
fn what_quotes_the_text_of_a_statement_is_told_from_what_quotes_a_value() {
    let statements = [
        Statement::change("DELETE FROM notes", vec![]),
        Statement::query("SELECT shout(id) FROM old", vec!["a value".into()]),
    ];
    for said in [
        "near \"FROM\": syntax error at offset 7",
        "near \"FROM\": syntax error",
        "no such table: notes",
        "no such column: id at offset 13",
        "no such function: shout",
        "table old already exists at offset 13",
        "index old already exists",
    ] {
        assert!(quotes_the_text(said, &statements), "{said}");
    }
    for said in [
        "bad JSON path: 'a value'",
        "no such column: value",
        "no such table: elsewhere",
        "near \"value\": syntax error",
        "fts5: syntax error near \"value\"",
        "table old already exists, as a value",
    ] {
        assert!(!quotes_the_text(said, &statements), "{said}");
    }
    assert!(!quotes_the_text("no such table: notes", &[]));
}

#[test]
fn a_text_of_none_or_two_statements_is_told_by_its_place() {
    let one = Statement::query("SELECT 1", vec![]);
    let two = Statement::query("SELECT 1; SELECT 2", vec![]);
    let none = Statement::change("-- nothing", vec![]);
    assert_eq!(checked(&[]), Ok(()));
    assert_eq!(checked(&[one.clone(), one.clone()]), Ok(()));
    let reason = "statement 2: the text holds more than one statement";
    assert_eq!(
        checked(&[one.clone(), two, none.clone()]),
        Err(StoreError::refused(reason))
    );
    let reason = "statement 3: the text holds no statement";
    assert_eq!(
        checked(&[one.clone(), one, none]),
        Err(StoreError::refused(reason))
    );
}

#[test]
fn a_statement_that_begins_or_ends_a_transaction_is_refused_by_its_place() {
    let one = Statement::change("INSERT INTO notes VALUES (1)", vec![]);
    for control in ["COMMIT", "begin immediate", "-- done\nEND", "SAVEPOINT a"] {
        let error = checked(&[one.clone(), Statement::change(control, vec![])]).unwrap_err();
        assert_eq!(error.failed(), FailedKind::Refused, "{control}");
        assert_eq!(
            error.reason(),
            "statement 2: the statement begins or ends a transaction, \
             which the store begins and ends itself",
            "{control}",
        );
    }
    // A word that is a name, or in a string, begins nothing.
    let named = Statement::change("UPDATE notes SET \"end\" = 'COMMIT'", vec![]);
    assert_eq!(checked(&[one, named]), Ok(()));
}

#[test]
fn a_statement_s_count_is_its_own_only_where_the_total_moved() {
    let total = |total: i64| Value::Integer(total);
    assert_eq!(moved(&total(10), &total(10)), Ok(false));
    assert_eq!(moved(&total(10), &total(11)), Ok(true));
    assert_eq!(moved(&total(11), &total(10)), Ok(true));
    assert_eq!(changed(true, &total(3)), Ok(3));
    assert_eq!(changed(true, &total(0)), Ok(0));
    // The total stayed, and the last count is an earlier statement's.
    assert_eq!(changed(false, &total(4)), Ok(0));
    assert_eq!(own_changes(true, 3), 3);
    assert_eq!(own_changes(false, 4), 0);
}

#[test]
fn a_count_that_is_not_an_integer_is_no_count() {
    let uncounted =
        StoreError::unavailable("the database did not answer how many rows were changed");
    let integer = Value::Integer(10);
    for moved in [true, false] {
        assert_eq!(changed(moved, &Value::Integer(-3)), Err(uncounted.clone()));
    }
    for other in [
        Value::Null,
        Value::Text("10".to_owned()),
        Value::Bytes(vec![10]),
    ] {
        assert_eq!(moved(&other, &integer), Err(uncounted.clone()));
        assert_eq!(moved(&integer, &other), Err(uncounted.clone()));
        assert_eq!(moved(&other, &other), Err(uncounted.clone()));
        for moved in [true, false] {
            assert_eq!(changed(moved, &other), Err(uncounted.clone()));
        }
    }
}

#[test]
fn a_fraction_is_refused_and_its_column_named() {
    let why = "a column holds a fraction; cast it to text in the statement";
    let error = fraction(2, "price");
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(error.reason(), why);
    let said = error
        .said()
        .map(|said| (said.message().expose().to_owned(), said.column().cloned()));
    let column = Column {
        index: 2,
        name: "price".to_owned(),
        held: Unreadable::Fraction,
    };
    assert_eq!(said, Some((why.to_owned(), Some(column))));
}

#[test]
fn a_code_is_read_by_its_number_its_name_and_the_words_it_says() {
    let read = |code: &Code| (code.number(), code.name(), code.said());
    assert_eq!(
        MAY_WORK_LATER.first().map(read),
        Some((5, "SQLITE_BUSY", "database is locked"))
    );
    assert_eq!(
        OF_THE_TABLE.get(3).map(read),
        Some((
            1555,
            "SQLITE_CONSTRAINT_PRIMARYKEY",
            "UNIQUE constraint failed"
        ))
    );
}
