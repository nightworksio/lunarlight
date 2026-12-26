//! What is written down of each delivery, and of each subscriber that
//! fails.

use std::time::Duration;

use lunarlight_queue::MessageId;
use lunarlight_secret::withheld::Quoted;
use lunarlight_store::{
    Answer, Dialect, MigrateError, Migration, Sql, Statement, StoreError, Value, migrate,
};

use crate::subscriber::{OffKind, SubscriberId};

/// The name of the list the tables' layout is migrated by.
const HISTORY: &str = "lunarlight-webhook-sender";

/// The statement that makes the table of the records in `dialect`. Postgres
/// orders the ids byte by byte only where their columns say so, as SQLite
/// does.
const fn deliveries(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Sqlite => {
            "CREATE TABLE lunarlight_webhook_delivery (subscriber TEXT NOT NULL, id TEXT NOT NULL, state TEXT NOT NULL, attempts BIGINT NOT NULL, status BIGINT, said TEXT, answer TEXT, took_ms BIGINT NOT NULL, tried_at BIGINT NOT NULL, PRIMARY KEY (subscriber, id))"
        }
        Dialect::Postgres => {
            "CREATE TABLE lunarlight_webhook_delivery (subscriber TEXT COLLATE \"C\" NOT NULL, id TEXT COLLATE \"C\" NOT NULL, state TEXT NOT NULL, attempts BIGINT NOT NULL, status BIGINT, said TEXT, answer TEXT, took_ms BIGINT NOT NULL, tried_at BIGINT NOT NULL, PRIMARY KEY (subscriber, id))"
        }
    }
}

/// The index a subscriber's records are listed by, the latest first.
const LATEST: &str = "CREATE INDEX lunarlight_webhook_delivery_latest ON lunarlight_webhook_delivery (subscriber, tried_at)";

/// The statement that makes the table of the subscribers that fail: how
/// often in a row, since when, and why one is switched off, where it is. A
/// subscriber that takes what it is sent has no row.
const STANDING: &str = "CREATE TABLE lunarlight_webhook_standing (subscriber TEXT NOT NULL PRIMARY KEY, failures BIGINT NOT NULL, since BIGINT NOT NULL, switched_off TEXT)";

/// What came of a delivery so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RecordState {
    /// The subscriber took it.
    Taken,
    /// It failed, and is tried again.
    Again,
    /// It is tried no more, and is kept to be sent again by hand.
    GivenUp,
    /// It was not tried: its subscriber is switched off, and it is kept to
    /// be sent again by hand; or the application has the subscriber no
    /// more, and it was let go of.
    Unsent,
}

impl RecordState {
    /// Every state, in the order of their names.
    pub const ALL: [Self; 4] = [Self::Again, Self::GivenUp, Self::Taken, Self::Unsent];

    /// The state's name, in `snake_case`: the word the table keeps.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Taken => "taken",
            Self::Again => "again",
            Self::GivenUp => "given_up",
            Self::Unsent => "unsent",
        }
    }
}

lunarlight_named::named!(RecordState);

/// What is known of one delivery to one subscriber: its last try.
///
/// It holds neither the address, a key nor the event. What the subscriber
/// answered is kept in part, every credential in it withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub(crate) id: MessageId,
    pub(crate) state: RecordState,
    pub(crate) attempts: u32,
    pub(crate) status: Option<u16>,
    pub(crate) said: Option<Quoted>,
    pub(crate) answer: Option<Quoted>,
    pub(crate) took: i64,
    pub(crate) at: i64,
}

impl Record {
    /// The delivery's id, the `webhook-id` its subscriber was sent.
    #[must_use]
    pub const fn id(&self) -> &MessageId {
        &self.id
    }

    /// What came of it so far.
    #[must_use]
    pub const fn state(&self) -> RecordState {
        self.state
    }

    /// The number of its last try, the first being 1.
    #[must_use]
    pub const fn attempts(&self) -> u32 {
        self.attempts
    }

    /// The status its last try was answered with, where it was.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.status
    }

    /// Why its last try was not taken, where it was not.
    #[must_use]
    pub fn said(&self) -> Option<&str> {
        self.said.as_ref().map(Quoted::as_str)
    }

    /// How the answer of its last try begins, where it had a body.
    #[must_use]
    pub fn answer(&self) -> Option<&str> {
        self.answer.as_ref().map(Quoted::as_str)
    }

    /// How long its last try took.
    #[must_use]
    pub fn took(&self) -> Duration {
        Duration::from_millis(u64::try_from(self.took).unwrap_or(0))
    }

    /// When its last try ended, in milliseconds since the Unix epoch.
    #[must_use]
    pub const fn at_ms(&self) -> i64 {
        self.at
    }

    /// The record `row` holds.
    fn of(row: &[Value]) -> Option<Self> {
        let [
            Value::Text(id),
            Value::Text(state),
            Value::Integer(attempts),
            status,
            said,
            answer,
            Value::Integer(took),
            Value::Integer(at),
        ] = row
        else {
            return None;
        };
        let status = match status {
            Value::Null => None,
            Value::Integer(status) => Some(u16::try_from(*status).ok()?),
            _ => return None,
        };
        Some(Self {
            id: MessageId::new(id).ok()?,
            state: RecordState::named(state)?,
            attempts: u32::try_from(*attempts).ok()?,
            status,
            said: quoted(said),
            answer: quoted(answer),
            took: *took,
            at: *at,
        })
    }
}

/// The words `value` holds, where it holds any.
fn quoted(value: &Value) -> Option<Quoted> {
    match value {
        Value::Text(text) => Some(Quoted::new(text)),
        _ => None,
    }
}

/// `text` as a value, or `NULL` where there is none.
fn kept(text: Option<&Quoted>) -> Value {
    text.map_or(Value::Null, |text| text.as_str().into())
}

/// How a subscriber that failed stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failing {
    /// How many times it failed in a row, this one counted.
    pub(crate) failures: u32,
    /// When the first of them was, in milliseconds since the Unix epoch.
    pub(crate) since: i64,
    /// Whether it is switched off already.
    pub(crate) off: bool,
}

/// The two tables.
pub(crate) struct Records<S>(pub(crate) S);

impl<S: Sql> Records<S> {
    /// Makes the tables where they are not made.
    pub(crate) async fn lay_out(&self) -> Result<usize, MigrateError> {
        let made = [deliveries(self.0.dialect()), LATEST, STANDING];
        let layout = Migration::new("a webhook sender's tables", made);
        migrate(&self.0, HISTORY, &[layout]).await
    }

    /// `text`, each `?` in it the next parameter in the words of the
    /// database's dialect.
    fn text(&self, text: &str) -> String {
        let dialect = self.0.dialect();
        let mut written = String::new();
        for (place, part) in text.split('?').enumerate() {
            if place > 0 {
                written.push_str(&dialect.at(place));
            }
            written.push_str(part);
        }
        written
    }

    /// The first answer of the transaction of `statements`.
    async fn first(&self, statements: Vec<Statement>) -> Result<Answer, StoreError> {
        Ok(Answer::first(self.0.transaction(statements).await?))
    }

    /// The statement that writes `record` of a delivery to `to`, in place of
    /// what was written of it.
    fn written(&self, to: &SubscriberId, record: &Record) -> Statement {
        let text = self.text("INSERT INTO lunarlight_webhook_delivery (subscriber, id, state, attempts, status, said, answer, took_ms, tried_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (subscriber, id) DO UPDATE SET state = excluded.state, attempts = excluded.attempts, status = excluded.status, said = excluded.said, answer = excluded.answer, took_ms = excluded.took_ms, tried_at = excluded.tried_at");
        let status = record.status.map(i64::from);
        let params = vec![
            to.as_str().into(),
            record.id.as_str().into(),
            record.state.name().into(),
            Value::Integer(i64::from(record.attempts)),
            status.map_or(Value::Null, Value::Integer),
            kept(record.said.as_ref()),
            kept(record.answer.as_ref()),
            Value::Integer(record.took),
            Value::Integer(record.at),
        ];
        Statement::change(text, params)
    }

    /// Writes `record` of a delivery to `to` that was not tried.
    pub(crate) async fn unsent(
        &self,
        to: &SubscriberId,
        record: &Record,
    ) -> Result<(), StoreError> {
        self.first(vec![self.written(to, record)]).await.map(drop)
    }

    /// Writes `record` of a delivery that `to` took, which ends the row of
    /// its failures.
    pub(crate) async fn taken(&self, to: &SubscriberId, record: &Record) -> Result<(), StoreError> {
        let ended = self.text(
            "DELETE FROM lunarlight_webhook_standing WHERE subscriber = ? AND switched_off IS NULL",
        );
        let ended = Statement::change(ended, vec![to.as_str().into()]);
        let written = self.written(to, record);
        self.first(vec![ended, written]).await.map(drop)
    }

    /// Writes `record` of a delivery that `to` did not take, counts it, and
    /// answers how the subscriber stands.
    pub(crate) async fn failed(
        &self,
        to: &SubscriberId,
        record: &Record,
    ) -> Result<Failing, StoreError> {
        let counted = self.text("INSERT INTO lunarlight_webhook_standing (subscriber, failures, since) VALUES (?, 1, ?) ON CONFLICT (subscriber) DO UPDATE SET failures = lunarlight_webhook_standing.failures + 1 RETURNING failures, since, switched_off");
        let params = vec![to.as_str().into(), Value::Integer(record.at)];
        let statements = vec![Statement::query(counted, params), self.written(to, record)];
        let rows = self.first(statements).await?.rows;
        let standing = match rows.first().map(Vec::as_slice) {
            Some([Value::Integer(failures), Value::Integer(since), off]) => {
                u32::try_from(*failures).ok().map(|failures| Failing {
                    failures,
                    since: *since,
                    off: *off != Value::Null,
                })
            }
            _ => None,
        };
        standing.ok_or_else(|| {
            StoreError::refused(
                "a row of lunarlight_webhook_standing is not how a subscriber stands",
            )
        })
    }

    /// Switches `to`, which failed, off for `why`.
    pub(crate) async fn switch_off(
        &self,
        to: &SubscriberId,
        why: OffKind,
    ) -> Result<(), StoreError> {
        let text = self
            .text("UPDATE lunarlight_webhook_standing SET switched_off = ? WHERE subscriber = ?");
        let params = vec![why.name().into(), to.as_str().into()];
        self.first(vec![Statement::change(text, params)])
            .await
            .map(drop)
    }

    /// Lets go of how `to` stood, and answers whether it was switched off.
    pub(crate) async fn switch_on(&self, to: &SubscriberId) -> Result<bool, StoreError> {
        let text = self.text(
            "DELETE FROM lunarlight_webhook_standing WHERE subscriber = ? RETURNING switched_off",
        );
        let statement = Statement::query(text, vec![to.as_str().into()]);
        let rows = self.first(vec![statement]).await?.rows;
        Ok(rows.iter().flatten().any(|off| *off != Value::Null))
    }

    /// Why `to` is switched off, where it is.
    pub(crate) async fn off(&self, to: &SubscriberId) -> Result<Option<OffKind>, StoreError> {
        let text = self.text("SELECT switched_off FROM lunarlight_webhook_standing WHERE subscriber = ? AND switched_off IS NOT NULL");
        let statement = Statement::query(text, vec![to.as_str().into()]);
        let rows = self.first(vec![statement]).await?.rows;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        let why = match row.as_slice() {
            [Value::Text(why)] => OffKind::named(why),
            _ => None,
        };
        why.map(Some).ok_or_else(|| {
            StoreError::refused(
                "a row of lunarlight_webhook_standing is not why a subscriber is off",
            )
        })
    }

    /// The records of what `to` was sent, at most `most`, the latest first.
    pub(crate) async fn listed(
        &self,
        to: &SubscriberId,
        most: u32,
    ) -> Result<Vec<Record>, StoreError> {
        let text = self.text("SELECT id, state, attempts, status, said, answer, took_ms, tried_at FROM lunarlight_webhook_delivery WHERE subscriber = ? ORDER BY tried_at DESC, id LIMIT ?");
        let params = vec![to.as_str().into(), Value::Integer(i64::from(most))];
        let rows = self.first(vec![Statement::query(text, params)]).await?.rows;
        rows.iter()
            .map(|row| {
                Record::of(row).ok_or_else(|| {
                    StoreError::refused("a row of lunarlight_webhook_delivery is not a record")
                })
            })
            .collect()
    }

    /// Lets go of the records of what `to` was sent whose last try was
    /// before `before` and is followed by no other, and answers how many.
    pub(crate) async fn forget(&self, to: &SubscriberId, before: i64) -> Result<u64, StoreError> {
        let text = self.text("DELETE FROM lunarlight_webhook_delivery WHERE subscriber = ? AND tried_at < ? AND state <> 'again'");
        let params = vec![to.as_str().into(), Value::Integer(before)];
        let forgotten = self.first(vec![Statement::change(text, params)]).await?;
        Ok(forgotten.changed)
    }
}

#[cfg(test)]
mod tests;
