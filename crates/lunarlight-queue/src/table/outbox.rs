//! Messages written with the data they belong to, and sent from there.
//!
//! An application that saves an order and then sends a message about it can
//! stop in between, and has an order nobody is told of; one that sends
//! first tells of an order that was never saved. Where the queue is a table
//! of the same database, [`SqlQueue::statement`] is one more statement of
//! the transaction, and nothing here is needed. Where the queue is the
//! host's own, the message is written to the table `lunarlight_outbox` in
//! that transaction, and a relay sends it from there.
//!
//! A relay claims a message as a consumer of [`SqlQueue`] does, for a
//! while, in one statement that holds it to messages still due, so any
//! number of relays may run at once. It lets go of a message once its queue
//! took it. One that stopped between the two leaves the message to be sent
//! again, under the same id: each message is sent at least once.
//!
//! Each message is about one thing, an order by its number, and only the
//! first message still here about a thing is claimed. So the messages about
//! one thing are sent in the order they were written, each once the one
//! before it was taken, and what waits about one thing holds up no other.
//! In what order they are handled is their queue's to say, and neither
//! Workers Queues nor SQS keeps one between two consumers.
//!
//! A row draws its place as it is written and not as its transaction
//! commits. SQLite has one writer at a time, so the two agree. In Postgres,
//! two transactions about one thing at once could commit the other way
//! round, and a relay between them would send the later first. So there the
//! statement that writes a message takes a lock on the thing it is about
//! before it draws its place, and holds it to the end of the transaction:
//! the second of the two waits for the first, and its place is after it.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_clock::Clock;
use lunarlight_store::{
    Answer, Dialect, MigrateError, Migration, Sql, Statement, StoreError, Value, migrate,
};

use super::{
    NoVisibility, SqlQueue, UNREADABLE, changed, count, counted, kept, later, letters, millis,
    passing_over, told_apart,
};
use crate::event::opened;
use crate::message::DeadLetter;
use crate::name::{MessageId, QueueName};
use crate::sender::{Outgoing, Sender, SenderError, SenderErrorKind};
use crate::tries::AsideKind;

/// The name of the list the table's layout is migrated by.
const HISTORY: &str = "lunarlight-outbox";

/// The statement that writes a message in Postgres: under a lock on its
/// queue and what it is about, which the transaction keeps to its end, and
/// which is taken before the row draws its place. A `/` is in no queue's
/// name, so the two are told apart; two things whose text has one hash wait
/// for each other for no reason, and nothing more.
const WRITTEN_IN_TURN: &str = "WITH turn AS (SELECT pg_advisory_xact_lock(hashtextextended($1::text || '/' || $2::text, 0))) INSERT INTO lunarlight_outbox (queue, about, id, body, attempts, due_at) SELECT $1::text, $2::text, $3::text, $4::text, 0, $5::bigint FROM turn ON CONFLICT (queue, id) DO NOTHING";

/// The statement that writes a message in SQLite, whose writers take turns.
const WRITTEN: &str = "INSERT INTO lunarlight_outbox (queue, about, id, body, attempts, due_at) VALUES (?1, ?2, ?3, ?4, 0, ?5) ON CONFLICT (queue, id) DO NOTHING";

/// The statement that makes the table in `dialect`. The database numbers
/// the rows as they are written.
const fn table(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Sqlite => {
            "CREATE TABLE lunarlight_outbox (place INTEGER PRIMARY KEY AUTOINCREMENT, queue TEXT NOT NULL, about TEXT NOT NULL, id TEXT NOT NULL, body TEXT NOT NULL, attempts BIGINT NOT NULL, due_at BIGINT NOT NULL, aside TEXT, reason TEXT, UNIQUE (queue, id))"
        }
        Dialect::Postgres => {
            "CREATE TABLE lunarlight_outbox (place BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, queue TEXT NOT NULL, about TEXT NOT NULL, id TEXT NOT NULL, body TEXT NOT NULL, attempts BIGINT NOT NULL, due_at BIGINT NOT NULL, aside TEXT, reason TEXT, UNIQUE (queue, id))"
        }
    }
}

/// The index the messages before one about the same thing are found by.
const IN_ORDER: &str =
    "CREATE INDEX lunarlight_outbox_order ON lunarlight_outbox (queue, about, place)";

/// The index the messages that are due are found by.
const DUE: &str = "CREATE INDEX lunarlight_outbox_due ON lunarlight_outbox (due_at)";

/// The statement that adds the number of each row's latest claim, 0 for one
/// written before there was a number. A place is no other message's, so
/// nothing starts the numbers of a row again.
const CLAIMS: &str = "ALTER TABLE lunarlight_outbox ADD COLUMN claims BIGINT NOT NULL DEFAULT 0";

/// The wait after a queue that could not be reached, before its message is
/// sent again: five seconds at first, doubled up to a quarter of an hour.
/// It is never given up, as the data it belongs to is saved.
const AWAY: Backoff = Backoff::new(Duration::from_secs(5), Duration::from_mins(15));

/// The messages an application wrote in the transactions of the data they
/// belong to, in the table `lunarlight_outbox` of its database, and the
/// relay that sends them to the queues its host has.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_queue::{NoVisibility, Outbox};
/// use lunarlight_store::Dialect;
/// use lunarlight_testkit::{ScriptedSql, StoppedClock};
///
/// let sql = ScriptedSql::new(Dialect::Sqlite);
/// let outbox = Outbox::new(&sql, StoppedClock::default(), Duration::from_mins(5))?;
/// assert!(format!("{outbox:?}").starts_with("Outbox"));
/// # Ok::<(), NoVisibility>(())
/// ```
pub struct Outbox<S, C>(SqlQueue<S, C>);

/// How long it claims a message for and how many at a time; neither its
/// database nor its clock.
impl<S, C> fmt::Debug for Outbox<S, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outbox")
            .field("visibility", &self.0.visibility)
            .field("batch", &self.0.batch)
            .finish_non_exhaustive()
    }
}

/// What a relay came to: how many messages their queue took, how many wait
/// to be sent again, how many it refused, and how many another relay had
/// claimed before what came of them was written; and whether more may be
/// due.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Relayed {
    /// Messages their queue took, which are let go of.
    pub sent: u32,
    /// Messages whose queue could not be reached, which are sent again
    /// after a wait.
    pub again: u32,
    /// Messages their queue refused, which are set aside with its words. A
    /// job that finds any says so where an operator reads it.
    pub aside: u32,
    /// Messages whose claim another relay took over: a message is claimed
    /// for less time than a batch takes to send.
    pub lost: u32,
    /// Whether more may be due: a message sent makes the next one about its
    /// thing ready, and a whole batch leaves others behind it.
    pub more: bool,
}

/// A message a relay claimed.
struct Claimed {
    place: i64,
    queue: QueueName,
    id: MessageId,
    body: String,
    attempts: u32,
    /// The number of its claim.
    claim: i64,
}

impl Claimed {
    /// The message a claim answered as `row`, where it is one the outbox
    /// wrote.
    fn of(row: &[Value]) -> Option<Self> {
        let [
            Value::Integer(place),
            Value::Text(queue),
            Value::Text(id),
            Value::Text(body),
            attempts,
            Value::Integer(claim),
        ] = row
        else {
            return None;
        };
        Some(Self {
            place: *place,
            queue: QueueName::new(queue).ok()?,
            id: MessageId::new(id).ok()?,
            body: body.clone(),
            attempts: count(attempts)?,
            claim: *claim,
        })
    }

    /// Sends it through `sender`, at once: the outbox held it back as long
    /// as it asked.
    async fn sent<T: Sender + ?Sized>(self, sender: &T) -> Result<(), SenderError> {
        let event = opened(&self.body).map_err(SenderError::refused)?;
        let outgoing = Outgoing::of(self.id, event);
        sender.send(&self.queue, vec![outgoing]).await
    }
}

impl<S: Sql, C: Clock> Outbox<S, C> {
    /// The outbox in the table `lunarlight_outbox` of `sql`, its time read
    /// from `clock`, each message claimed for `visibility` and ten in each
    /// batch. Nothing is asked of the database until it is used;
    /// [`lay_out`](Self::lay_out) makes the table.
    ///
    /// A batch is sent one message after the other, so `visibility` is
    /// chosen beyond what a whole batch may take: a message whose claim ran
    /// out is sent twice, and after one about the same thing that follows
    /// it.
    ///
    /// # Errors
    ///
    /// [`NoVisibility`] where `visibility` is less than a millisecond.
    pub fn new(sql: S, clock: C, visibility: Duration) -> Result<Self, NoVisibility> {
        SqlQueue::new(sql, clock, visibility).map(Self)
    }

    /// The same, claiming at most `most` messages at a time, and at least
    /// one.
    #[must_use]
    pub fn batch(self, most: u32) -> Self {
        Self(self.0.batch(most))
    }

    /// Makes the table `lunarlight_outbox` where it is not made, under the
    /// history `lunarlight-outbox`, as [`SqlQueue::lay_out`] makes its own.
    ///
    /// # Errors
    ///
    /// As [`migrate`] says.
    pub async fn lay_out(&self) -> Result<usize, MigrateError> {
        let sql = &self.0.sql;
        let layout = [
            Migration::new("an outbox's table", [table(sql.dialect()), IN_ORDER, DUE]),
            Migration::new("a number for each claim", [CLAIMS]),
        ];
        migrate(sql, HISTORY, &layout).await
    }

    /// The statement that writes `message` for `queue`: one of the
    /// transaction that saves the data it belongs to, so that both are kept
    /// or neither.
    ///
    /// `about` names the thing the message is about, such as an order by
    /// its number, and the messages about it are sent in the order they were
    /// written, which is the order their transactions committed in. It is a
    /// name of a few hundred bytes at most, as an index holds it.
    ///
    /// In Postgres that order costs a wait: a transaction that writes about
    /// a thing holds up any other that writes about the same thing until it
    /// ends, as the store's bound on a statement allows, and one about
    /// another thing not at all. So the statement stands near the end of a
    /// transaction, and one that writes about several things writes about
    /// them in the same order each time, or Postgres may refuse one of two
    /// that wait for each other. The messages of one thing written in no
    /// order that matters are each about a name of their own.
    ///
    /// A message that is held back is due once its delay is over, however
    /// long its queue would hold it, and holds back those written about the
    /// same thing after it. A message whose id is here already, sent or set
    /// aside, is written once.
    #[must_use]
    pub fn statement(&self, queue: &QueueName, about: &str, message: &Outgoing) -> Statement {
        let table = &self.0;
        let written = match table.sql.dialect() {
            Dialect::Sqlite => WRITTEN,
            Dialect::Postgres => WRITTEN_IN_TURN,
        };
        let due = later(table.now(), millis(message.delay()));
        let params = vec![
            queue.as_str().into(),
            about.into(),
            message.id().as_str().into(),
            message.envelope().into(),
            Value::Integer(due),
        ];
        Statement::change(written, params)
    }

    /// Sends what is due through `sender`, a batch at a time while more may
    /// be, in at most `passes` batches and at least one: what an application
    /// runs from a job it schedules, which so ends however much is written
    /// meanwhile.
    ///
    /// # Errors
    ///
    /// As [`relay`](Self::relay) says.
    pub async fn run<T: Sender + ?Sized>(
        &self,
        sender: &T,
        passes: u32,
    ) -> Result<Relayed, StoreError> {
        let mut all = Relayed::default();
        for _ in 0..passes.max(1) {
            let one = self.relay(sender).await?;
            all = Relayed {
                sent: all.sent.saturating_add(one.sent),
                again: all.again.saturating_add(one.again),
                aside: all.aside.saturating_add(one.aside),
                lost: all.lost.saturating_add(one.lost),
                more: one.more,
            };
            if !one.more {
                break;
            }
        }
        Ok(all)
    }

    /// Claims a batch of the messages that are due and sends each through
    /// `sender`.
    ///
    /// A message its queue took is let go of. One whose queue could not be
    /// reached is sent again after a wait, and the rest of the batch for
    /// that queue waits as long without being sent. One its queue refused is
    /// set aside with the queue's words, and no longer holds up what was
    /// written after it. So is a row the outbox did not write, as
    /// [`AsideKind::Unreadable`].
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says. What was claimed and
    /// not written is due again once its claim is over.
    pub async fn relay<T: Sender + ?Sized>(&self, sender: &T) -> Result<Relayed, StoreError> {
        let claimed = self.claim().await?;
        let whole = u32::try_from(claimed.len()).is_ok_and(|count| count >= self.0.batch);
        let mut away: BTreeMap<QueueName, SenderError> = BTreeMap::new();
        let mut relayed = Relayed::default();
        for message in claimed {
            let (place, claim, attempts) = (message.place, message.claim, message.attempts);
            let queue = message.queue.clone();
            let sent = match away.get(&queue) {
                Some(error) => Err(error.clone()),
                None => message.sent(sender).await,
            };
            let held = self.settled(place, claim, attempts, &sent).await?;
            let count = match &sent {
                _ if !held => &mut relayed.lost,
                Ok(()) => &mut relayed.sent,
                Err(error) => match error.reason() {
                    SenderErrorKind::Refused => &mut relayed.aside,
                    SenderErrorKind::Unavailable => {
                        away.insert(queue, error.clone());
                        &mut relayed.again
                    }
                },
            };
            *count = count.saturating_add(1);
        }
        relayed.more = whole || relayed.sent > 0;
        Ok(relayed)
    }

    /// Claims the messages that are due, a batch of them at most, the first
    /// due first: of those about one thing, the first alone.
    async fn claim(&self) -> Result<Vec<Claimed>, StoreError> {
        let table = &self.0;
        let (now, until, most) = (table.at(1), table.at(2), table.at(3));
        let locked = passing_over(table.sql.dialect());
        let (attempts, claims) = (counted("attempts"), counted("claims"));
        let claimed = format!(
            "UPDATE lunarlight_outbox SET {attempts}, {claims}, due_at = {until} WHERE aside IS NULL AND due_at <= {now} AND place IN (SELECT one.place FROM lunarlight_outbox AS one WHERE one.aside IS NULL AND one.due_at <= {now} AND NOT EXISTS (SELECT 1 FROM lunarlight_outbox AS earlier WHERE earlier.queue = one.queue AND earlier.about = one.about AND earlier.aside IS NULL AND earlier.place < one.place) ORDER BY one.due_at, one.place LIMIT {most}{locked}) RETURNING place, queue, id, body, attempts, claims"
        );
        let at = table.now();
        let params = vec![
            Value::Integer(at),
            Value::Integer(later(at, table.visibility)),
            Value::Integer(i64::from(table.batch)),
        ];
        let statement = Statement::query(claimed, params);
        let answers = table.sql.transaction(vec![statement]).await?;
        let rows = Answer::first(answers).rows;
        let (mut claimed, other) = told_apart(&rows, Claimed::of);
        if !other.is_empty() {
            let put_by = other.into_iter().map(|place| self.put_by(place, at));
            // Where this fails, each is claimed again once its while is over,
            // and the others are sent all the same.
            let _ = table.sql.transaction(put_by.collect()).await;
        }
        // A database answers the rows it changed in any order.
        claimed.sort_by_key(|message| message.place);
        Ok(claimed)
    }

    /// The statement that sets aside the row at `place`, claimed at `at`, that
    /// is no message the outbox wrote, so that those about the same thing
    /// written after it are sent.
    fn put_by(&self, place: Value, at: i64) -> Statement {
        let table = &self.0;
        let put_by = format!(
            "UPDATE lunarlight_outbox SET aside = {}, reason = {} WHERE place = {} AND due_at = {} AND aside IS NULL",
            table.at(2),
            table.at(3),
            table.at(1),
            table.at(4)
        );
        let params = vec![
            place,
            AsideKind::Unreadable.name().into(),
            UNREADABLE.into(),
            Value::Integer(later(at, table.visibility)),
        ];
        Statement::change(put_by, params)
    }

    /// Writes what `sent` came to on the message at `place`, claimed by the
    /// claim numbered `claim` on its try numbered `attempts`, and answers
    /// whether the claim still held.
    async fn settled(
        &self,
        place: i64,
        claim: i64,
        attempts: u32,
        sent: &Result<(), SenderError>,
    ) -> Result<bool, StoreError> {
        let table = &self.0;
        let claimed = format!(
            "place = {} AND claims = {} AND attempts = {} AND aside IS NULL",
            table.at(1),
            table.at(2),
            table.at(3)
        );
        let mut params = vec![
            Value::Integer(place),
            Value::Integer(claim),
            Value::Integer(i64::from(attempts)),
        ];
        let written = match sent {
            Ok(()) => format!("DELETE FROM lunarlight_outbox WHERE {claimed}"),
            Err(error) => match error.reason() {
                SenderErrorKind::Unavailable => {
                    let wait = AWAY.wait(attempts.saturating_sub(1), None);
                    let due = later(table.now(), millis(wait));
                    params.push(Value::Integer(due));
                    format!(
                        "UPDATE lunarlight_outbox SET due_at = {} WHERE {claimed}",
                        table.at(4)
                    )
                }
                SenderErrorKind::Refused => {
                    params.push(AsideKind::Refused.name().into());
                    params.push(kept(error.said()));
                    format!(
                        "UPDATE lunarlight_outbox SET aside = {}, reason = {} WHERE {claimed}",
                        table.at(4),
                        table.at(5)
                    )
                }
            },
        };
        Ok(changed(&table.sql, written, params).await? > 0)
    }

    /// The messages for `queue` that it refused, at most `most` of them, the
    /// first written first, each with the queue's words, and the rows the
    /// outbox did not write that name it, as [`SqlQueue::aside`] lists those of
    /// a queue.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn aside(&self, queue: &QueueName, most: u32) -> Result<Vec<DeadLetter>, StoreError> {
        let table = &self.0;
        let listed = format!(
            "SELECT id, body, attempts, aside, reason FROM lunarlight_outbox WHERE queue = {} AND aside IS NOT NULL ORDER BY place LIMIT {}",
            table.at(1),
            table.at(2)
        );
        letters(&table.sql, queue, listed, most).await
    }

    /// Has the message `id` for `queue`, which it refused, sent again: due
    /// at once, in the place it was written at. Answers whether it was set
    /// aside.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn revive(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let table = &self.0;
        let revived = format!(
            "UPDATE lunarlight_outbox SET attempts = 0, due_at = {}, aside = NULL, reason = NULL WHERE queue = {} AND id = {} AND aside IS NOT NULL",
            table.at(3),
            table.at(1),
            table.at(2)
        );
        let params = vec![
            queue.as_str().into(),
            id.as_str().into(),
            Value::Integer(table.now()),
        ];
        Ok(changed(&table.sql, revived, params).await? > 0)
    }

    /// Has every message `queue` refused sent again, as
    /// [`revive`](Self::revive) does one, and answers how many.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn revive_all(&self, queue: &QueueName) -> Result<u64, StoreError> {
        let table = &self.0;
        let revived = format!(
            "UPDATE lunarlight_outbox SET attempts = 0, due_at = {}, aside = NULL, reason = NULL WHERE queue = {} AND aside IS NOT NULL",
            table.at(2),
            table.at(1)
        );
        let params = vec![queue.as_str().into(), Value::Integer(table.now())];
        changed(&table.sql, revived, params).await
    }

    /// Lets go of the message `id` for `queue`, which it refused, unsent.
    /// Answers whether it was set aside.
    ///
    /// # Errors
    ///
    /// When the database fails, as [`StoreError`] says.
    pub async fn discard(&self, queue: &QueueName, id: &MessageId) -> Result<bool, StoreError> {
        let table = &self.0;
        let discarded = format!(
            "DELETE FROM lunarlight_outbox WHERE queue = {} AND id = {} AND aside IS NOT NULL",
            table.at(1),
            table.at(2)
        );
        let params = vec![queue.as_str().into(), id.as_str().into()];
        Ok(changed(&table.sql, discarded, params).await? > 0)
    }
}

#[cfg(test)]
mod tests;
