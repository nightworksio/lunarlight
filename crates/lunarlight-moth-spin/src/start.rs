//! What the host adds to an application's start: the making of its
//! queues' table, where it has a queue.

use std::time::Duration;

use lunarlight_clock::SystemClock;
use lunarlight_moth::App;
use lunarlight_moth_queue::{AppQueues as _, SqlQueue};
use lunarlight_store::Sql;

/// `app`, whose start makes the queues' table in `sql` where it consumes a
/// queue or was handed one to send to, `queued`, and does not where it
/// does neither, so that a component of no queue makes no table. A queue
/// whose claim on a message lasts no while, `visibility`, is one the host
/// could not hand it, so its table is not made.
pub(crate) fn laid_out<C, S>(app: App<C>, queued: bool, sql: S, visibility: Duration) -> App<C>
where
    C: Send + Sync + 'static,
    S: Sql + Send + 'static,
{
    if app.queues().is_none() && !queued {
        return app;
    }
    let Ok(queue) = SqlQueue::new(sql, SystemClock, visibility) else {
        return app;
    };
    app.starting("the queues' table", async move { queue.lay_out().await })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use lunarlight_json::{New, Node};
    use lunarlight_moth_queue::{Consumer, Failure, Message, Queue, QueueName, Received, Unfit};
    use lunarlight_rand::Undrawn;
    use lunarlight_store::{Answer, Statement, Value};
    use lunarlight_store_sqlite::Sqlite;

    use super::*;

    /// A message that holds nothing.
    struct Nudge;

    impl Message for Nudge {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::Object(vec![]))
        }

        fn read(_: Node<'_>) -> Result<Self, Unfit> {
            Ok(Self)
        }
    }

    /// The names of the tables of `sqlite`.
    async fn tables(sqlite: &Sqlite) -> Vec<String> {
        let read = Statement::query(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'lunarlight_queue%' ORDER BY name",
            vec![],
        );
        let answers = sqlite.transaction(vec![read]).await.unwrap();
        Answer::first(answers)
            .rows
            .into_iter()
            .filter_map(|row| match row.as_slice() {
                [Value::Text(name)] => Some(name.clone()),
                _ => None,
            })
            .collect()
    }

    /// Whether the start of an application that `consumes` a queue, or
    /// not, and was handed one to send to, `sends`, made the queues'
    /// table, where a claim lasts `visibility`.
    async fn made(consumes: bool, sends: bool, visibility: Duration) -> bool {
        let sqlite = Arc::new(Sqlite::in_memory().unwrap());
        let app = App::new(());
        let app = if consumes {
            let handler = |_: Received<Nudge>| async { Ok::<(), Failure>(()) };
            let nudges = Queue::new(QueueName::new("nudges").unwrap());
            app.queue(Consumer::new(nudges, handler, Undrawn)).unwrap()
        } else {
            app
        };
        let app = laid_out(app, sends, Arc::clone(&sqlite), visibility);
        assert!(app.start().await.is_ok());
        !tables(&sqlite).await.is_empty()
    }

    #[tokio::test]
    async fn the_queues_table_is_made_where_a_queue_is_consumed_or_sent_to() {
        let minutes = Duration::from_secs(300);
        assert!(!made(false, false, minutes).await);
        assert!(made(true, false, minutes).await);
        assert!(made(false, true, minutes).await);
        assert!(made(true, true, minutes).await);
        assert!(!made(false, true, Duration::ZERO).await);
    }
}
