//! How a component is configured; what the host adds to its application's
//! start, the making of its queues' table, where it has a queue; and what it
//! runs of an application beside its requests.

use std::fmt::Display;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_clock::SystemClock;
use lunarlight_moth::{App, Runs};
use lunarlight_moth_queue::{AppQueues as _, Consumers};
use lunarlight_queue::{DynBacklog, SqlQueue};
use lunarlight_store::Sql;

use crate::config::Config;
use crate::run::run;

/// The configuration `configure` answers, or why there is none.
///
/// Spin's host answers each call before the component runs on, so what
/// reads an environment or a secret waits for nothing; a configuration that
/// does wait is not one.
pub(crate) fn configured<F, D>(configure: impl FnOnce() -> F) -> Result<Config, String>
where
    F: Future<Output = Result<Config, D>>,
    D: Display,
{
    run(configure())
        .map_err(|stalled| stalled.to_string())?
        .map_err(|fault| fault.to_string())
}

/// What Spin runs of an application beside its requests: its scheduled jobs
/// and the consumers of its queues at a tick of the cron trigger, and the
/// work it does once it has answered. It reads a body and sends an answer as
/// the application asks for the one and writes the other. Spin has no workflows, so an
/// application that keeps its own for its host is not started.
pub(crate) fn runs() -> Runs {
    Runs::nothing()
        .jobs()
        .afterwards()
        .streams()
        .feature::<Consumers>()
}

/// Where the queues are that the host handed the application: what a tick
/// polls. An application that consumes a queue and was handed none is handed
/// its messages from the table.
#[derive(Default)]
pub(crate) struct Handed {
    /// Whether it was handed the queue in the table of the database.
    pub(crate) table: bool,
    /// Those it was handed in key-value stores.
    pub(crate) others: Vec<Arc<dyn DynBacklog + Send>>,
}

impl Handed {
    /// Whether the table is one of them, for an application that `consumes`
    /// a queue or none.
    pub(crate) const fn is_table(&self, consumes: bool) -> bool {
        self.table || (consumes && self.others.is_empty())
    }
}

/// `app`, whose start makes the queues' table in `sql` where the table is one
/// of the places its queues are in, `handed`, and does not where it is not,
/// so that a component of no queue makes no table. A queue
/// whose claim on a message lasts no while, `visibility`, is one the host
/// could not hand it, so its table is not made.
pub(crate) fn laid_out<C, S>(app: App<C>, handed: &Handed, sql: S, visibility: Duration) -> App<C>
where
    C: Send + Sync + 'static,
    S: Sql + Send + 'static,
{
    if !handed.is_table(app.queues().is_some()) {
        return app;
    }
    let Ok(queue) = SqlQueue::new(sql, SystemClock, visibility) else {
        return app;
    };
    app.starting("the queues' table", async move { queue.lay_out().await })
}

#[cfg(test)]
mod tests {
    use lunarlight_moth::{After, Feature, Then};
    use lunarlight_port::Boxed;
    use lunarlight_queue::{Consumer, Failure, KvQueue, Received};
    use lunarlight_rand::Undrawn;
    use lunarlight_secret::EnvSecrets;
    use lunarlight_settings::Error;
    use lunarlight_store::{Answer, Statement};
    use lunarlight_store_sqlite::Sqlite;

    use super::*;
    use crate::config::Backend;
    use crate::testing::{Nudge, nudges};

    /// Whether `sqlite` holds a table of the queues.
    async fn laid(sqlite: &Sqlite) -> bool {
        let read = Statement::query(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'lunarlight_queue%'",
            vec![],
        );
        let answers = sqlite.transaction(vec![read]).await.unwrap();
        !Answer::first(answers).rows.is_empty()
    }

    /// Whether the start of an application that `consumes` a queue, or
    /// not, and was handed one to send to, `sends`, made the queues'
    /// table, where a claim lasts `visibility`.
    async fn made(consumes: bool, sends: bool, visibility: Duration) -> bool {
        let handed = Handed {
            table: sends,
            others: Vec::new(),
        };
        placed(consumes, &handed, visibility).await
    }

    /// The same, where the application was handed the queues of `handed`.
    async fn placed(consumes: bool, handed: &Handed, visibility: Duration) -> bool {
        let sqlite = Arc::new(Sqlite::in_memory().unwrap());
        let app = App::new(());
        let app = if consumes {
            let handler = |_: Received<Nudge>| async { Ok::<(), Failure>(()) };
            app.queue(Consumer::new(nudges(), handler, Undrawn))
                .unwrap()
        } else {
            app
        };
        let app = laid_out(app, handed, Arc::clone(&sqlite), visibility);
        assert!(app.start(runs()).await.is_ok());
        laid(&sqlite).await
    }

    #[test]
    fn a_component_is_configured_as_its_application_says_or_told_why_not() {
        async fn unnamed() -> Result<Config, Error> {
            Config::from_secrets(&EnvSecrets::from_vars([])).await
        }
        let named = || {
            let mut config = Config::new(Backend::sqlite("notes"));
            config.polling.rounds = 1;
            std::future::ready(Ok::<_, Error>(config))
        };
        let config = configured(named).unwrap();
        assert_eq!(config.backend, Backend::sqlite("notes"));
        assert_eq!(config.polling.rounds, 1);
        let refused = configured(unnamed).unwrap_err();
        assert!(refused.contains("DATABASE_URL"), "{refused}");
        let waits = std::future::pending::<Result<Config, Error>>;
        assert!(configured(waits).unwrap_err().contains("waited"));
    }

    /// A part of an application that no tick of Spin's runs.
    struct Kept;

    impl Feature for Kept {
        fn work(&self) -> Option<&'static str> {
            Some("its workflows")
        }
    }

    /// Work an application does once it has answered, here none.
    struct Quiet;

    impl After for Quiet {
        fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
            None
        }
    }

    #[tokio::test]
    async fn an_application_of_work_after_its_answers_is_started() {
        assert!(App::new(()).after(Quiet).start(runs()).await.is_ok());
        assert!(Quiet.after(Then::Stops).is_none());
    }

    #[tokio::test]
    async fn an_application_of_work_no_tick_runs_is_not_started() {
        let refused = App::new(()).keep(Kept).start(runs()).await.unwrap_err();
        assert_eq!(refused.kind(), "unrun");
        let nightly = lunarlight_testkit::schedule::utc("0 3 * * *").unwrap();
        let swept = || std::future::ready(Ok::<_, std::fmt::Error>(()));
        let ticked = App::new(())
            .schedule("sweep", nightly, move |_, _| swept())
            .unwrap();
        assert!(ticked.start(runs()).await.is_ok());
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

    #[tokio::test]
    async fn a_component_whose_queue_is_elsewhere_makes_no_table_unless_it_has_both() {
        let minutes = Duration::from_secs(300);
        let elsewhere = KvQueue::in_memory(SystemClock, minutes).unwrap();
        let mut handed = Handed::default();
        handed.others.push(Arc::new(elsewhere));
        assert!(!placed(true, &handed, minutes).await);
        handed.table = true;
        assert!(placed(true, &handed, minutes).await);
    }
}
