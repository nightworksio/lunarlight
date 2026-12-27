use std::error::Error as _;

use lunarlight_store::{Answer, Dialect, StoreError};
use lunarlight_testkit::{FakeRandom, ScriptedSql, answered, sendable};

use super::*;

const INSERT: &str = "INSERT INTO notes (id, owner, body) VALUES ($1, $2, $3)";

/// A note: its id the row's number, an owner every row has, and a body
/// of three letters drawn.
fn notes() -> Factory {
    Factory::new(INSERT)
        .column("id", |draw| draw.row())
        .fixed("owner", "ada")
        .column("body", |draw| draw.letters(3))
}

fn draw(random: &FakeRandom) -> Draw<'_> {
    Draw {
        random,
        row: 1,
        failed: None,
    }
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

#[test]
fn a_draw_reads_its_bytes_as_what_is_asked_for() {
    let random = FakeRandom::of([7, 0, 0, 0, 0, 0, 0, 0, 1, 2, 25, 26, 255]);
    let mut draw = draw(&random);
    // Seven, of the three from 10: the second of them.
    assert_eq!(draw.integer(10, 12), 11);
    assert_eq!(draw.bytes(2), [1, 2]);
    assert_eq!(draw.letters(3), "zav");
    assert_eq!(draw.letters(0), "");
    assert!(draw.failed.is_none());
}

#[test]
fn an_integer_is_drawn_between_its_bounds_in_either_order() {
    let five = || FakeRandom::of([5, 0, 0, 0, 0, 0, 0, 0]);
    for (low, high, drawn) in [
        (10, 12, 12),
        (12, 10, 12),
        (-1, 1, 1),
        (4, 4, 4),
        (0, 5, 5),
        (0, 4, 0),
        (i64::MIN, i64::MAX, -9_223_372_036_854_775_803),
        (i64::MAX, i64::MIN, -9_223_372_036_854_775_803),
        (9_223_372_036_854_775_806, i64::MAX, i64::MAX),
    ] {
        let random = five();
        assert_eq!(draw(&random).integer(low, high), drawn, "{low} to {high}");
    }
    // The highest number there is, of every integer there is, is the
    // highest of those.
    let highest = FakeRandom::of([0xff; 8]);
    assert_eq!(draw(&highest).integer(i64::MIN, i64::MAX), i64::MAX);
}

#[test]
fn one_of_a_list_is_drawn_or_none_of_an_empty_one() {
    let random = FakeRandom::of([5, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0]);
    let mut draw = draw(&random);
    assert_eq!(draw.pick(&["a", "b", "c"]), Some(&"c"));
    assert_eq!(draw.pick(&["a", "b", "c"]), Some(&"a"));
    let none: &[i64] = &[];
    assert_eq!(draw.pick(none), None);
    // It drew to pick, and the source had no more: that is kept.
    assert!(draw.failed.is_some());
}

#[test]
fn a_draw_shows_its_row_alone() {
    let random = FakeRandom::of([9]);
    assert_eq!(format!("{:?}", draw(&random)), "Draw { row: 1, .. }");
}

#[test]
fn rows_are_made_in_the_order_of_their_columns_and_numbered() {
    let random = FakeRandom::of([0, 1, 2, 25, 26, 27]);
    assert_eq!(
        notes().rows(2, &random),
        Ok(vec![
            vec![Value::Integer(1), text("ada"), text("abc")],
            vec![Value::Integer(2), text("ada"), text("zab")],
        ])
    );
    assert_eq!(notes().rows(0, &random), Ok(vec![]));
    let later = notes().counting_from(40).rows(2, &FakeRandom::of([0; 6]));
    let ids = |rows: Vec<Vec<Value>>| -> Vec<Option<Value>> {
        rows.into_iter().map(|row| row.into_iter().next()).collect()
    };
    assert_eq!(
        later.map(ids),
        Ok(vec![Some(Value::Integer(40)), Some(Value::Integer(41))])
    );
    let last = notes()
        .counting_from(i64::MAX)
        .rows(2, &FakeRandom::of([0; 6]));
    assert_eq!(
        last.map(ids),
        Ok(vec![
            Some(Value::Integer(i64::MAX)),
            Some(Value::Integer(i64::MAX))
        ])
    );
}

#[test]
fn a_seed_makes_the_same_rows_in_every_run() {
    let made = |seed| notes().rows(3, &FakeRandom::seeded(seed)).unwrap();
    assert_eq!(made(7), made(7));
    assert_ne!(made(7), made(8));
    let rows = made(7);
    assert_ne!(rows.first(), rows.get(1));
}

#[test]
fn a_value_set_is_every_rows_whatever_made_it() {
    let random = FakeRandom::of([0; 6]);
    let set = notes().set("body", "said").set("id", 9_i64);
    assert_eq!(
        set.rows(2, &random),
        Ok(vec![
            vec![Value::Integer(9), text("ada"), text("said")],
            vec![Value::Integer(9), text("ada"), text("said")],
        ])
    );
    // The factory it was made of draws as before.
    assert_eq!(
        notes().rows(1, &random),
        Ok(vec![vec![Value::Integer(1), text("ada"), text("aaa")]])
    );
    let nothing = notes().set("owner", None::<String>);
    assert_eq!(
        nothing.rows(1, &random).map(|rows| rows.concat()),
        Ok(vec![Value::Integer(1), Value::Null, text("aaa")])
    );
}

#[test]
fn a_column_given_twice_or_set_unknown_is_refused_when_rows_are_asked_for() {
    let random = FakeRandom::of([0; 6]);
    let twice = notes().fixed("owner", "bo");
    assert_eq!(
        twice.rows(1, &random),
        Err(SeedError::Twice {
            column: "owner".to_owned()
        })
    );
    let unknown = notes().set("ownr", "bo");
    assert_eq!(
        unknown.rows(1, &random),
        Err(SeedError::Unknown {
            column: "ownr".to_owned()
        })
    );
    // The first fault is the one that is said, and nothing was drawn.
    let both = notes().set("ownr", "bo").fixed("id", 1_i64);
    assert_eq!(
        both.rows(1, &random),
        Err(SeedError::Unknown {
            column: "ownr".to_owned()
        })
    );
    assert_eq!(random.bytes(6), Ok(vec![0; 6]));
}

#[test]
fn a_source_with_no_bytes_fails_the_rows() {
    let short = FakeRandom::of([0, 1, 2, 3]);
    let Err(SeedError::Random(first)) = notes().rows(2, &short) else {
        panic!("the second row's letters were not there to draw");
    };
    assert!(first.to_string().contains("1 byte left"), "{first}");
    // The first draw that failed is the one that is said.
    let none = FakeRandom::of([]);
    let Err(SeedError::Random(first)) = notes().rows(2, &none) else {
        panic!("nothing was there to draw");
    };
    assert!(first.to_string().contains("0 bytes left"), "{first}");
    let two_then_three = Factory::new(INSERT)
        .column("id", |draw| draw.bytes(2))
        .column("owner", |draw| draw.bytes(3));
    let Err(SeedError::Random(first)) = two_then_three.rows(1, &none) else {
        panic!("nothing was there to draw");
    };
    assert!(first.to_string().contains("2 were asked for"), "{first}");
}

/// A database that keeps `count` rows of [`INSERT`], as SQLite is handed
/// it.
fn keeping(count: usize) -> Database<ScriptedSql> {
    let asked = "INSERT INTO notes (id, owner, body) VALUES (?1, ?2, ?3)";
    let inserts = vec![(asked, Answer::changed(1)); count];
    Database::new(ScriptedSql::new(Dialect::Sqlite).answering(inserts))
}

/// A database that is asked nothing.
fn unasked() -> Database<ScriptedSql> {
    Database::new(ScriptedSql::new(Dialect::Sqlite))
}

#[test]
fn rows_are_inserted_in_one_transaction_and_answered() {
    let database = keeping(2);
    let random = FakeRandom::of([0, 1, 2, 25, 26, 27]);
    let rows = answered(sendable(notes().insert(&database, 2, &random))).unwrap();
    let made = vec![
        vec![Value::Integer(1), text("ada"), text("abc")],
        vec![Value::Integer(2), text("ada"), text("zab")],
    ];
    assert_eq!(rows, Ok(made.clone()));
    let sent = database.sql().sent();
    assert_eq!(sent.len(), 1);
    let bound: Vec<Vec<Value>> = sent.concat().into_iter().map(|one| one.params).collect();
    assert_eq!(bound, made);
    database.sql().finish().unwrap();
}

#[test]
fn no_rows_ask_the_database_nothing() {
    let database = unasked();
    let none = answered(notes().insert(&database, 0, &FakeRandom::of([]))).unwrap();
    assert_eq!(none, Ok(vec![]));
    assert_eq!(
        database.sql().sent(),
        Vec::<Vec<lunarlight_store::Statement>>::new()
    );
    database.sql().finish().unwrap();
}

#[test]
fn rows_that_are_not_made_or_not_kept_are_refused() {
    // Not made: nothing is sent.
    let database = unasked();
    let unmade = answered(notes().insert(&database, 1, &FakeRandom::of([]))).unwrap();
    assert!(matches!(unmade, Err(SeedError::Random(_))), "{unmade:?}");
    let unknown = answered(notes().set("ownr", 1_i64).insert(
        &database,
        1,
        &FakeRandom::of([0; 3]),
    ));
    assert_eq!(
        unknown.unwrap(),
        Err(SeedError::Unknown {
            column: "ownr".to_owned()
        })
    );
    // A statement that names no parameter for a column is refused as one.
    let narrow = Factory::new("INSERT INTO notes (id) VALUES ($1)")
        .fixed("id", 1_i64)
        .fixed("owner", "ada");
    let unused = answered(narrow.insert(&database, 1, &FakeRandom::of([]))).unwrap();
    assert_eq!(unused, Err(SeedError::Sql(SqlError::Unused { number: 2 })));
    assert_eq!(
        database.sql().sent(),
        Vec::<Vec<lunarlight_store::Statement>>::new()
    );
    database.sql().finish().unwrap();
    // Not kept: the database's own error.
    let away = StoreError::unavailable("no answer in 5s");
    let asked = "INSERT INTO notes (id, owner, body) VALUES (?1, ?2, ?3)";
    let sql = ScriptedSql::new(Dialect::Sqlite).failing([asked], away.clone());
    let database = Database::new(sql);
    let unkept = answered(notes().insert(&database, 1, &FakeRandom::of([0; 3]))).unwrap();
    assert_eq!(unkept, Err(SeedError::Sql(SqlError::Store(away))));
    database.sql().finish().unwrap();
}

#[test]
fn each_error_has_its_kind_and_says_what_went_wrong() {
    let unavailable = FakeRandom::of([]).bytes(1).unwrap_err();
    let unbound = SqlError::Unbound { number: 3 };
    for (error, kind, said, source) in [
        (
            SeedError::Twice {
                column: "id".to_owned(),
            },
            "twice",
            "the factory is given two columns `id`".to_owned(),
            None,
        ),
        (
            SeedError::Unknown {
                column: "ownr".to_owned(),
            },
            "unknown",
            "a value is set for `ownr`, and the factory has no such column".to_owned(),
            None,
        ),
        (
            SeedError::Random(unavailable.clone()),
            "random",
            format!("the rows were not made: {unavailable}"),
            Some(unavailable.to_string()),
        ),
        (
            SeedError::from(unbound.clone()),
            "sql",
            format!("the rows were not kept: {unbound}"),
            Some(unbound.to_string()),
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("sql.seed.{kind}")
        );
        assert_eq!(error.source().map(ToString::to_string), source);
    }
}

#[test]
fn a_factory_shows_its_statement_and_its_columns_and_no_value() {
    let shown = format!("{:?}", notes().set("owner", "secret-4f9a"));
    assert_eq!(
        shown,
        format!("Factory {{ sql: {INSERT:?}, columns: [\"id\", \"owner\", \"body\"], .. }}")
    );
}
