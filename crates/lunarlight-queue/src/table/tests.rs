//! The statements the queue sends, the values it binds and what it makes
//! of each answer, through a database that answers what each test
//! scripted. That a real database keeps what they say is
//! `tests/table.rs`'s to prove, over SQLite.

use lunarlight_store::Answer;
use lunarlight_testkit::{ScriptedSql, StoppedClock};

use super::*;
use crate::testing::{id, mail, mail_queue, note, now};

const CLAIM: &str = "UPDATE lunarlight_queue SET attempts = CASE WHEN attempts < 9007199254740991 THEN attempts + 1 ELSE attempts END, claims = CASE WHEN claims < 9007199254740991 THEN claims + 1 ELSE claims END, visible_at = ?3 WHERE queue = ?1 AND state = 'waiting' AND visible_at <= ?2 AND id IN (SELECT id FROM lunarlight_queue WHERE queue = ?1 AND state = 'waiting' AND visible_at <= ?2 ORDER BY visible_at, sent_at, id LIMIT ?4) RETURNING id, body, attempts, sent_at, claims";
const CLAIM_POSTGRES: &str = "UPDATE lunarlight_queue SET attempts = CASE WHEN attempts < 9007199254740991 THEN attempts + 1 ELSE attempts END, claims = CASE WHEN claims < 9007199254740991 THEN claims + 1 ELSE claims END, visible_at = $3 WHERE queue = $1 AND state = 'waiting' AND visible_at <= $2 AND id IN (SELECT id FROM lunarlight_queue WHERE queue = $1 AND state = 'waiting' AND visible_at <= $2 ORDER BY visible_at, sent_at, id LIMIT $4 FOR UPDATE SKIP LOCKED) RETURNING id, body, attempts, sent_at, claims";
const DONE: &str = "UPDATE lunarlight_queue SET state = 'done', body = '', settled_at = ?5 WHERE queue = ?1 AND id = ?2 AND claims = ?3 AND attempts = ?4 AND state = 'waiting'";
const AGAIN: &str = "UPDATE lunarlight_queue SET visible_at = ?5 WHERE queue = ?1 AND id = ?2 AND claims = ?3 AND attempts = ?4 AND state = 'waiting'";
const ASIDE: &str = "UPDATE lunarlight_queue SET state = 'aside', settled_at = ?5, aside = ?6, reason = ?7 WHERE queue = ?1 AND id = ?2 AND claims = ?3 AND attempts = ?4 AND state = 'waiting'";
const PUT_BY: &str = "UPDATE lunarlight_queue SET state = 'aside', settled_at = ?3, aside = ?4, reason = ?5 WHERE queue = ?1 AND id = ?2 AND visible_at = ?6 AND state = 'waiting'";
const SENT: &str = "INSERT INTO lunarlight_queue (queue, id, body, state, attempts, sent_at, visible_at, claims) VALUES (?1, ?2, ?3, 'waiting', 0, ?4, ?5, ?4) ON CONFLICT (queue, id) DO NOTHING";
const LISTED: &str = "SELECT id, body, attempts, aside, reason FROM lunarlight_queue WHERE queue = ?1 AND state = 'aside' ORDER BY settled_at, id LIMIT ?2";
const REVIVED: &str = "UPDATE lunarlight_queue SET state = 'waiting', attempts = 0, visible_at = ?3, settled_at = NULL, aside = NULL, reason = NULL WHERE queue = ?1 AND id = ?2 AND state = 'aside'";
const DISCARDED: &str =
    "DELETE FROM lunarlight_queue WHERE queue = ?1 AND id = ?2 AND state = 'aside'";
const FORGOTTEN: &str =
    "DELETE FROM lunarlight_queue WHERE queue = ?1 AND state = 'done' AND settled_at < ?2";

const CLEARED: &str = "DELETE FROM lunarlight_queue WHERE queue = ?1 AND id IN (SELECT id FROM lunarlight_queue WHERE queue = ?1 AND state = 'done' AND visible_at < ?2 AND settled_at < ?2 ORDER BY visible_at LIMIT 2)";
const CLEARED_POSTGRES: &str = "DELETE FROM lunarlight_queue WHERE queue = $1 AND id IN (SELECT id FROM lunarlight_queue WHERE queue = $1 AND state = 'done' AND visible_at < $2 AND settled_at < $2 ORDER BY visible_at LIMIT 2 FOR UPDATE SKIP LOCKED)";

/// A clock a thousand seconds past the epoch.
fn clock() -> StoppedClock {
    let clock = StoppedClock::default();
    clock.advance(Duration::from_secs(1_000));
    clock
}

/// The queue over `sql`, each message claimed for a minute.
fn queue(sql: &ScriptedSql) -> SqlQueue<&ScriptedSql, StoppedClock> {
    SqlQueue::new(sql, clock(), Duration::from_mins(1)).unwrap()
}

/// The row of a message a claim numbered `sent_at` and `attempts` handed over.
fn row(id: &str, body: &str, attempts: i64, sent_at: i64) -> Vec<Value> {
    let claim = sent_at.saturating_add(attempts);
    [attempts, sent_at, claim]
        .map(Value::Integer)
        .into_iter()
        .fold(vec![id.into(), body.into()], |mut row, value| {
            row.push(value);
            row
        })
}

#[test]
fn a_claim_takes_a_batch_of_what_is_due_for_the_visibility() {
    let rows = vec![
        row("b", "{}", 1, 20),
        row("c", "[]", 3, 10),
        row("a", "{\"x\":1}", 2, 20),
    ];
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(CLAIM, Answer::rows(rows))]);
    let claimed = now(queue(&sql).batch(25).claim(&mail())).unwrap();
    assert_eq!(
        claimed,
        [
            Delivery::new(id("c"), "[]", 3).claimed(13),
            Delivery::new(id("a"), "{\"x\":1}", 2).claimed(22),
            Delivery::new(id("b"), "{}", 1).claimed(21),
        ]
    );
    let params = vec![
        "mail".into(),
        Value::Integer(1_000_000),
        Value::Integer(1_060_000),
        Value::Integer(25),
    ];
    assert_eq!(sql.sent(), [vec![Statement::query(CLAIM, params)]]);
    sql.finish().unwrap();
}

#[test]
fn postgres_passes_over_what_another_consumer_is_claiming() {
    let sql =
        ScriptedSql::new(Dialect::Postgres).answering([(CLAIM_POSTGRES, Answer::rows(vec![]))]);
    assert_eq!(now(queue(&sql).claim(&mail())), Ok(vec![]));
    let batch = &sql.sent()[0][0].params[3];
    assert_eq!(batch, &Value::Integer(10));
    sql.finish().unwrap();
}

#[test]
fn postgres_orders_names_and_ids_byte_by_byte_as_sqlite_does() {
    let postgres = table(Dialect::Postgres);
    assert_eq!(postgres.matches(" COLLATE \"C\"").count(), 2);
    assert_eq!(
        postgres.replace(" COLLATE \"C\"", ""),
        table(Dialect::Sqlite)
    );
}

#[test]
fn a_batch_takes_one_at_least() {
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(CLAIM, Answer::rows(vec![]))]);
    now(queue(&sql).batch(0).claim(&mail())).unwrap();
    assert_eq!(sql.sent()[0][0].params[3], Value::Integer(1));
    sql.finish().unwrap();
}

/// The values that set aside the row `id`, which is no message.
fn put_by(id: impl Into<Value>) -> Statement {
    let params = vec![
        "mail".into(),
        id.into(),
        Value::Integer(1_000_000),
        "unreadable".into(),
        UNREADABLE.into(),
        Value::Integer(1_060_000),
    ];
    Statement::change(PUT_BY, params)
}

#[test]
fn a_row_the_queue_did_not_write_is_set_aside_and_holds_up_no_other() {
    let bytes = || Value::Bytes(vec![0xff]);
    let odd = vec![
        vec!["short".into(), "{}".into(), Value::Integer(1)],
        row("a b", "{}", 1, 0),
        row("under", "{}", -1, 0),
        row("over", "{}", i64::from(u32::MAX) + 1, 0),
        vec![bytes(), bytes(), bytes(), bytes(), bytes()],
    ];
    let ids: Vec<Value> = odd.iter().map(|row| row[0].clone()).collect();
    for failed in [false, true] {
        let mut rows = odd.clone();
        rows.insert(2, row("a", "{}", 1, 0));
        // A row of no column names nothing to set aside.
        rows.push(Vec::new());
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(CLAIM, Answer::rows(rows))]);
        let texts = [PUT_BY; 5];
        let sql = if failed {
            sql.failing(texts, StoreError::unavailable("no answer"))
        } else {
            sql.answering(texts.map(|text| (text, Answer::changed(1))))
        };
        let claimed = now(queue(&sql).claim(&mail()));
        assert_eq!(
            claimed,
            Ok(vec![Delivery::new(id("a"), "{}", 1).claimed(1)])
        );
        let set_aside: Vec<Statement> = ids.iter().cloned().map(put_by).collect();
        assert_eq!(sql.sent()[1], set_aside);
        sql.finish().unwrap();
    }
}

#[test]
fn a_verdict_is_written_where_the_claim_still_holds() {
    let delivery = Delivery::new(id("n-1"), "{}", 2).claimed(41);
    let [claim, attempt] = [41, 2].map(Value::Integer);
    let claimed = vec!["mail".into(), "n-1".into(), claim, attempt];
    let with = |more: Vec<Value>| [claimed.clone(), more].concat();
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(DONE, Answer::changed(1))])
        .answering([(AGAIN, Answer::changed(1))])
        .answering([(ASIDE, Answer::changed(0))]);
    let table = queue(&sql);
    assert_eq!(
        now(table.settle(&mail(), &delivery, &Verdict::Done)),
        Ok(true)
    );
    let again = Verdict::Again {
        after: Duration::from_secs(30),
    };
    assert_eq!(now(table.settle(&mail(), &delivery, &again)), Ok(true));
    let aside = Verdict::Aside(Aside::new(AsideKind::Spent, "do\0wn"));
    assert_eq!(now(table.settle(&mail(), &delivery, &aside)), Ok(false));
    assert_eq!(
        sql.sent(),
        [
            vec![Statement::change(
                DONE,
                with(vec![Value::Integer(1_000_000)])
            )],
            vec![Statement::change(
                AGAIN,
                with(vec![Value::Integer(1_030_000)])
            )],
            vec![Statement::change(
                ASIDE,
                with(vec![
                    Value::Integer(1_000_000),
                    "spent".into(),
                    "do\u{fffd}wn".into()
                ])
            )],
        ]
    );
    sql.finish().unwrap();
}

#[test]
fn a_message_that_is_done_lets_go_of_what_was_done_long_ago() {
    let delivery = Delivery::new(id("n-1"), "{}", 1);
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(DONE, Answer::changed(0)), (CLEARED, Answer::changed(2))])
        .answering([(DONE, Answer::changed(1))]);
    let while_of = |seconds| queue(&sql).remembering(Duration::from_secs(seconds));
    // The answer is the verdict's own, whatever was let go of.
    let settled = now(while_of(999).settle(&mail(), &delivery, &Verdict::Done));
    assert_eq!(settled, Ok(false));
    let bound = vec!["mail".into(), Value::Integer(1_000)];
    assert_eq!(sql.sent()[0][1], Statement::change(CLEARED, bound));
    // Nothing was done before the clock began.
    let settled = now(while_of(1_000).settle(&mail(), &delivery, &Verdict::Done));
    assert_eq!(settled, Ok(true));
    sql.finish().unwrap();
}

#[test]
fn postgres_waits_for_nobody_to_let_go_of_what_was_done() {
    let sql = ScriptedSql::new(Dialect::Postgres);
    let cleared = queue(&sql).cleared(&mail(), 86_400_001).unwrap();
    assert_eq!(cleared.sql, CLEARED_POSTGRES);
    assert_eq!(cleared.params[1], Value::Integer(1), "a day is remembered");
    sql.finish().unwrap();
}

#[test]
fn a_wait_past_what_every_host_carries_is_held_to_it() {
    let delivery = Delivery::new(id("n-1"), "{}", 1);
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(AGAIN, Answer::changed(1))]);
    let forever = Verdict::Again {
        after: Duration::MAX,
    };
    now(queue(&sql).settle(&mail(), &delivery, &forever)).unwrap();
    assert_eq!(sql.sent()[0][0].params[4], Value::Integer(EXACT_INTEGER));
    sql.finish().unwrap();
}

#[test]
fn messages_are_sent_in_one_transaction_each_due_after_its_delay() {
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(SENT, Answer::changed(1)), (SENT, Answer::changed(0))]);
    let first = mail_queue().outgoing(id("n-1"), &note("a")).unwrap();
    let second = mail_queue()
        .outgoing(id("n-2"), &note("b"))
        .unwrap()
        .after(Duration::from_secs(5));
    let messages = vec![first.clone(), second.clone()];
    now(queue(&sql).send(&mail(), messages)).unwrap();
    let params = |outgoing: &Outgoing, due: i64| {
        vec![
            "mail".into(),
            outgoing.id().as_str().into(),
            outgoing.envelope().into(),
            Value::Integer(1_000_000),
            Value::Integer(due),
        ]
    };
    assert_eq!(
        sql.sent(),
        [vec![
            Statement::change(SENT, params(&first, 1_000_000)),
            Statement::change(SENT, params(&second, 1_005_000)),
        ]]
    );
    sql.finish().unwrap();
}

#[test]
fn nothing_to_send_asks_nothing() {
    let sql = ScriptedSql::new(Dialect::Sqlite);
    now(queue(&sql).send(&mail(), vec![])).unwrap();
    assert_eq!(sql.sent(), Vec::<Vec<Statement>>::new());
    sql.finish().unwrap();
}

#[test]
fn a_database_that_failed_is_a_queue_that_failed() {
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .failing([SENT], StoreError::unavailable("no answer in 5s"));
    let outgoing = mail_queue().outgoing(id("n-1"), &note("a")).unwrap();
    let failed = now(queue(&sql).send(&mail(), vec![outgoing])).unwrap_err();
    assert_eq!(failed.kind(), "unavailable");
    sql.finish().unwrap();
}

#[test]
fn the_messages_set_aside_are_listed_with_their_reasons() {
    let rows = vec![vec![
        "n-1".into(),
        "{}".into(),
        Value::Integer(5),
        "spent".into(),
        "its last try, 5 of 5, failed: down".into(),
    ]];
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(LISTED, Answer::rows(rows))]);
    let letters = now(queue(&sql).aside(&mail(), 7)).unwrap();
    let aside = Aside::new(AsideKind::Spent, "its last try, 5 of 5, failed: down");
    assert_eq!(
        letters,
        [DeadLetter::new(
            mail(),
            id("n-1"),
            Some("{}".to_owned()),
            5,
            aside
        )]
    );
    assert_eq!(
        sql.sent(),
        [vec![Statement::query(
            LISTED,
            vec!["mail".into(), Value::Integer(7)]
        )]]
    );
    sql.finish().unwrap();
}

#[test]
fn a_row_set_aside_the_queue_did_not_write_is_listed_as_unreadable_and_hides_no_other() {
    let letter = |id: &str, attempts: Value, kind: Value, reason: Value| {
        vec![id.into(), "{}".into(), attempts, kind, reason]
    };
    let (two, spent, why) = (Value::Integer(2), Value::from("spent"), Value::from("why"));
    let mut bodiless = letter("bodiless", two.clone(), spent.clone(), why.clone());
    bodiless[1] = Value::Null;
    let rows = vec![
        letter("kind", two.clone(), "dead".into(), why.clone()),
        letter("a", two.clone(), spent.clone(), why.clone()),
        letter("tries", Value::Integer(-1), spent.clone(), why.clone()),
        letter("count", "two".into(), spent.clone(), why.clone()),
        letter("reason", two.clone(), spent.clone(), Value::Null),
        bodiless,
        // Nobody can let go of these by an id, so they are passed over.
        letter("", two, spent, why),
        vec!["short".into(), Value::Null],
    ];
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(LISTED, Answer::rows(rows))]);
    let unread = |one: &str, body: Option<&str>| {
        let aside = Aside::new(AsideKind::Unreadable, UNREADABLE);
        DeadLetter::new(mail(), id(one), body.map(str::to_owned), 0, aside)
    };
    let spent = Aside::new(AsideKind::Spent, "why");
    let wanted = vec![
        unread("kind", Some("{}")),
        DeadLetter::new(mail(), id("a"), Some("{}".to_owned()), 2, spent),
        unread("tries", Some("{}")),
        unread("count", Some("{}")),
        unread("reason", Some("{}")),
        unread("bodiless", None),
    ];
    assert_eq!(now(queue(&sql).aside(&mail(), 7)), Ok(wanted));
    sql.finish().unwrap();
}

#[test]
fn a_message_set_aside_is_taken_up_again_from_its_first_try() {
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(REVIVED, Answer::changed(1))])
        .answering([(REVIVED, Answer::changed(0))]);
    let table = queue(&sql);
    assert_eq!(now(table.revive(&mail(), &id("n-1"))), Ok(true));
    assert_eq!(now(table.revive(&mail(), &id("n-2"))), Ok(false));
    let params = vec!["mail".into(), "n-1".into(), Value::Integer(1_000_000)];
    assert_eq!(sql.sent()[0], [Statement::change(REVIVED, params)]);
    sql.finish().unwrap();
}

#[test]
fn every_message_set_aside_is_taken_up_again_at_once() {
    let all = "UPDATE lunarlight_queue SET state = 'waiting', attempts = 0, visible_at = ?2, settled_at = NULL, aside = NULL, reason = NULL WHERE queue = ?1 AND state = 'aside'";
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(all, Answer::changed(3))]);
    assert_eq!(now(queue(&sql).revive_all(&mail())), Ok(3));
    let params = vec!["mail".into(), Value::Integer(1_000_000)];
    assert_eq!(sql.sent(), [[Statement::change(all, params)]]);
    sql.finish().unwrap();
}

#[test]
fn a_message_set_aside_is_let_go_of_by_its_id() {
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(DISCARDED, Answer::changed(1))])
        .answering([(DISCARDED, Answer::changed(0))]);
    let table = queue(&sql);
    assert_eq!(now(table.discard(&mail(), &id("n-1"))), Ok(true));
    assert_eq!(now(table.discard(&mail(), &id("n-2"))), Ok(false));
    let params = vec!["mail".into(), "n-1".into()];
    assert_eq!(sql.sent()[0], [Statement::change(DISCARDED, params)]);
    sql.finish().unwrap();
}

#[test]
fn a_message_is_one_statement_of_another_transaction() {
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(SENT, Answer::changed(1))]);
    let outgoing = mail_queue()
        .outgoing(id("n-1"), &note("a"))
        .unwrap()
        .after(Duration::from_secs(5));
    let statement = queue(&sql).statement(&mail(), &outgoing);
    now(queue(&sql).send(&mail(), vec![outgoing])).unwrap();
    assert_eq!(sql.sent(), [vec![statement]]);
    sql.finish().unwrap();
}

#[test]
fn what_was_done_long_ago_is_let_go_of() {
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(FORGOTTEN, Answer::changed(3))]);
    let forgotten = now(queue(&sql).forget(&mail(), Duration::from_secs(400)));
    assert_eq!(forgotten, Ok(3));
    let params = vec!["mail".into(), Value::Integer(600_000)];
    assert_eq!(sql.sent(), [vec![Statement::change(FORGOTTEN, params)]]);
    sql.finish().unwrap();
}

#[test]
fn a_message_is_claimed_for_a_while_that_is_more_than_none() {
    let sql = ScriptedSql::new(Dialect::Sqlite);
    let refused = SqlQueue::new(&sql, clock(), Duration::from_micros(999)).unwrap_err();
    assert_eq!(refused, NoVisibility);
    assert_eq!(refused.kind(), "no_visibility");
    assert_eq!(
        refused.to_string(),
        "a message is claimed for at least a millisecond"
    );
    assert_eq!(
        lunarlight_said::Says::said(&refused).json(),
        r#"{"id":"queue.no_visibility","arguments":{}}"#
    );
    let least = SqlQueue::new(&sql, clock(), Duration::from_millis(1)).unwrap();
    assert_eq!(
        format!("{least:?}"),
        "SqlQueue { visibility: 1, remembered: 86400000, batch: 10, .. }"
    );
    sql.finish().unwrap();
}

const DUE: &str = "SELECT queue FROM lunarlight_queue WHERE queue >= ?1 AND queue < ?2 AND state = 'waiting' AND visible_at <= ?3 GROUP BY queue ORDER BY MIN(visible_at), queue LIMIT ?4";
const RESTED: &str = "UPDATE lunarlight_queue SET visible_at = ?2 WHERE queue = ?1 AND state = 'waiting' AND visible_at < ?2";

#[test]
fn the_queues_with_a_message_due_are_asked_for_by_how_their_names_begin() {
    let rows = Answer::rows(vec![vec!["to-b".into()], vec!["to-a".into()]]);
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(DUE, rows)]);
    let due = now(queue(&sql).due("to-", 7)).unwrap();
    let due: Vec<&str> = due.iter().map(QueueName::as_str).collect();
    assert_eq!(due, ["to-b", "to-a"]);
    let params = vec![
        "to-".into(),
        "to-~".into(),
        Value::Integer(1_000_000),
        Value::Integer(7),
    ];
    assert_eq!(sql.sent(), [vec![Statement::query(DUE, params)]]);
    sql.finish().unwrap();
}

#[test]
fn a_name_no_queue_has_is_passed_over() {
    let names = [Value::from("No Name"), Value::Null, Value::from("to-a")];
    let rows = Answer::rows(names.into_iter().map(|name| vec![name]).collect());
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(DUE, rows)]);
    let due = now(queue(&sql).due("to-", 3));
    assert_eq!(due, Ok(vec![QueueName::new("to-a").unwrap()]));
    sql.finish().unwrap();
}

#[test]
fn a_queue_rests_until_its_wait_is_over() {
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(RESTED, Answer::changed(3))]);
    let rested = now(queue(&sql).rest(&mail(), Duration::from_secs(5)));
    assert_eq!(rested, Ok(3));
    let params = vec!["mail".into(), Value::Integer(1_005_000)];
    assert_eq!(sql.sent(), [vec![Statement::change(RESTED, params)]]);
    sql.finish().unwrap();
}
