//! The `letters` commands over SQLite in memory: what a queue's table and an
//! outbox keep set aside is listed with why, tried again and let go of, as
//! an operator would.

#![cfg(feature = "queue")]

#[cfg(test)]
mod letters {
    use std::sync::Arc;
    use std::time::Duration;

    use lunarlight_json::{New, Node};
    use lunarlight_moth::App;
    use lunarlight_moth_cli::{Cli, Outcome};
    use lunarlight_moth_queue::AppQueues as _;
    use lunarlight_queue::{
        Aside, AsideKind, Envelope, Letters, Message, MessageId, Outbox, Queue, QueueName,
        Sender as _, SenderError, SqlQueue, Unfit, Verdict,
    };
    use lunarlight_redact::Redactor;
    use lunarlight_secret::Secret;
    use lunarlight_store::Sql as _;
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::{FakeSender, StoppedClock};

    /// A message that holds a secret of the application's.
    struct Reset;

    impl Message for Reset {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::Object(vec![
                ("code", New::String("hunter2")),
                ("to", New::String("ada")),
            ]))
        }

        fn read(_: Node<'_>) -> Result<Self, Unfit> {
            Ok(Self)
        }
    }

    fn name(text: &str) -> QueueName {
        QueueName::new(text).unwrap()
    }

    fn id(text: &str) -> MessageId {
        MessageId::new(text).unwrap()
    }

    fn queue(text: &str) -> Queue<Reset> {
        Queue::new(name(text), Envelope::new("/x", "example.reset").unwrap())
    }

    type Table = Arc<SqlQueue<Arc<SqliteSql>, StoppedClock>>;
    type Sent = Arc<Outbox<Arc<SqliteSql>, StoppedClock>>;

    /// The queue's table and the outbox of one database, laid out.
    async fn laid() -> (Arc<SqliteSql>, Table, Sent) {
        let sqlite = Arc::new(SqliteSql::in_memory().unwrap());
        let minute = Duration::from_mins(1);
        let clock = StoppedClock::default();
        let table = SqlQueue::new(Arc::clone(&sqlite), clock.clone(), minute).unwrap();
        let outbox = Outbox::new(Arc::clone(&sqlite), clock, minute).unwrap();
        table.lay_out().await.unwrap();
        outbox.lay_out().await.unwrap();
        (sqlite, Arc::new(table), Arc::new(outbox))
    }

    /// Sets the message of each of `ids` aside in the queue `queue` of
    /// `table`, for `reason`.
    async fn set_aside(table: &Table, to: &str, ids: &[&str], reason: &str) {
        let queue = queue(to);
        for one in ids {
            let outgoing = queue.outgoing(id(one), &Reset).unwrap();
            table.send(queue.name(), vec![outgoing]).await.unwrap();
        }
        let aside = Verdict::Aside(Aside::new(AsideKind::Refused, reason));
        for delivery in table.claim(queue.name()).await.unwrap() {
            assert!(table.settle(queue.name(), &delivery, &aside).await.unwrap());
        }
    }

    /// What `letters` and then `args` came to, over `letters`.
    async fn run(letters: Letters, args: &[&str]) -> Outcome {
        let app = App::new(()).keep_letters(letters);
        let args = ["notes", "letters"].into_iter().chain(args.iter().copied());
        let redactor = Redactor::builder()
            .known(vec![Secret::new("hunter2".to_owned())])
            .build()
            .unwrap();
        Cli::new("notes", app, StoppedClock::default())
            .redactor(redactor)
            .run(args)
            .await
    }

    /// The letters of the queues `mail` and `pages` of `table`.
    fn of(table: &Table) -> Letters {
        Letters::new().queue(Arc::clone(table), [name("mail"), name("pages")])
    }

    #[tokio::test]
    async fn each_message_is_listed_with_why_and_never_with_what_it_says() {
        let (_, table, _) = laid().await;
        let none = run(of(&table), &["list"]).await;
        assert_eq!(none.code(), 0, "{}", none.err());
        assert_eq!(none.out(), "no message is set aside\n");
        set_aside(&table, "pages", &["p-1"], "gone\nfor good").await;
        set_aside(&table, "mail", &["m-1", "m-2"], "no such address").await;
        let all = run(of(&table), &["list"]).await;
        assert_eq!(
            all.out(),
            "queue mail m-1 refused at try 1: no such address\n\
             queue mail m-2 refused at try 1: no such address\n\
             queue pages p-1 refused at try 1: gone for good\n"
        );
        let pages = run(of(&table), &["list", "--queue", "pages"]).await;
        assert_eq!(
            pages.out(),
            "queue pages p-1 refused at try 1: gone for good\n"
        );
        let first = run(of(&table), &["list", "--queue", "mail", "--most", "1"]).await;
        assert_eq!(
            first.out(),
            "queue mail m-1 refused at try 1: no such address\n\
             queue mail: the first 1; more may be set aside\n"
        );
    }

    #[tokio::test]
    async fn a_text_that_is_asked_for_is_shown_through_the_redactor() {
        let (_, table, _) = laid().await;
        set_aside(&table, "mail", &["m-1"], "the code hunter2 is spent").await;
        let shown = run(of(&table), &["list", "--text"]).await;
        let lines: Vec<&str> = shown.out().lines().collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[1].starts_with("  {\"specversion\""), "{lines:?}");
        assert!(lines[1].contains("\"to\":\"ada\""), "{lines:?}");
        assert!(!shown.out().contains("hunter2"), "{lines:?}");
    }

    #[tokio::test]
    async fn one_or_every_message_of_a_queue_is_tried_again() {
        let (_, table, _) = laid().await;
        set_aside(&table, "mail", &["a", "b", "c"], "down").await;
        set_aside(&table, "pages", &["d"], "down").await;
        let one = run(of(&table), &["again", "mail", "b"]).await;
        assert_eq!(one.out(), "mail b is tried again\n");
        assert_eq!(table.claim(&name("mail")).await.unwrap().len(), 1);
        let twice = run(of(&table), &["again", "mail", "b"]).await;
        assert_eq!(twice.code(), 1);
        assert!(
            twice
                .err()
                .contains("mail b is not set aside; nothing changed"),
            "{}",
            twice.err()
        );
        let all = run(of(&table), &["again", "mail", "--all"]).await;
        assert_eq!(all.out(), "mail: messages tried again: 2\n");
        assert_eq!(table.claim(&name("mail")).await.unwrap().len(), 2);
        assert_eq!(table.aside(&name("pages"), 9).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_message_is_let_go_of_where_it_is_said_twice() {
        let (_, table, _) = laid().await;
        set_aside(&table, "mail", &["a", "b"], "down").await;
        let unsaid = run(of(&table), &["forget", "mail", "a"]).await;
        assert_eq!(unsaid.code(), 1);
        assert!(unsaid.err().contains("--yes"), "{}", unsaid.err());
        assert_eq!(table.aside(&name("mail"), 9).await.unwrap().len(), 2);
        let gone = run(of(&table), &["forget", "mail", "a", "--yes"]).await;
        assert_eq!(gone.code(), 0, "{}", gone.err());
        assert_eq!(gone.out(), "mail a is let go of\n");
        let left = table.aside(&name("mail"), 9).await.unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id(), &id("b"));
    }

    #[tokio::test]
    async fn what_a_queue_refused_is_kept_in_the_outbox_and_named_by_where_it_is() {
        let (sqlite, table, outbox) = laid().await;
        let mail = queue("mail");
        let outgoing = mail.outgoing(id("m-1"), &Reset).unwrap();
        let written = outbox.statement(mail.name(), "ada", &outgoing);
        sqlite.transaction(vec![written]).await.unwrap();
        let sender = FakeSender::default();
        sender.fail_next(SenderError::refused("too large"));
        assert_eq!(outbox.relay(&sender).await.unwrap().aside, 1);
        let both = || of(&table).outbox(Arc::clone(&outbox), [name("mail")]);
        let listed = run(both(), &["list"]).await;
        assert_eq!(
            listed.out(),
            "outbox mail m-1 refused at try 1: too large\n"
        );
        let elsewhere = run(both(), &["list", "--in", "queue"]).await;
        assert_eq!(elsewhere.out(), "no message is set aside\n");
        // Of two places, a command that changes one asks which.
        for args in [&["again", "mail", "m-1"][..], &["forget", "mail", "m-1"]] {
            let unsaid = run(both(), args).await;
            assert_eq!(unsaid.code(), 2, "{args:?}");
            assert!(unsaid.err().contains("--in"), "{}", unsaid.err());
        }
        let wrong = run(both(), &["again", "pages", "m-1", "--in", "outbox"]).await;
        assert_eq!(wrong.code(), 1);
        assert!(wrong.err().contains("no message of that queue"));
        let again = run(both(), &["again", "mail", "m-1", "--in", "outbox"]).await;
        assert_eq!(again.out(), "mail m-1 is tried again\n");
        assert_eq!(outbox.relay(&sender).await.unwrap().sent, 1);
    }

    #[tokio::test]
    async fn a_command_line_that_names_no_message_or_no_queue_is_refused() {
        let (_, table, _) = laid().await;
        for args in [
            &["again", "mail"][..],
            &["again", "mail", "a", "--all"],
            &["again", "nowhere", "a"],
            &["again", "mail", "a b"],
            &["forget", "mail"],
            &["list", "--most", "0"],
            &["list", "--most", "1001"],
            &["list", "--queue", "nowhere"],
        ] {
            assert_eq!(run(of(&table), args).await.code(), 2, "{args:?}");
        }
        let most = run(of(&table), &["list", "--most", "1000"]).await;
        assert_eq!(most.code(), 0, "{}", most.err());
        // A queue two tables keep messages of is named once.
        let (_, _, outbox) = laid().await;
        let both = of(&table).outbox(outbox, [name("mail")]);
        let help = run(both, &["again", "--help"]).await;
        assert!(help.out().contains("[possible values: mail, pages]"));
        let help = run(of(&table), &["list", "--help"]).await;
        assert!(help.out().contains("[default: 20]"), "{}", help.out());
    }

    #[tokio::test]
    async fn a_database_that_fails_says_why() {
        let sqlite = Arc::new(SqliteSql::in_memory().unwrap());
        let minute = Duration::from_mins(1);
        // Its table was never laid out.
        let table = SqlQueue::new(sqlite, StoppedClock::default(), minute).unwrap();
        let table = Arc::new(table);
        for args in [
            &["list"][..],
            &["again", "mail", "a"],
            &["again", "mail", "--all"],
            &["forget", "mail", "a", "--yes"],
        ] {
            let failed = run(of(&table), args).await;
            assert_eq!(failed.code(), 1, "{args:?}");
            assert!(
                failed.err().contains("lunarlight_queue"),
                "{}",
                failed.err()
            );
            assert_eq!(failed.out(), "");
        }
    }
}
