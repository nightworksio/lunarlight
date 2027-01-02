//! The statements the tables are kept by, and what is made of an answer
//! no database of this crate's gives. That a real database keeps what they
//! say is `tests/webhooks.rs`'s to prove, over SQLite.

use lunarlight_testkit::{ScriptedSql, answered};

use super::*;

const LISTED: &str = "SELECT id, state, attempts, status, said, answer, took_ms, tried_at FROM lunarlight_webhook_delivery WHERE subscriber = ?1 ORDER BY tried_at DESC, id LIMIT ?2";
const FAILED: &str = "INSERT INTO lunarlight_webhook_standing (subscriber, failures, since) VALUES (?1, 1, ?2) ON CONFLICT (subscriber) DO UPDATE SET failures = lunarlight_webhook_standing.failures + 1 RETURNING failures, since, switched_off";
const WRITTEN: &str = "INSERT INTO lunarlight_webhook_delivery (subscriber, id, state, attempts, status, said, answer, took_ms, tried_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT (subscriber, id) DO UPDATE SET state = excluded.state, attempts = excluded.attempts, status = excluded.status, said = excluded.said, answer = excluded.answer, took_ms = excluded.took_ms, tried_at = excluded.tried_at";

fn to() -> SubscriberId {
    SubscriberId::new("s-1").unwrap()
}

/// A row of the records as this crate writes one.
fn row() -> Vec<Value> {
    vec![
        "e-1".into(),
        "again".into(),
        2.into(),
        503.into(),
        "it was answered 503".into(),
        Value::Null,
        40.into(),
        9_000.into(),
    ]
}

/// What the rows `rows` of the records are read as.
fn read_all(rows: Vec<Vec<Value>>) -> Vec<Record> {
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(LISTED, Answer::rows(rows))]);
    let listed = answered(Records(&sql).listed(&to(), 5)).unwrap();
    assert_eq!(sql.sent()[0][0].params, ["s-1".into(), Value::Integer(5)]);
    sql.finish().unwrap();
    listed.unwrap()
}

/// What a row of the records is read as.
fn read(row: Vec<Value>) -> Record {
    read_all(vec![row]).remove(0)
}

#[test]
fn a_record_is_read_as_it_was_written() {
    let record = read(row());
    assert_eq!(
        (record.id().as_str(), record.state()),
        ("e-1", RecordState::Again)
    );
    assert_eq!((record.attempts(), record.status()), (2, Some(503)));
    assert_eq!(
        (record.said(), record.answer()),
        (Some("it was answered 503"), None)
    );
    assert_eq!(
        (record.took(), record.at_ms()),
        (Duration::from_millis(40), 9_000)
    );
    // A clock that went back meanwhile tells of no time.
    let mut back = row();
    back[6] = Value::Integer(-1);
    assert_eq!(read(back).took(), Duration::ZERO);
}

#[test]
fn a_row_nothing_here_wrote_hides_no_other() {
    let wrong: [(usize, Value); 7] = [
        (0, "no id".into()),
        (0, Value::Null),
        (1, "lost".into()),
        (2, Value::Integer(-1)),
        (3, Value::Integer(70_000)),
        (3, "503".into()),
        (7, Value::Null),
    ];
    for (place, value) in wrong {
        let mut odd = row();
        odd[place] = value;
        let read = read_all(vec![odd, row()]);
        let ids: Vec<&str> = read.iter().map(|record| record.id().as_str()).collect();
        assert_eq!(ids, ["e-1"], "{place}");
        assert_eq!(read[0].state(), RecordState::Again);
    }
}

#[test]
fn a_standing_nothing_here_wrote_is_refused() {
    let record = read(row());
    let rows = [
        vec![],
        vec![vec![Value::Null, Value::Integer(1), Value::Null]],
        vec![vec![Value::Integer(-1), Value::Integer(1), Value::Null]],
    ];
    for rows in rows {
        let answers = [(FAILED, Answer::rows(rows)), (WRITTEN, Answer::changed(1))];
        let sql = ScriptedSql::new(Dialect::Sqlite).answering(answers);
        let refused = answered(Records(&sql).failed(&to(), &record)).unwrap();
        assert_eq!(
            refused.unwrap_err().reason(),
            "a row of lunarlight_webhook_standing is not how a subscriber stands"
        );
        sql.finish().unwrap();
    }
}

#[test]
fn a_word_that_switches_nobody_off_is_refused() {
    let asked = "SELECT switched_off FROM lunarlight_webhook_standing WHERE subscriber = ?1 AND switched_off IS NOT NULL";
    for word in [Value::from("bored"), Value::Integer(1)] {
        let answer = Answer::rows(vec![vec![word]]);
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(asked, answer)]);
        let refused = answered(Records(&sql).off(&to())).unwrap().unwrap_err();
        assert_eq!(
            refused.reason(),
            "a row of lunarlight_webhook_standing is not why a subscriber is off"
        );
        sql.finish().unwrap();
    }
}

#[test]
fn postgres_names_its_parameters_its_own_way_and_orders_ids_as_sqlite_does() {
    let sql = ScriptedSql::new(Dialect::Postgres);
    assert_eq!(Records(&sql).text("a = ? AND b < ?"), "a = $1 AND b < $2");
    let postgres = deliveries(Dialect::Postgres);
    assert_eq!(postgres.matches(" COLLATE \"C\"").count(), 2);
    assert_eq!(
        postgres.replace(" COLLATE \"C\"", ""),
        deliveries(Dialect::Sqlite)
    );
    sql.finish().unwrap();
}

#[test]
fn a_state_is_found_again_by_its_name() {
    for state in RecordState::ALL {
        assert_eq!(RecordState::named(state.name()), Some(state));
    }
    let names = RecordState::ALL.map(RecordState::name);
    assert_eq!(names, ["again", "given_up", "taken", "unsent"]);
}
