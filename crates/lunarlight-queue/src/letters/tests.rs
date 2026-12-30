use std::time::Duration;

use lunarlight_store::{Answer, Dialect, Value};
use lunarlight_testkit::{ScriptedSql, StoppedClock};

use super::*;
use crate::table::SqlQueue;
use crate::testing::{id, mail, now};
use crate::tries::{Aside, AsideKind};

/// The first three words of each statement `sql` was sent, in turn.
fn asked(sql: &ScriptedSql) -> Vec<String> {
    sql.sent()
        .iter()
        .map(|sent| {
            let words: Vec<&str> = sent[0].sql.split(' ').take(3).collect();
            words.join(" ")
        })
        .collect()
}

/// A shelf over `table` is asked for each thing once, and answers what the
/// table's own method would.
fn asks_each(shelf: &Shelf) {
    let aside = Aside::new(AsideKind::Refused, "gone");
    let letter = DeadLetter::new(mail(), id("a"), Some("{}".to_owned()), 1, aside);
    assert_eq!(now(shelf.read(&mail(), 3)), Ok(vec![letter]));
    assert_eq!(now(shelf.revive(&mail(), &id("a"))), Ok(true));
    assert_eq!(now(shelf.revive_all(&mail())), Ok(4));
    assert_eq!(now(shelf.discard(&mail(), &id("a"))), Ok(true));
}

/// A database that answers a shelf's four statements, whichever table they
/// are of: `texts` are the statements in turn.
fn answering(texts: [&str; 4]) -> Arc<ScriptedSql> {
    let row = vec![
        "a".into(),
        "{}".into(),
        Value::Integer(1),
        "refused".into(),
        "gone".into(),
    ];
    let [listed, revived, all, discarded] = texts;
    Arc::new(
        ScriptedSql::new(Dialect::Sqlite)
            .answering([(listed, Answer::rows(vec![row]))])
            .answering([(revived, Answer::changed(1))])
            .answering([(all, Answer::changed(4))])
            .answering([(discarded, Answer::changed(1))]),
    )
}

#[test]
fn each_table_is_a_shelf_of_its_own_and_is_asked_through_it() {
    let of_queue = answering([
        "SELECT id, body, attempts, aside, reason FROM lunarlight_queue WHERE queue = ?1 AND state = 'aside' ORDER BY settled_at, id LIMIT ?2",
        "UPDATE lunarlight_queue SET state = 'waiting', attempts = 0, visible_at = ?3, settled_at = NULL, aside = NULL, reason = NULL WHERE queue = ?1 AND id = ?2 AND state = 'aside'",
        "UPDATE lunarlight_queue SET state = 'waiting', attempts = 0, visible_at = ?2, settled_at = NULL, aside = NULL, reason = NULL WHERE queue = ?1 AND state = 'aside'",
        "DELETE FROM lunarlight_queue WHERE queue = ?1 AND id = ?2 AND state = 'aside'",
    ]);
    let of_outbox = answering([
        "SELECT id, body, attempts, aside, reason FROM lunarlight_outbox WHERE queue = ?1 AND aside IS NOT NULL ORDER BY place LIMIT ?2",
        "UPDATE lunarlight_outbox SET attempts = 0, due_at = ?3, aside = NULL, reason = NULL WHERE queue = ?1 AND id = ?2 AND aside IS NOT NULL",
        "UPDATE lunarlight_outbox SET attempts = 0, due_at = ?2, aside = NULL, reason = NULL WHERE queue = ?1 AND aside IS NOT NULL",
        "DELETE FROM lunarlight_outbox WHERE queue = ?1 AND id = ?2 AND aside IS NOT NULL",
    ]);
    let minute = Duration::from_mins(1);
    let table = SqlQueue::new(Arc::clone(&of_queue), StoppedClock::default(), minute).unwrap();
    let outbox = Outbox::new(Arc::clone(&of_outbox), StoppedClock::default(), minute).unwrap();
    let letters = Letters::new()
        .queue(Arc::new(table), [mail()])
        .outbox(Arc::new(outbox), Vec::new());
    let [first, second] = letters.shelves() else {
        panic!("not two shelves: {letters:?}");
    };
    assert_eq!((first.name(), second.name()), ("queue", "outbox"));
    assert_eq!(first.queues(), [mail()]);
    assert_eq!(second.queues(), [] as [QueueName; 0]);
    asks_each(first);
    asks_each(second);
    let verbs = |table: &str| {
        [
            "SELECT id, body,".to_owned(),
            format!("UPDATE {table} SET"),
            format!("UPDATE {table} SET"),
            format!("DELETE FROM {table}"),
        ]
    };
    assert_eq!(asked(&of_queue), verbs("lunarlight_queue"));
    assert_eq!(asked(&of_outbox), verbs("lunarlight_outbox"));
    of_queue.finish().unwrap();
    of_outbox.finish().unwrap();
}

#[test]
fn a_table_given_twice_is_the_one_given_last() {
    let sql = Arc::new(ScriptedSql::new(Dialect::Sqlite));
    let minute = Duration::from_mins(1);
    let table = || {
        let table = SqlQueue::new(Arc::clone(&sql), StoppedClock::default(), minute);
        Arc::new(table.unwrap())
    };
    let pages = QueueName::new("pages").unwrap();
    let letters = Letters::new()
        .queue(table(), [mail()])
        .queue(table(), [pages.clone()]);
    assert_eq!(letters.shelves().len(), 1);
    assert_eq!(letters.shelves()[0].queues(), [pages]);
    let shown = format!("{letters:?}");
    assert_eq!(
        shown,
        r#"Letters { shelves: [Shelf { name: "queue", queues: [QueueName("pages")], .. }] }"#
    );
    sql.finish().unwrap();
}
