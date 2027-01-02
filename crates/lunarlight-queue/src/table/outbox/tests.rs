//! The statements the outbox sends, the values it binds and what it makes
//! of each answer, through a database that answers what each test
//! scripted. That a real database keeps what they say, and the order it
//! relays in, is `tests/outbox.rs`'s to prove, over SQLite.

use lunarlight_testkit::{ScriptedSql, StoppedClock};

use super::*;
use crate::testing::{Kept, event, id, mail, mail_queue, note, now};
use crate::tries::Aside;

const CLAIM: &str = "UPDATE lunarlight_outbox SET attempts = CASE WHEN attempts < 9007199254740991 THEN attempts + 1 ELSE attempts END, claims = CASE WHEN claims < 9007199254740991 THEN claims + 1 ELSE claims END, due_at = ?2 WHERE aside IS NULL AND due_at <= ?1 AND place IN (SELECT one.place FROM lunarlight_outbox AS one WHERE one.aside IS NULL AND one.due_at <= ?1 AND NOT EXISTS (SELECT 1 FROM lunarlight_outbox AS earlier WHERE earlier.queue = one.queue AND earlier.about = one.about AND earlier.aside IS NULL AND earlier.place < one.place) ORDER BY one.due_at, one.place LIMIT ?3) RETURNING place, queue, id, body, attempts, claims";
const SENT: &str = "DELETE FROM lunarlight_outbox WHERE place = ?1 AND claims = ?2 AND attempts = ?3 AND aside IS NULL";
const AGAIN: &str = "UPDATE lunarlight_outbox SET due_at = ?4 WHERE place = ?1 AND claims = ?2 AND attempts = ?3 AND aside IS NULL";
const ASIDE: &str = "UPDATE lunarlight_outbox SET aside = ?4, reason = ?5 WHERE place = ?1 AND claims = ?2 AND attempts = ?3 AND aside IS NULL";
const PUT_BY: &str = "UPDATE lunarlight_outbox SET aside = ?2, reason = ?3 WHERE place = ?1 AND due_at = ?4 AND aside IS NULL";
const LISTED: &str = "SELECT id, body, attempts, aside, reason FROM lunarlight_outbox WHERE queue = ?1 AND aside IS NOT NULL ORDER BY place LIMIT ?2";
const REVIVED: &str = "UPDATE lunarlight_outbox SET attempts = 0, due_at = ?3, aside = NULL, reason = NULL WHERE queue = ?1 AND id = ?2 AND aside IS NOT NULL";
const DISCARDED: &str =
    "DELETE FROM lunarlight_outbox WHERE queue = ?1 AND id = ?2 AND aside IS NOT NULL";

/// The outbox over `sql`, a thousand seconds past the epoch, each message
/// claimed for a minute.
fn outbox(sql: &ScriptedSql) -> Outbox<&ScriptedSql, StoppedClock> {
    let clock = StoppedClock::default();
    clock.advance(Duration::from_secs(1_000));
    Outbox::new(sql, clock, Duration::from_mins(1)).unwrap()
}

const HI: &str = r#"{"text":"hi","count":1}"#;

/// The row of the note `id` for the queue `queue`, at `place` on its try
/// `attempts`, claimed by the claim numbered forty more.
fn row(place: i64, queue: &str, id: &str, attempts: i64) -> Vec<Value> {
    vec![
        place.into(),
        queue.into(),
        id.into(),
        event(id, HI).into(),
        attempts.into(),
        attempts.saturating_add(40).into(),
    ]
}

#[test]
fn each_database_keeps_the_same_columns_and_numbers_the_rows_its_own_way() {
    let postgres = table(Dialect::Postgres);
    let numbered = postgres.replace(
        "BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY",
        "INTEGER PRIMARY KEY AUTOINCREMENT",
    );
    assert_ne!(numbered, postgres);
    assert_eq!(numbered, table(Dialect::Sqlite));
}

#[test]
fn a_message_is_written_with_what_it_is_about_and_due_after_its_delay() {
    let (sql, postgres) = [Dialect::Sqlite, Dialect::Postgres]
        .map(ScriptedSql::new)
        .into();
    let message = mail_queue().outgoing(id("n-1"), &note("hi")).unwrap();
    let message = message.after(Duration::from_secs(5));
    let params = vec![
        "mail".into(),
        "order-7".into(),
        "n-1".into(),
        event("n-1", HI).into(),
        Value::Integer(1_005_000),
    ];
    assert_eq!(
        outbox(&sql).statement(&mail(), "order-7", &message),
        Statement::change(WRITTEN, params.clone())
    );
    // The two texts are for `tests/outbox.rs` and a Postgres server to
    // prove; that each database has its own is told here.
    assert_eq!(
        outbox(&postgres).statement(&mail(), "order-7", &message),
        Statement::change(WRITTEN_IN_TURN, params)
    );
    sql.finish().unwrap();
    postgres.finish().unwrap();
}

#[test]
fn a_message_its_queue_took_is_let_go_of() {
    let rows = vec![row(2, "mail", "n-2", 3), row(1, "mail", "n-1", 1)];
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(CLAIM, Answer::rows(rows))])
        .answering([(SENT, Answer::changed(1))])
        .answering([(SENT, Answer::changed(0))]);
    let sender = Kept::default();
    let relayed = now(outbox(&sql).batch(5).relay(&sender)).unwrap();
    assert_eq!(
        relayed,
        Relayed {
            sent: 1,
            lost: 1,
            more: true,
            ..Relayed::default()
        }
    );
    let queue = mail_queue();
    let outgoing = |text| (mail(), queue.outgoing(id(text), &note("hi")).unwrap());
    assert_eq!(sender.sent(), [outgoing("n-1"), outgoing("n-2")]);
    let claim = [1_000_000, 1_060_000, 5].map(Value::Integer).to_vec();
    let settled = |place: i64, claim: i64, attempt: i64| {
        let params = [place, claim, attempt].map(Value::Integer).to_vec();
        vec![Statement::change(SENT, params)]
    };
    assert_eq!(
        sql.sent(),
        [
            vec![Statement::query(CLAIM, claim)],
            settled(1, 41, 1),
            settled(2, 43, 3)
        ]
    );
    sql.finish().unwrap();
}

#[test]
fn postgres_passes_over_what_another_relay_is_claiming() {
    let claim = CLAIM
        .replace('?', "$")
        .replace("LIMIT $3)", "LIMIT $3 FOR UPDATE SKIP LOCKED)");
    let sql =
        ScriptedSql::new(Dialect::Postgres).answering([(claim.as_str(), Answer::rows(Vec::new()))]);
    let relayed = now(outbox(&sql).relay(&Kept::default()));
    assert_eq!(relayed, Ok(Relayed::default()));
    sql.finish().unwrap();
}

#[test]
fn a_queue_that_is_away_is_asked_once_and_its_messages_wait_longer_each_time() {
    let rows = vec![
        row(1, "mail", "a", 1),
        row(2, "mail", "b", 3),
        row(3, "pages", "c", 1),
    ];
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(CLAIM, Answer::rows(rows))])
        .answering([(AGAIN, Answer::changed(1))])
        .answering([(AGAIN, Answer::changed(1))])
        .answering([(SENT, Answer::changed(1))]);
    let sender = Kept::failing([SenderError::unavailable("no answer")]);
    let relayed = now(outbox(&sql).relay(&sender)).unwrap();
    assert_eq!(
        relayed,
        Relayed {
            sent: 1,
            again: 2,
            more: true,
            ..Relayed::default()
        }
    );
    let to: Vec<QueueName> = sender.sent().into_iter().map(|(queue, _)| queue).collect();
    assert_eq!(to, [QueueName::new("pages").unwrap()]);
    let dues: Vec<Value> = sql.sent()[1..3]
        .iter()
        .map(|sent| sent[0].params[3].clone())
        .collect();
    assert_eq!(dues, [1_005_000, 1_020_000].map(Value::Integer));
    sql.finish().unwrap();
}

#[test]
fn a_message_its_queue_refused_is_set_aside_with_its_words() {
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(CLAIM, Answer::rows(vec![row(1, "mail", "a", 2)]))])
        .answering([(ASIDE, Answer::changed(1))]);
    let sender = Kept::failing([SenderError::refused("it is too\0large")]);
    let relayed = now(outbox(&sql).relay(&sender)).unwrap();
    assert_eq!(
        relayed,
        Relayed {
            aside: 1,
            ..Relayed::default()
        }
    );
    let params = vec![
        Value::Integer(1),
        Value::Integer(42),
        Value::Integer(2),
        "refused".into(),
        "it is too\u{fffd}large".into(),
    ];
    assert_eq!(sql.sent()[1], [Statement::change(ASIDE, params)]);
    sql.finish().unwrap();
}

#[test]
fn a_body_that_is_no_event_is_set_aside_and_reaches_no_queue() {
    let mut bare = row(1, "mail", "a", 1);
    bare[3] = "{}".into();
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(CLAIM, Answer::rows(vec![bare]))])
        .answering([(ASIDE, Answer::changed(1))]);
    let sender = Kept::default();
    assert_eq!(now(outbox(&sql).relay(&sender)).unwrap().aside, 1);
    assert_eq!(sender.sent(), Vec::<(QueueName, Outgoing)>::new());
    sql.finish().unwrap();
}

#[test]
fn a_run_goes_on_while_more_may_be_due_and_no_longer_than_its_passes() {
    let claimed = |place| {
        [(
            CLAIM,
            Answer::rows(vec![row(place, "mail", &place.to_string(), 1)]),
        )]
    };
    let taken = || [(SENT, Answer::changed(1))];
    let sent = |count, more| Relayed {
        sent: count,
        more,
        ..Relayed::default()
    };
    let sender = Kept::default();

    // It ends as nothing is due.
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering(claimed(1))
        .answering(taken())
        .answering(claimed(2))
        .answering(taken())
        .answering([(CLAIM, Answer::rows(Vec::new()))]);
    assert_eq!(now(outbox(&sql).run(&sender, 9)), Ok(sent(2, false)));
    sql.finish().unwrap();

    // It ends after its passes, and after one where it is given none.
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering(claimed(1))
        .answering(taken())
        .answering(claimed(2))
        .answering(taken());
    assert_eq!(now(outbox(&sql).run(&sender, 2)), Ok(sent(2, true)));
    sql.finish().unwrap();
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering(claimed(1))
        .answering(taken());
    assert_eq!(now(outbox(&sql).run(&sender, 0)), Ok(sent(1, true)));
    sql.finish().unwrap();
}

#[test]
fn a_run_counts_every_pass_and_a_whole_batch_leaves_more() {
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(CLAIM, Answer::rows(vec![row(1, "mail", "a", 1)]))])
        .answering([(AGAIN, Answer::changed(1))])
        .answering([(CLAIM, Answer::rows(vec![row(2, "mail", "b", 1)]))])
        .answering([(ASIDE, Answer::changed(1))])
        .answering([(CLAIM, Answer::rows(vec![row(3, "mail", "c", 1)]))])
        .answering([(SENT, Answer::changed(0))]);
    let sender = Kept::failing([
        SenderError::unavailable("no answer"),
        SenderError::refused("too large"),
    ]);
    let relayed = now(outbox(&sql).batch(1).run(&sender, 3));
    assert_eq!(
        relayed,
        Ok(Relayed {
            sent: 0,
            again: 1,
            aside: 1,
            lost: 1,
            more: true
        })
    );
    sql.finish().unwrap();
}

#[test]
fn a_row_the_outbox_did_not_write_is_set_aside_and_holds_up_no_other() {
    let odd = vec![
        row(1, "Mail", "a", 1),
        row(2, "mail", "a b", 1),
        row(3, "mail", "a", -1),
        vec![Value::Integer(4), "mail".into()],
    ];
    for failed in [false, true] {
        let mut rows = odd.clone();
        rows.insert(1, row(5, "mail", "b", 1));
        let sql = ScriptedSql::new(Dialect::Sqlite).answering([(CLAIM, Answer::rows(rows))]);
        let texts = [PUT_BY; 4];
        let sql = if failed {
            sql.failing(texts, StoreError::unavailable("no answer"))
        } else {
            sql.answering(texts.map(|text| (text, Answer::changed(1))))
        };
        let sql = sql.answering([(SENT, Answer::changed(1))]);
        let sender = Kept::default();
        let relayed = now(outbox(&sql).relay(&sender)).unwrap();
        assert_eq!((relayed.sent, relayed.aside), (1, 0));
        assert_eq!(sender.sent().len(), 1);
        let put_by = |place: i64| {
            let params = vec![
                Value::Integer(place),
                "unreadable".into(),
                UNREADABLE.into(),
                Value::Integer(1_060_000),
            ];
            Statement::change(PUT_BY, params)
        };
        assert_eq!(sql.sent()[1], [1, 2, 3, 4].map(put_by));
        sql.finish().unwrap();
    }
}

#[test]
fn what_a_queue_refused_is_listed_sent_again_and_let_go_of() {
    let letter = vec![
        "a".into(),
        "{}".into(),
        Value::Integer(2),
        "refused".into(),
        "too large".into(),
    ];
    let sql = ScriptedSql::new(Dialect::Sqlite)
        .answering([(LISTED, Answer::rows(vec![letter]))])
        .answering([(REVIVED, Answer::changed(1))])
        .answering([(REVIVED, Answer::changed(0))])
        .answering([(DISCARDED, Answer::changed(1))])
        .answering([(DISCARDED, Answer::changed(0))]);
    let outbox = outbox(&sql);
    let aside = Aside::new(AsideKind::Refused, "too large");
    let body = Some("{}".to_owned());
    assert_eq!(
        now(outbox.aside(&mail(), 3)),
        Ok(vec![DeadLetter::new(mail(), id("a"), body, 2, aside)])
    );
    assert_eq!(now(outbox.revive(&mail(), &id("a"))), Ok(true));
    assert_eq!(now(outbox.revive(&mail(), &id("a"))), Ok(false));
    assert_eq!(now(outbox.discard(&mail(), &id("a"))), Ok(true));
    assert_eq!(now(outbox.discard(&mail(), &id("a"))), Ok(false));
    let sent = sql.sent();
    let named = || vec!["mail".into(), "a".into()];
    assert_eq!(
        sent[0],
        [Statement::query(
            LISTED,
            vec!["mail".into(), Value::Integer(3)]
        )]
    );
    let revived = [named(), vec![Value::Integer(1_000_000)]].concat();
    assert_eq!(sent[1], [Statement::change(REVIVED, revived)]);
    assert_eq!(sent[3], [Statement::change(DISCARDED, named())]);
    sql.finish().unwrap();
}

#[test]
fn every_message_a_queue_refused_is_sent_again_at_once() {
    let all = "UPDATE lunarlight_outbox SET attempts = 0, due_at = ?2, aside = NULL, reason = NULL WHERE queue = ?1 AND aside IS NOT NULL";
    let sql = ScriptedSql::new(Dialect::Sqlite).answering([(all, Answer::changed(3))]);
    assert_eq!(now(outbox(&sql).revive_all(&mail())), Ok(3));
    let params = vec!["mail".into(), Value::Integer(1_000_000)];
    assert_eq!(sql.sent(), [[Statement::change(all, params)]]);
    sql.finish().unwrap();
}

#[test]
fn an_outbox_shows_how_it_claims_and_claims_for_more_than_no_time() {
    let sql = ScriptedSql::new(Dialect::Sqlite);
    assert_eq!(
        format!("{:?}", outbox(&sql)),
        "Outbox { visibility: 60000, batch: 10, .. }"
    );
    let refused = Outbox::new(&sql, StoppedClock::default(), Duration::ZERO);
    assert_eq!(refused.unwrap_err(), NoVisibility);
    sql.finish().unwrap();
}
