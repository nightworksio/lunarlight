//! A queue kept in one table of a SQL database.
//!
//! A native process and a Spin component have a database and no queue of
//! their own, so their queue is a table: `lunarlight_queue`, a row for each
//! message of every queue, by the queue's name and the message's id, whose
//! body is the event the message was sent as. The names are values bound to
//! each statement, never part of one.
//!
//! A consumer claims a message for a while, the visibility: the claim
//! counts a try and moves the time the message is due to the end of that
//! while, in one statement whose `WHERE` holds it to a message that is
//! due. So of the consumers that ask at once, one claims each message, and
//! a message whose consumer stopped half way is due again once the while
//! is over, and is claimed again with its try counted. Each consumer judges
//! the while by its own clock, so it is chosen well beyond a handler's
//! longest run and the difference between the clocks.
//!
//! Each claim of a message has a number, one more than the claim before it.
//! What a consumer does with a message it claimed is written only where that
//! number is still the row's, so a consumer whose while ran out and whose
//! message another claimed changes nothing. The count of tries does not name
//! a claim: a message set aside and taken up again counts from none, so its
//! first try would be taken for the first of long before. The number never
//! starts over. A row's numbers begin at the instant it was sent, so those
//! of a message let go of and sent again are not its earlier ones either.
//!
//! What a consumer did is held to the count of tries beside the number. A
//! consumer of a program without the number is stopped before this one
//! starts, and one that was not counts a try alone: a message it claimed
//! since is not this one's to write on.
//!
//! A message is claimed once it is due, those due first first, and those
//! due together in the order they were sent; a message tried again is due
//! once its wait is over, behind those already due. Two consumers each
//! claim a batch of their own and handle them at once, so no order holds
//! between the batches: the table is a queue in the order it can keep, and
//! not first in, first out.
//!
//! A message whose work is done keeps its row, without its message, so
//! that the same id sent again is not taken for a new message, until it
//! is let go of. Each message that is done lets go of the two oldest that
//! were done longer ago than the queue remembers, in the transaction that
//! says so, so the table keeps no more of them than are done in that while,
//! and an older table empties as it is used. A message set aside keeps its row with its message and
//! its reason, until it is taken up again or let go of.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_store::{
    Answer, Dialect, EXACT_INTEGER, MigrateError, Migration, Sql, Statement, StoreError, Value,
    migrate,
};

use crate::backlog::{Backlog, Claim, Polled};
use crate::claims::Claims;
use crate::consumer::Delivery;
use crate::message::DeadLetter;
use crate::messages;
use crate::name::{MessageId, QueueName};
use crate::queues::Queues;
use crate::sender::{Outgoing, Sender, SenderError};
use crate::tries::{Aside, AsideKind, Verdict};

/// The name of the list the table's layout is migrated by.
const HISTORY: &str = "lunarlight-queue";

/// The statement that makes the table in `dialect`. Postgres orders the
/// ids byte by byte only where their columns say so, as SQLite does.
const fn table(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Sqlite => {
            "CREATE TABLE lunarlight_queue (queue TEXT NOT NULL, id TEXT NOT NULL, body TEXT NOT NULL, state TEXT NOT NULL, attempts BIGINT NOT NULL, sent_at BIGINT NOT NULL, visible_at BIGINT NOT NULL, settled_at BIGINT, aside TEXT, reason TEXT, PRIMARY KEY (queue, id))"
        }
        Dialect::Postgres => {
            "CREATE TABLE lunarlight_queue (queue TEXT COLLATE \"C\" NOT NULL, id TEXT COLLATE \"C\" NOT NULL, body TEXT NOT NULL, state TEXT NOT NULL, attempts BIGINT NOT NULL, sent_at BIGINT NOT NULL, visible_at BIGINT NOT NULL, settled_at BIGINT, aside TEXT, reason TEXT, PRIMARY KEY (queue, id))"
        }
    }
}

/// The index a claim finds the messages that are due by.
const INDEX: &str =
    "CREATE INDEX lunarlight_queue_due ON lunarlight_queue (queue, state, visible_at)";

/// The statement that adds the number of each row's latest claim, 0 for one
/// written before there was a number: its next claim is its first.
const CLAIMS: &str = "ALTER TABLE lunarlight_queue ADD COLUMN claims BIGINT NOT NULL DEFAULT 0";

/// What a claim adds to the query that picks its messages in `dialect`:
/// in Postgres, a message another consumer is claiming is passed over
/// rather than waited for, so two consumers claim two batches at once.
/// SQLite runs one transaction that writes at a time, and has no such
/// words.
const fn passing_over(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Sqlite => "",
        Dialect::Postgres => " FOR UPDATE SKIP LOCKED",
    }
}

/// How many rows of messages done long ago a message that is done lets go of:
/// more than the one it leaves, so that what is over grows less.
const LET_GO: u32 = 2;

/// `duration` in whole milliseconds, held to the largest integer every
/// host carries exactly.
pub(crate) fn millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).map_or(EXACT_INTEGER, |millis| millis.min(EXACT_INTEGER))
}

/// The instant `by` after `now`, held to the largest integer every host
/// carries exactly.
pub(crate) fn later(now: i64, by: i64) -> i64 {
    now.saturating_add(by).min(EXACT_INTEGER)
}

/// What a claim counts `column` up to: one more, held to the largest integer
/// every host carries exactly. A database fails the whole statement over a sum
/// it has no room for, so one row no queue wrote would stop every claim.
fn counted(column: &str) -> String {
    format!("{column} = CASE WHEN {column} < {EXACT_INTEGER} THEN {column} + 1 ELSE {column} END")
}

/// Why what is kept under a message's id, and is no message, is listed as one
/// set aside.
pub(crate) const UNREADABLE: &str = "the value kept under this id is no message this queue wrote";

/// How many rows the statement `text`, with `params` bound to it, changed.
async fn changed<S: Sql>(sql: &S, text: String, params: Vec<Value>) -> Result<u64, StoreError> {
    let statement = Statement::change(text, params);
    let answers = sql.transaction(vec![statement]).await?;
    Ok(Answer::first(answers).changed)
}

/// The letters `listed` selects, each an id, a body, a count of tries, a kind
/// of aside and a reason, its parameters `queue` and `most`.
///
/// A row that is none of this crate's is listed as
/// [`AsideKind::Unreadable`], with its body where it has one, so that it
/// hides none of the others and is let go of by its id. One whose id is no
/// message's cannot be named to let go of it, and is passed over.
async fn letters<S: Sql>(
    sql: &S,
    queue: &QueueName,
    listed: String,
    most: u32,
) -> Result<Vec<DeadLetter>, StoreError> {
    let params = vec![queue.as_str().into(), Value::Integer(i64::from(most))];
    let statement = Statement::query(listed, params);
    let answers = sql.transaction(vec![statement]).await?;
    let rows = Answer::first(answers).rows;
    Ok(rows.iter().filter_map(|row| letter(queue, row)).collect())
}

/// The letter `row` is, where its id is a message's.
fn letter(queue: &QueueName, row: &[Value]) -> Option<DeadLetter> {
    let [Value::Text(id), body, attempts, kind, reason] = row else {
        return None;
    };
    let id = MessageId::new(id).ok()?;
    let body = match body {
        Value::Text(body) => Some(body.clone()),
        _ => None,
    };
    let attempts = count(attempts);
    let aside = match (kind, reason) {
        (Value::Text(kind), Value::Text(reason)) => {
            AsideKind::named(kind).map(|kind| Aside::new(kind, reason))
        }
        _ => None,
    };
    let told = attempts.zip(aside).filter(|_| body.is_some());
    let (attempts, aside) =
        told.unwrap_or_else(|| (0, Aside::new(AsideKind::Unreadable, UNREADABLE)));
    Some(DeadLetter::new(queue.clone(), id, body, attempts, aside))
}

/// The number of a try `value` holds, where it is one.
fn count(value: &Value) -> Option<u32> {
    match value {
        Value::Integer(count) => u32::try_from(*count).ok(),
        _ => None,
    }
}

/// The delivery a claim answered as `row`, and the instant its message was
/// sent, where it is a message this crate wrote.
fn delivered(row: &[Value]) -> Option<(i64, Delivery)> {
    let [
        Value::Text(id),
        Value::Text(body),
        attempts,
        Value::Integer(sent_at),
        Value::Integer(claim),
    ] = row
    else {
        return None;
    };
    let delivery = Delivery::new(MessageId::new(id).ok()?, body.clone(), count(attempts)?);
    Some((*sent_at, delivery.claimed(*claim)))
}

/// Each of `rows` as `read` reads it, and the first column of each it does
/// not read, which tells one row from another.
fn told_apart<T>(
    rows: &[Vec<Value>],
    read: impl Fn(&[Value]) -> Option<T>,
) -> (Vec<T>, Vec<Value>) {
    let (mut told, mut other) = (Vec::new(), Vec::new());
    for row in rows {
        match read(row) {
            Some(one) => told.push(one),
            None => other.extend(row.first().cloned()),
        }
    }
    (told, other)
}

/// A queue kept in the table `lunarlight_queue` of a SQL database, its
/// time read through a [`Clock`]: what sends to it, claims its messages,
/// and settles each as its consumer's verdict says.
pub struct SqlQueue<S, C> {
    sql: S,
    clock: C,
    visibility: i64,
    remembered: i64,
    batch: u32,
}

/// Neither the database nor the clock is shown.
impl<S, C> fmt::Debug for SqlQueue<S, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqlQueue")
            .field("visibility", &self.visibility)
            .field("remembered", &self.remembered)
            .field("batch", &self.batch)
            .finish_non_exhaustive()
    }
}

/// Why a queue in a table cannot be made: a message claimed for no time
/// would be due again at once, for every consumer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoVisibility;

impl NoVisibility {
    /// The word for this refusal, `no_visibility`, the one a caller
    /// matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_visibility"
    }
}

lunarlight_said::says!(NoVisibility => messages::no_visibility());

impl std::error::Error for NoVisibility {}

impl<S: Sql, C: Clock> SqlQueue<S, C> {
    /// The queue in the table `lunarlight_queue` of `sql`, its time read
    /// from `clock`, each message claimed for `visibility` and ten in each
    /// batch. The id of one that is done is remembered for a day, so that one
    /// sent again is known: see [`remembering`](Self::remembering). Nothing is
    /// asked of the database until the queue is used;
    /// [`lay_out`](Self::lay_out) makes the table.
    ///
    /// # Errors
    ///
    /// [`NoVisibility`] where `visibility` is less than a millisecond.
    pub fn new(sql: S, clock: C, visibility: Duration) -> Result<Self, NoVisibility> {
        let visibility = millis(visibility);
        if visibility < 1 {
            return Err(NoVisibility);
        }
        Ok(Self {
            sql,
            clock,
            visibility,
            remembered: millis(Claims::new().remembered),
            batch: Claims::new().batch,
        })
    }

    /// The same, claiming at most `most` messages of a queue at a time,
    /// and at least one.
    #[must_use]
    pub fn batch(mut self, most: u32) -> Self {
        self.batch = most.max(1);
        self
    }

    /// The same, remembering the id of a message that is done for `wanted`: one
    /// sent again under it in that while is not kept, and one sent after it may
    /// be a new message.
    ///
    /// The queue lets go of older ones itself, some with each message that is
    /// done. [`forget`](Self::forget) lets go of all of them at once. With
    /// [`Duration::MAX`] they are kept until it is called.
    #[must_use]
    pub fn remembering(mut self, wanted: Duration) -> Self {
        self.remembered = millis(wanted);
        self
    }

    /// Makes the table `lunarlight_queue` where it is not made, through
    /// the store's [`migrate`], under the history `lunarlight-queue`, and
    /// answers how many of its migrations this call ran. Any number of
    /// programs may call it at once, as any number may migrate.
    ///
    /// # Errors
    ///
    /// As [`migrate`] says.
    pub async fn lay_out(&self) -> Result<usize, MigrateError> {
        let layout = [
            Migration::new("a queue's table", [table(self.sql.dialect()), INDEX]),
            Migration::new("a number for each claim", [CLAIMS]),
        ];
        migrate(&self.sql, HISTORY, &layout).await
    }

    /// How a statement names its parameter at `place`.
    fn at(&self, place: usize) -> String {
        self.sql.dialect().at(place)
    }

    /// Now, in milliseconds since the Unix epoch.
    fn now(&self) -> i64 {
        self.clock.now().as_millisecond()
    }

    /// Claims the messages of `queue` that are due, the batch's worth at
    /// most, the first due first, each for the visibility and with its try
    /// counted, and hands them over in the order they were sent.
    ///
    /// A delivery past its queue's last try is claimed as any other, and
    /// set aside by its consumer, as
    /// [`AsideKind::Lapsed`](crate::AsideKind::Lapsed) says.
    ///
    /// A row this crate did not write, or cannot read, holds up no other: it
    /// is set aside as [`AsideKind::Unreadable`] and those claimed beside it
    /// are handed over.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn claim(&self, queue: &QueueName) -> Result<Vec<Delivery>, StoreError> {
        let dialect = self.sql.dialect();
        let (name, now, until, most) = (self.at(1), self.at(2), self.at(3), self.at(4));
        let claimed = format!(
            "UPDATE lunarlight_queue SET {}, {}, visible_at = {until} WHERE queue = {name} AND state = 'waiting' AND visible_at <= {now} AND id IN (SELECT id FROM lunarlight_queue WHERE queue = {name} AND state = 'waiting' AND visible_at <= {now} ORDER BY visible_at, sent_at, id LIMIT {most}{}) RETURNING id, body, attempts, sent_at, claims",
            counted("attempts"),
            counted("claims"),
            passing_over(dialect)
        );
        let at = self.now();
        let params = vec![
            queue.as_str().into(),
            Value::Integer(at),
            Value::Integer(later(at, self.visibility)),
            Value::Integer(i64::from(self.batch)),
        ];
        let answers = self
            .sql
            .transaction(vec![Statement::query(claimed, params)])
            .await?;
        // The transaction is one statement, so its rows are the claim's.
        let rows = Answer::first(answers).rows;
        let (mut claimed, other) = told_apart(&rows, delivered);
        if !other.is_empty() {
            let put_by = other.into_iter().map(|id| self.put_by(queue, id, at));
            // Where this fails, each is claimed again once its while is over,
            // and the others are handed over all the same.
            let _ = self.sql.transaction(put_by.collect()).await;
        }
        claimed.sort_by(|(one, first), (other, second)| {
            one.cmp(other).then_with(|| first.id().cmp(second.id()))
        });
        Ok(claimed.into_iter().map(|(_, delivery)| delivery).collect())
    }

    /// The statement that sets aside the row `id` of `queue`, claimed at `at`,
    /// that is no message this queue wrote. Its id is as the row holds it, which
    /// need be no message's.
    fn put_by(&self, queue: &QueueName, id: Value, at: i64) -> Statement {
        let put_by = format!(
            "UPDATE lunarlight_queue SET state = 'aside', settled_at = {}, aside = {}, reason = {} WHERE queue = {} AND id = {} AND visible_at = {} AND state = 'waiting'",
            self.at(3),
            self.at(4),
            self.at(5),
            self.at(1),
            self.at(2),
            self.at(6)
        );
        let params = vec![
            queue.as_str().into(),
            id,
            Value::Integer(at),
            AsideKind::Unreadable.name().into(),
            UNREADABLE.into(),
            Value::Integer(later(at, self.visibility)),
        ];
        Statement::change(put_by, params)
    }

    /// Writes `verdict` on `delivery`, a message of `queue` this queue
    /// claimed: lets it go, without its message, where it is done; makes
    /// it due after the wait where it is tried again; and sets it aside,
    /// with its message and its reason, where it is set aside. Answers
    /// whether the claim still held: `false` where another consumer
    /// claimed the message since, and then nothing is written.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn settle(
        &self,
        queue: &QueueName,
        delivery: &Delivery,
        verdict: &Verdict,
    ) -> Result<bool, StoreError> {
        self.settled(queue, &delivery.claim(), verdict).await
    }

    /// Writes `verdict` on the message of `queue` that `claim` claimed, as
    /// [`settle`](Self::settle) says.
    async fn settled(
        &self,
        queue: &QueueName,
        claim: &Claim,
        verdict: &Verdict,
    ) -> Result<bool, StoreError> {
        let claimed = format!(
            "queue = {} AND id = {} AND claims = {} AND attempts = {} AND state = 'waiting'",
            self.at(1),
            self.at(2),
            self.at(3),
            self.at(4)
        );
        let mut params = vec![
            queue.as_str().into(),
            claim.id().as_str().into(),
            Value::Integer(claim.number()),
            Value::Integer(i64::from(claim.attempt())),
        ];
        let now = self.now();
        let written = match verdict {
            Verdict::Done => {
                params.push(Value::Integer(now));
                format!(
                    "UPDATE lunarlight_queue SET state = 'done', body = '', settled_at = {} WHERE {claimed}",
                    self.at(5)
                )
            }
            Verdict::Again { after } => {
                params.push(Value::Integer(later(now, millis(*after))));
                format!(
                    "UPDATE lunarlight_queue SET visible_at = {} WHERE {claimed}",
                    self.at(5)
                )
            }
            Verdict::Aside(aside) => {
                params.push(Value::Integer(now));
                params.push(aside.kind().name().into());
                params.push(kept(aside.reason()));
                format!(
                    "UPDATE lunarlight_queue SET state = 'aside', settled_at = {}, aside = {}, reason = {} WHERE {claimed}",
                    self.at(5),
                    self.at(6),
                    self.at(7)
                )
            }
        };
        let mut statements = vec![Statement::change(written, params)];
        if matches!(verdict, Verdict::Done) {
            statements.extend(self.cleared(queue, now));
        }
        // The first is the verdict's, whatever was let go of beside it.
        let answers = self.sql.transaction(statements).await?;
        Ok(Answer::first(answers).changed > 0)
    }

    /// The statement that lets go of the oldest rows of `queue` whose work was
    /// done longer before `now` than is remembered, or none where nothing can
    /// have been.
    ///
    /// The index of what is due finds them: a row that is done keeps the end of
    /// its last claim, which is near the instant it was done at.
    fn cleared(&self, queue: &QueueName, now: i64) -> Option<Statement> {
        let before = now.saturating_sub(self.remembered);
        let (name, at) = (self.at(1), self.at(2));
        let cleared = format!(
            "DELETE FROM lunarlight_queue WHERE queue = {name} AND id IN (SELECT id FROM lunarlight_queue WHERE queue = {name} AND state = 'done' AND visible_at < {at} AND settled_at < {at} ORDER BY visible_at LIMIT {LET_GO}{})",
            passing_over(self.sql.dialect())
        );
        let params = vec![queue.as_str().into(), Value::Integer(before)];
        (before > 0).then(|| Statement::change(cleared, params))
    }

    /// The queues whose name begins with `start` that have a message due, at
    /// most `most` of them, the one whose message has been due longest
    /// first: for whoever keeps a queue for each of many things, as a
    /// webhook's sender does for each subscriber, and knows them by a word
    /// their names share. A name no queue has is passed over.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn due(&self, start: &str, most: u32) -> Result<Vec<QueueName>, StoreError> {
        // Every byte a queue's name may hold is below `~`.
        let listed = format!(
            "SELECT queue FROM lunarlight_queue WHERE queue >= {} AND queue < {} AND state = 'waiting' AND visible_at <= {} GROUP BY queue ORDER BY MIN(visible_at), queue LIMIT {}",
            self.at(1),
            self.at(2),
            self.at(3),
            self.at(4)
        );
        let params = vec![
            start.into(),
            format!("{start}~").into(),
            Value::Integer(self.now()),
            Value::Integer(i64::from(most)),
        ];
        let statement = Statement::query(listed, params);
        let answers = self.sql.transaction(vec![statement]).await?;
        let named = |row: &Vec<Value>| match row.as_slice() {
            [Value::Text(name)] => QueueName::new(name).ok(),
            _ => None,
        };
        let rows = Answer::first(answers).rows;
        Ok(rows.iter().filter_map(named).collect())
    }

    /// Holds back every message of `queue` that waits until `wait` from now
    /// at least, no try of it counted, and answers how many: for a queue
    /// whose messages all go to one place that is known to be down, so that
    /// each does not find it out by a try of its own.
    ///
    /// One a consumer has claimed is held back too where its claim runs out
    /// sooner, and what its consumer makes of it is written all the same.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn rest(&self, queue: &QueueName, wait: Duration) -> Result<u64, StoreError> {
        let (name, until) = (self.at(1), self.at(2));
        let rested = format!(
            "UPDATE lunarlight_queue SET visible_at = {until} WHERE queue = {name} AND state = 'waiting' AND visible_at < {until}"
        );
        let until = later(self.now(), millis(wait));
        let params = vec![queue.as_str().into(), Value::Integer(until)];
        changed(&self.sql, rested, params).await
    }

    /// Claims a batch of each queue of `queues`, in the order of their
    /// names, hands each message to its consumer, and writes what each
    /// came to: what a host runs from its timer or its cron trigger.
    ///
    /// The messages of a batch are handled one after the other. A host
    /// that handles more at once polls from as many tasks, each of which
    /// claims a batch of its own.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says. The messages
    /// claimed and not yet settled are due again once their visibility is
    /// over, their try counted.
    pub async fn poll(&self, queues: &Queues) -> Result<Polled, StoreError> {
        Backlog::poll(self, queues).await
    }

    /// The messages of `queue` that are set aside, at most `most` of them,
    /// the first set aside first, each with its body, its tries and its
    /// reason. A queue may have set aside more than a program holds, so no
    /// call reads them all: what is let go of or taken up again makes room
    /// for the next. A row this crate did not write is listed as
    /// [`AsideKind::Unreadable`], and passed over where its id is no message's.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn aside(&self, queue: &QueueName, most: u32) -> Result<Vec<DeadLetter>, StoreError> {
        let listed = format!(
            "SELECT id, body, attempts, aside, reason FROM lunarlight_queue WHERE queue = {} AND state = 'aside' ORDER BY settled_at, id LIMIT {}",
            self.at(1),
            self.at(2)
        );
        letters(&self.sql, queue, listed, most).await
    }

    /// Takes the message `id` of `queue` up again where it is set aside:
    /// due at once, its tries counted from none. Answers whether it was set
    /// aside.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn revive(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let revived = format!(
            "UPDATE lunarlight_queue SET state = 'waiting', attempts = 0, visible_at = {}, settled_at = NULL, aside = NULL, reason = NULL WHERE queue = {} AND id = {} AND state = 'aside'",
            self.at(3),
            self.at(1),
            self.at(2)
        );
        let params = vec![
            queue.as_str().into(),
            id.as_str().into(),
            Value::Integer(self.now()),
        ];
        Ok(changed(&self.sql, revived, params).await? > 0)
    }

    /// Takes up again every message of `queue` that is set aside, as
    /// [`revive`](Self::revive) does one, and answers how many. One set
    /// aside again meanwhile stays set aside.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn revive_all(&self, queue: &QueueName) -> Result<u64, StoreError> {
        let revived = format!(
            "UPDATE lunarlight_queue SET state = 'waiting', attempts = 0, visible_at = {}, settled_at = NULL, aside = NULL, reason = NULL WHERE queue = {} AND state = 'aside'",
            self.at(2),
            self.at(1)
        );
        let params = vec![queue.as_str().into(), Value::Integer(self.now())];
        changed(&self.sql, revived, params).await
    }

    /// Lets go of the message `id` of `queue` where it is set aside, its
    /// work undone. Answers whether it was set aside. A message sent again
    /// under its id is a new message.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn discard(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let discarded = format!(
            "DELETE FROM lunarlight_queue WHERE queue = {} AND id = {} AND state = 'aside'",
            self.at(1),
            self.at(2)
        );
        let params = vec![queue.as_str().into(), id.as_str().into()];
        Ok(changed(&self.sql, discarded, params).await? > 0)
    }

    /// The statement that sends `message` to `queue`: one of the
    /// transaction that saves the data it belongs to, so that both are kept
    /// or neither. It is what [`Sender::send`] runs by itself.
    #[must_use]
    pub fn statement(&self, queue: &QueueName, message: &Outgoing) -> Statement {
        let sent_at = self.at(4);
        let sent = format!(
            "INSERT INTO lunarlight_queue (queue, id, body, state, attempts, sent_at, visible_at, claims) VALUES ({}, {}, {}, 'waiting', 0, {sent_at}, {}, {sent_at}) ON CONFLICT (queue, id) DO NOTHING",
            self.at(1),
            self.at(2),
            self.at(3),
            self.at(5)
        );
        let now = self.now();
        let params = vec![
            queue.as_str().into(),
            message.id().as_str().into(),
            message.envelope().into(),
            Value::Integer(now),
            Value::Integer(later(now, millis(message.delay()))),
        ];
        Statement::change(sent, params)
    }

    /// Lets go of every message of `queue` whose work was done more than
    /// `older_than` ago, and answers how many. A message sent again under
    /// the id of one let go of is a new message.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn forget(&self, queue: &QueueName, older_than: Duration) -> Result<u64, StoreError> {
        let forgotten = format!(
            "DELETE FROM lunarlight_queue WHERE queue = {} AND state = 'done' AND settled_at < {}",
            self.at(1),
            self.at(2)
        );
        let before = self.now().saturating_sub(millis(older_than));
        let params = vec![queue.as_str().into(), Value::Integer(before)];
        changed(&self.sql, forgotten, params).await
    }
}

/// What each method of its own does, as a host that polls whatever backlog it is
/// handed asks it.
impl<S: Sql, C: Clock> Backlog for SqlQueue<S, C> {
    fn most(&self) -> u32 {
        self.batch
    }

    async fn claim(&self, queue: &QueueName) -> Result<Vec<Delivery>, StoreError> {
        Self::claim(self, queue).await
    }

    async fn settle(
        &self,
        queue: &QueueName,
        claim: &Claim,
        verdict: &Verdict,
    ) -> Result<bool, StoreError> {
        self.settled(queue, claim, verdict).await
    }

    async fn aside(&self, queue: &QueueName, most: u32) -> Result<Vec<DeadLetter>, StoreError> {
        Self::aside(self, queue, most).await
    }

    async fn revive(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        Self::revive(self, queue, id).await
    }

    async fn revive_all(&self, queue: &QueueName) -> Result<u64, StoreError> {
        Self::revive_all(self, queue).await
    }

    async fn discard(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        Self::discard(self, queue, id).await
    }

    async fn forget(&self, queue: &QueueName, older_than: Duration) -> Result<u64, StoreError> {
        Self::forget(self, queue, older_than).await
    }
}

/// Each message is a row of the queue, due once its delay is over; one
/// whose id the queue holds already is kept once, as it was first sent.
/// All of them are sent in one transaction, or none.
impl<S: Sql, C: Clock> Sender for SqlQueue<S, C> {
    async fn send(&self, queue: &QueueName, messages: Vec<Outgoing>) -> Result<(), SenderError> {
        if messages.is_empty() {
            return Ok(());
        }
        let statements = messages
            .iter()
            .map(|message| self.statement(queue, message))
            .collect();
        self.sql.transaction(statements).await?;
        Ok(())
    }
}

/// `reason` as a database keeps it: with no NUL, which Postgres takes in no
/// text. A reason may quote whatever another service answered, and one that
/// could not be written would have its message handled again.
fn kept(reason: &str) -> Value {
    reason.replace('\0', "\u{fffd}").into()
}

mod outbox;

pub use outbox::{Outbox, Relayed};

#[cfg(test)]
mod tests;
