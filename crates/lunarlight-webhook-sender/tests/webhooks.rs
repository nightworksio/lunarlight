//! Webhooks over SQLite, a client that answers what each test scripted and
//! a resolver that says where each name leads: what is sent, to whom, how
//! often, and what is written down of it.

#[cfg(test)]
mod webhooks {
    use std::sync::Arc;
    use std::time::Duration;

    use lunarlight_backoff::Backoff;
    use lunarlight_clock::Clock as _;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_egress::{Egress, Outward, Policy};
    use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
    use lunarlight_json::{New, Node};
    use lunarlight_pace::WorkError;
    use lunarlight_queue::{AsideKind, Envelope, Message, MessageId, Outgoing, Tries, Unfit};
    use lunarlight_rand::Undrawn;
    use lunarlight_secret::Secret;
    use lunarlight_store::{Answer, Dialect, Sql as _, Statement, StoreError};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::{
        FakeRandom, FakeResolver, FakeSubscribers, ScriptedHttp, ScriptedSql, StoppedClock,
        answered,
    };
    use lunarlight_webhook::vendors::STANDARD_WEBHOOKS;
    use lunarlight_webhook::{Keys, verify};
    use lunarlight_webhook_sender::{
        Notice, OffKind, PolicyError, Ran, RecordState, Rule, RunError, Subscriber, SubscriberId,
        TRIES, Unsignable, Webhooks, signing_key,
    };

    /// An address out on the internet with no host of anyone's behind it.
    const OUT: [u8; 4] = [192, 88, 99, 10];

    const ONE: &str = "https://one.out-there/T0/hunter2";
    const TWO: &str = "https://two.out-there/hooks";

    /// Something that happened, which says nothing more.
    struct Placed;

    impl Message for Placed {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::Null)
        }

        fn read(_: Node<'_>) -> Result<Self, Unfit> {
            Ok(Self)
        }
    }

    fn event(id: &str) -> Outgoing {
        let placed = Envelope::new("https://shop.example/orders", "example.shop.order.placed");
        let id = MessageId::new(id).unwrap();
        placed.unwrap().outgoing(id, &Placed).unwrap()
    }

    fn to(id: &str) -> SubscriberId {
        SubscriberId::new(id).unwrap()
    }

    fn key(seed: u64) -> Secret<String> {
        signing_key(&FakeRandom::seeded(seed)).unwrap()
    }

    fn answer(status: u16) -> Response {
        Response::new(status, Headers::new(), "said")
    }

    /// The subscribers `one` and `two`.
    fn both() -> FakeSubscribers {
        FakeSubscribers::default()
            .with(to("one"), Subscriber::new(ONE, key(1)))
            .with(to("two"), Subscriber::new(TWO, key(2)))
    }

    /// A resolver that has both lead out.
    fn out() -> FakeResolver {
        FakeResolver::default()
            .with("one.out-there", [OUT])
            .with("two.out-there", [OUT])
    }

    type Over<'a, H> =
        Webhooks<&'a FakeSubscribers, H, FakeResolver, &'a SqliteSql, StoppedClock, Undrawn>;

    /// The webhooks of `subscribers` in `sqlite`, by `clock`, sent through
    /// `http`, laid out, each delivery tried three times, a minute apart at
    /// first.
    async fn over<'a, H: Http>(
        sqlite: &'a SqliteSql,
        clock: &StoppedClock,
        subscribers: &'a FakeSubscribers,
        http: H,
        resolver: FakeResolver,
    ) -> Over<'a, H> {
        let client = Egress::new(http, resolver, Policy::STANDARD);
        let webhooks = Webhooks::new(subscribers, client, sqlite, clock.clone(), Undrawn).unwrap();
        let webhooks = webhooks.tries(Tries {
            attempts: 3,
            backoff: Backoff::new(Duration::from_mins(1), Duration::from_mins(10)),
            ..TRIES
        });
        webhooks.lay_out().await.unwrap();
        webhooks
    }

    /// Writes the event `id` for each of `subscribers`.
    async fn write<H: Http>(
        sqlite: &SqliteSql,
        webhooks: &Over<'_, H>,
        subscribers: &[&str],
        id: &str,
    ) {
        let subscribers: Vec<SubscriberId> = subscribers.iter().map(|one| to(one)).collect();
        let statements = webhooks.statements(&subscribers, &event(id)).unwrap();
        assert_eq!(statements.len(), subscribers.len());
        sqlite.transaction(statements).await.unwrap();
    }

    fn header(request: &Request, name: &str) -> Option<String> {
        let value = request.headers.get(name);
        value.map(|value| value.expose().to_string())
    }

    #[tokio::test]
    async fn an_event_is_sent_signed_to_each_and_a_record_is_kept() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let http = ScriptedHttp::default()
            .answering(Method::Post, ONE, answer(200))
            .answering(Method::Post, TWO, answer(204));
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        assert_eq!(webhooks.lay_out().await.unwrap(), 0, "it is laid out once");
        write(&sqlite, &webhooks, &["one", "two"], "e-1").await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        let ran = webhooks.run().await.unwrap();
        let taken = Ran {
            taken: 2,
            ..Ran::default()
        };
        assert_eq!(ran, taken, "an event written twice is sent once");
        assert_eq!(webhooks.run().await, Ok(Ran::default()));

        let sent = http.sent();
        for request in &sent {
            assert_eq!(request.method, Method::Post);
            assert_eq!(header(request, "webhook-id").as_deref(), Some("e-1"));
            assert_eq!(request.body, event("e-1").envelope().into_bytes());
            assert_eq!(
                header(request, "content-type").as_deref(),
                Some("application/cloudevents+json; charset=utf-8")
            );
            assert_eq!(
                header(request, "user-agent").as_deref(),
                Some("lunarlight-webhook-sender")
            );
            assert_eq!(request.most, Some(16 * 1024));
            assert_eq!(
                request.addresses,
                Some(vec![OUT.into()]),
                "checked and held"
            );
        }
        let one = sent
            .iter()
            .find(|request| request.url.expose().as_str() == ONE);
        let one = one.unwrap();
        let (verifier, keys) = (RustCrypto::verifying(), Keys::from(key(1)));
        let checked = verify(
            &verifier,
            &STANDARD_WEBHOOKS,
            &one.headers,
            &one.body,
            &keys,
            &clock,
        );
        assert!(checked.await.is_ok());

        let records = webhooks.records(&to("one"), 9).await.unwrap();
        assert_eq!(records.len(), 1);
        let record = &records[0];
        assert_eq!(
            (record.id().as_str(), record.state()),
            ("e-1", RecordState::Taken)
        );
        assert_eq!((record.attempts(), record.status()), (1, Some(200)));
        assert_eq!((record.said(), record.answer()), (None, Some("said")));
        assert_eq!(record.at_ms(), clock.now().as_millisecond());
        assert_eq!(subscribers.told().len(), 0);
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn an_event_is_sent_once_however_long_after_it_is_written_again() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let http = ScriptedHttp::default()
            .answering(Method::Post, ONE, answer(200))
            .answering(Method::Post, ONE, answer(200));
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        for id in ["e-1", "e-2"] {
            clock.advance(Duration::from_hours(24 * 90));
            write(&sqlite, &webhooks, &["one"], id).await;
            assert_eq!(webhooks.run().await.unwrap().taken, 1, "{id}");
        }
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        assert_eq!(webhooks.run().await, Ok(Ran::default()));
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn one_that_is_slow_holds_up_no_other() {
        /// Answers `one` only once `two` was asked.
        #[derive(Clone, Default)]
        struct Waiting(Arc<tokio::sync::Notify>);

        impl Http for Waiting {
            async fn send(&self, request: Request) -> Result<Response, HttpError> {
                if request.url.expose().as_str() == ONE {
                    self.0.notified().await;
                } else {
                    self.0.notify_one();
                }
                Ok(Response::new(200, Headers::new(), ""))
            }
        }

        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let webhooks = over(&sqlite, &clock, &subscribers, Waiting::default(), out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        clock.advance(Duration::from_secs(1));
        write(&sqlite, &webhooks, &["two"], "e-1").await;
        let ran = tokio::time::timeout(Duration::from_secs(20), webhooks.run()).await;
        assert_eq!(ran.unwrap().unwrap().taken, 2);
    }

    #[tokio::test]
    async fn one_that_is_down_is_asked_once_and_rests_and_then_is_given_up() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let mut http = ScriptedHttp::default()
            .failing(Method::Post, ONE, UnansweredKind::TimedOut)
            .answering(Method::Post, TWO, answer(200))
            .answering(Method::Post, TWO, answer(200));
        for _ in 0..5 {
            http = http.answering(Method::Post, ONE, answer(503));
        }
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["one", "two"], "e-1").await;
        clock.advance(Duration::from_secs(1));
        write(&sqlite, &webhooks, &["one", "two"], "e-2").await;
        let ran = webhooks.run().await.unwrap();
        assert_eq!((ran.taken, ran.again, ran.more), (2, 1, false));
        assert_eq!(http.sent().len(), 3, "one request finds out it is down");

        // It rests half a minute after its first failure.
        clock.advance(Duration::from_secs(29));
        assert_eq!(webhooks.run().await, Ok(Ran::default()));
        clock.advance(Duration::from_secs(1));
        assert_eq!(webhooks.run().await.unwrap().again, 1, "e-2, for its first");
        // And a whole one after its second, when both are due.
        clock.advance(Duration::from_secs(59));
        assert_eq!(webhooks.run().await, Ok(Ran::default()));
        let mut tries = 2;
        for _ in 0..100 {
            clock.advance(Duration::from_mins(1));
            let ran = webhooks.run().await.unwrap();
            tries += ran.again + ran.given_up;
        }
        assert_eq!(tries, 6, "each was tried three times");
        let records = webhooks.records(&to("one"), 9).await.unwrap();
        for record in &records {
            assert_eq!(
                (record.state(), record.attempts()),
                (RecordState::GivenUp, 3)
            );
            assert_eq!(record.said(), Some("it was answered 503"));
        }
        let given_up = subscribers.told();
        assert_eq!(given_up.len(), 2);
        for notice in given_up {
            assert!(matches!(
                notice,
                Notice::GivenUp { subscriber, aside, .. }
                    if subscriber == to("one") && aside.kind() == AsideKind::Spent
            ));
        }
        let ids: Vec<String> = http
            .sent()
            .iter()
            .filter(|request| request.url.expose().as_str() == ONE)
            .filter_map(|request| header(request, "webhook-id"))
            .collect();
        assert_eq!(
            ids.iter().filter(|id| *id == "e-1").count(),
            3,
            "one id each"
        );
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn an_answer_that_is_no_yes_holds_up_only_its_own_event() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let busy = Headers::received([("Retry-After", "7200")]);
        let http = ScriptedHttp::default()
            .answering(Method::Post, ONE, answer(400))
            .answering(Method::Post, ONE, answer(200))
            .answering(Method::Post, ONE, Response::new(429, busy, ""))
            .answering(Method::Post, ONE, answer(200));
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        clock.advance(Duration::from_secs(1));
        write(&sqlite, &webhooks, &["one"], "e-2").await;
        let ran = webhooks.run().await.unwrap();
        assert_eq!((ran.again, ran.taken), (1, 1), "the next went on at once");
        clock.advance(Duration::from_mins(1));
        assert_eq!(webhooks.run().await.unwrap().again, 1);
        // What it asked for is waited, by what was written since as well.
        clock.advance(Duration::from_secs(7_199));
        assert_eq!(webhooks.run().await, Ok(Ran::default()));
        clock.advance(Duration::from_secs(1));
        assert_eq!(webhooks.run().await.unwrap().taken, 1);
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn a_short_wait_that_is_named_shortens_no_wait_of_the_tries() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let mut http = ScriptedHttp::default();
        for _ in 0..3 {
            let soon = Headers::received([("Retry-After", "1")]);
            http = http.answering(Method::Post, ONE, Response::new(503, soon, ""));
        }
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        clock.advance(Duration::from_secs(1));
        write(&sqlite, &webhooks, &["one"], "e-2").await;
        // It rests half a minute after its first failure.
        assert_eq!(webhooks.run().await.unwrap().again, 1);
        clock.advance(Duration::from_secs(29));
        assert_eq!(webhooks.run().await, Ok(Ran::default()));
        clock.advance(Duration::from_secs(1));
        assert_eq!(webhooks.run().await.unwrap().again, 1, "e-2, for its first");
        // And a whole one after its second, when both are due.
        clock.advance(Duration::from_secs(59));
        assert_eq!(webhooks.run().await, Ok(Ran::default()));
        clock.advance(Duration::from_secs(1));
        assert_eq!(webhooks.run().await.unwrap().again, 1, "one finds it down");
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn a_wait_longer_than_any_is_given_up_and_the_rest_waits_half_a_day() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let year = Headers::received([("Retry-After", "31536000")]);
        let http = ScriptedHttp::default()
            .answering(Method::Post, ONE, Response::new(503, year, ""))
            .answering(Method::Post, ONE, answer(200));
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        clock.advance(Duration::from_secs(1));
        write(&sqlite, &webhooks, &["one"], "e-2").await;
        assert_eq!(webhooks.run().await.unwrap().given_up, 1);
        clock.advance(Duration::from_secs(12 * 60 * 60 - 1));
        assert_eq!(webhooks.run().await, Ok(Ran::default()));
        clock.advance(Duration::from_secs(1));
        assert_eq!(webhooks.run().await.unwrap().taken, 1);
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn no_webhook_leads_into_the_network() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let inside = [
            ("name", "https://inside.out-there/"),
            ("address", "https://10.0.0.5/"),
            ("metadata", "https://169.254.169.254/latest"),
            ("local", "https://localhost/"),
            ("clear", "http://one.out-there/"),
            ("nowhere", "one.out-there"),
        ];
        let mut subscribers = FakeSubscribers::default();
        for (id, address) in inside {
            subscribers = subscribers.with(to(id), Subscriber::new(address, key(1)));
        }
        let http = ScriptedHttp::default();
        let resolver = out().with("inside.out-there", [[10, 0, 0, 5]]);
        let webhooks = over(&sqlite, &clock, &subscribers, &http, resolver).await;
        let ids: Vec<&str> = inside.iter().map(|(id, _)| *id).collect();
        write(&sqlite, &webhooks, &ids, "e-1").await;
        assert_eq!(webhooks.run().await.unwrap().given_up, 6);
        assert_eq!(http.sent().len(), 0, "nothing reached the client");
        let said = webhooks.records(&to("name"), 1).await.unwrap();
        assert_eq!(said[0].said(), Some("it was not answered: refused"));
        let said = webhooks.records(&to("clear"), 1).await.unwrap();
        assert_eq!(
            said[0].said(),
            Some("its subscriber's address is no https URL")
        );
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn a_redirect_is_not_followed() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let moved = Headers::received([("Location", "https://10.0.0.5/")]);
        let http =
            ScriptedHttp::default().answering(Method::Post, ONE, Response::new(307, moved, ""));
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        assert_eq!(webhooks.run().await.unwrap().again, 1);
        assert_eq!(http.sent().len(), 1);
        http.finish().unwrap();
    }

    #[test]
    fn a_client_that_lets_a_webhook_in_is_refused() {
        let subscribers = both();
        let http = ScriptedHttp::default();
        let sql = ScriptedSql::new(Dialect::Sqlite);
        for (outward, unheld) in [
            (Outward::InternalAllowed, PolicyError::Inward),
            (Outward::NamesUnchecked, PolicyError::Unchecked),
        ] {
            let client = Egress::new(&http, out(), Policy::STANDARD.outward(outward));
            let made = Webhooks::new(&subscribers, client, &sql, StoppedClock::default(), Undrawn);
            assert_eq!(made.unwrap_err(), unheld);
        }
        let hosted = Policy::STANDARD.outward(Outward::NamesUnchecked);
        let hosted = Egress::hosted(&http, hosted).unwrap();
        let clock = StoppedClock::default();
        assert!(Webhooks::new(&subscribers, hosted, &sql, clock, Undrawn).is_ok());
        http.finish().unwrap();
        sql.finish().unwrap();
    }

    #[tokio::test]
    async fn one_that_says_it_is_gone_is_switched_off_until_it_is_on_again() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let http = ScriptedHttp::default()
            .answering(Method::Post, ONE, answer(410))
            .answering(Method::Post, ONE, answer(200))
            .answering(Method::Post, ONE, answer(200));
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        clock.advance(Duration::from_secs(1));
        write(&sqlite, &webhooks, &["one"], "e-2").await;
        assert_eq!(webhooks.switched_off(&to("one")).await, Ok(None));
        let ran = webhooks.run().await.unwrap();
        assert_eq!(
            (ran.given_up, ran.unsent),
            (1, 0),
            "nothing more in that run"
        );
        assert_eq!(
            webhooks.switched_off(&to("one")).await,
            Ok(Some(OffKind::Gone))
        );
        let told = subscribers.told();
        assert_eq!(told.len(), 2);
        assert!(matches!(&told[0], Notice::GivenUp { delivery, .. } if delivery.as_str() == "e-1"));
        let off = Notice::SwitchedOff {
            subscriber: to("one"),
            why: OffKind::Gone,
        };
        assert_eq!(told[1], off);

        // What waits is set aside unsent, and sent once it is on again.
        clock.advance(Duration::from_secs(1));
        assert_eq!(webhooks.run().await.unwrap().unsent, 1);
        assert_eq!(http.sent().len(), 1);
        let records = webhooks.records(&to("one"), 1).await.unwrap();
        assert_eq!(records[0].state(), RecordState::Unsent);
        assert_eq!(records[0].said(), Some("its subscriber is switched off"));
        assert_eq!(webhooks.switch_on(&to("one")).await, Ok(true));
        assert_eq!(webhooks.switch_on(&to("one")).await, Ok(false));
        let first = MessageId::new("e-1").unwrap();
        assert_eq!(webhooks.resend(&to("one"), &first).await, Ok(true));
        assert_eq!(webhooks.resend(&to("one"), &first).await, Ok(false));
        assert_eq!(webhooks.run().await.unwrap().taken, 1);
        assert_eq!(webhooks.resend_all(&to("one")).await, Ok(1));
        assert_eq!(webhooks.run().await.unwrap().taken, 1);
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn one_that_keeps_failing_is_switched_off_by_the_rule_and_told_of_once() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let mut http = ScriptedHttp::default().answering(Method::Post, ONE, answer(400));
        http = http.answering(Method::Post, ONE, answer(200));
        for _ in 0..3 {
            http = http.answering(Method::Post, ONE, answer(400));
        }
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        let webhooks = webhooks.rule(Rule {
            failures: 3,
            over: Duration::from_secs(20),
        });
        let mut offs = Vec::new();
        for id in ["e-1", "e-2", "e-3", "e-4", "e-5"] {
            write(&sqlite, &webhooks, &["one"], id).await;
            webhooks.run().await.unwrap();
            offs.push(webhooks.switched_off(&to("one")).await.unwrap());
            clock.advance(Duration::from_secs(10));
        }
        // The one it took ended the row, so three more had to fail.
        assert_eq!(offs, [None, None, None, None, Some(OffKind::Failing)]);
        let off = Notice::SwitchedOff {
            subscriber: to("one"),
            why: OffKind::Failing,
        };
        assert_eq!(subscribers.told(), [off]);
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn a_failure_another_run_was_waiting_for_tells_of_no_second_switch() {
        /// Has the subscriber switched off by another run before it answers.
        struct Meanwhile<'a>(&'a SqliteSql);

        impl Http for Meanwhile<'_> {
            async fn send(&self, _: Request) -> Result<Response, HttpError> {
                let off = "INSERT INTO lunarlight_webhook_standing (subscriber, failures, since, switched_off) VALUES ('one', 1, 0, 'gone')";
                let off = Statement::change(off, Vec::new());
                self.0.transaction(vec![off]).await.unwrap();
                Ok(Response::new(410, Headers::new(), ""))
            }
        }

        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let webhooks = over(&sqlite, &clock, &subscribers, Meanwhile(&sqlite), out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        clock.advance(Duration::from_secs(1));
        write(&sqlite, &webhooks, &["one"], "e-2").await;
        let ran = webhooks.run().await.unwrap();
        assert_eq!((ran.given_up, ran.unsent), (1, 0), "it rests all the same");
        assert_eq!(subscribers.told().len(), 1, "the delivery, and no switch");
    }

    #[tokio::test]
    async fn what_waits_for_one_the_application_has_no_more_is_let_go_of() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let http = ScriptedHttp::default();
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["three"], "e-1").await;
        assert_eq!(webhooks.run().await.unwrap().unsent, 1);
        assert_eq!(webhooks.resend_all(&to("three")).await, Ok(0));
        let records = webhooks.records(&to("three"), 9).await.unwrap();
        assert_eq!(
            records[0].said(),
            Some("the application has no such subscriber")
        );
        assert_eq!(subscribers.told().len(), 0);

        // Its record and its id are let go of once they are old enough.
        clock.advance(Duration::from_secs(60));
        assert_eq!(
            webhooks.forget(&to("three"), Duration::from_secs(60)).await,
            Ok(0)
        );
        clock.advance(Duration::from_millis(1));
        assert_eq!(webhooks.forget(&to("three"), Duration::MAX).await, Ok(0));
        assert_eq!(
            webhooks.forget(&to("three"), Duration::from_secs(60)).await,
            Ok(1)
        );
        write(&sqlite, &webhooks, &["three"], "e-1").await;
        assert_eq!(webhooks.run().await.unwrap().unsent, 1);
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn a_record_of_one_that_is_tried_again_stays() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let http = ScriptedHttp::default().answering(Method::Post, ONE, answer(404));
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        webhooks.run().await.unwrap();
        clock.advance(Duration::from_secs(9));
        assert_eq!(webhooks.forget(&to("one"), Duration::ZERO).await, Ok(0));
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn a_delivery_given_up_on_is_let_go_of_by_hand() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let clock = StoppedClock::default();
        let unkeyed = Subscriber::new(ONE, Secret::new("no key!"));
        let subscribers = FakeSubscribers::default().with(to("one"), unkeyed);
        let http = ScriptedHttp::default();
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        assert_eq!(webhooks.run().await.unwrap().given_up, 1);
        let records = webhooks.records(&to("one"), 9).await.unwrap();
        assert_eq!(records[0].said(), Some("the key cannot be used"));
        let id = MessageId::new("e-1").unwrap();
        assert_eq!(webhooks.discard(&to("one"), &id).await, Ok(true));
        assert_eq!(webhooks.discard(&to("one"), &id).await, Ok(false));
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn a_last_try_that_stopped_half_way_is_given_up_unsent() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let http = ScriptedHttp::default();
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        write(&sqlite, &webhooks, &["one"], "e-1").await;
        let stopped = Statement::change("UPDATE lunarlight_queue SET attempts = 3", Vec::new());
        sqlite.transaction(vec![stopped]).await.unwrap();
        assert_eq!(webhooks.run().await.unwrap().given_up, 1);
        let records = webhooks.records(&to("one"), 9).await.unwrap();
        assert_eq!(
            records[0].said(),
            Some("its last try, 3 of 3, stopped without an answer")
        );
        assert_eq!(records[0].state(), RecordState::GivenUp);
        let told = subscribers.told();
        assert!(
            matches!(&told[..], [Notice::GivenUp { aside, .. }] if aside.kind() == AsideKind::Lapsed)
        );
        assert_eq!(webhooks.resend_all(&to("one")).await, Ok(1), "it is kept");
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn an_application_that_could_not_be_told_is_told_again() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let http = ScriptedHttp::default()
            .answering(Method::Post, TWO, answer(200))
            .answering(Method::Post, ONE, answer(410))
            .answering(Method::Post, ONE, answer(410));
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        let webhooks = webhooks.at_once(1);
        write(&sqlite, &webhooks, &["one", "two"], "e-1").await;
        subscribers.fail_next(WorkError::again("busy"));
        let failed = webhooks.run().await.unwrap_err();
        assert_eq!(failed, RunError::Subscribers(WorkError::again("busy")));
        assert_eq!(http.sent().len(), 1, "the other subscriber was seen to");
        subscribers.fail_next_notice(WorkError::again("busy"));
        assert!(webhooks.run().await.is_err());
        assert_eq!(
            http.sent().len(),
            2,
            "no try was spent on the first failure"
        );
        assert_eq!(webhooks.switched_off(&to("one")).await, Ok(None));
        // Its claim runs out, a minute after its request could have ended.
        clock.advance(Duration::from_secs(99));
        assert_eq!(webhooks.run().await, Ok(Ran::default()));
        clock.advance(Duration::from_secs(1));
        assert_eq!(webhooks.run().await.unwrap().given_up, 1);
        assert_eq!(subscribers.told().len(), 2);
        http.finish().unwrap();
    }

    #[tokio::test]
    async fn a_run_begins_nothing_after_its_time_and_says_more_is_due() {
        /// Takes ten seconds to answer `one`, and twenty to tell `two` that
        /// it is down.
        struct Slow(StoppedClock);

        impl Http for Slow {
            fn send(
                &self,
                request: Request,
            ) -> impl Future<Output = Result<Response, HttpError>> + Send {
                let one = request.url.expose().as_str() == ONE;
                let (seconds, status) = if one { (10, 200) } else { (20, 503) };
                self.0.advance(Duration::from_secs(seconds));
                std::future::ready(Ok(Response::new(status, Headers::new(), "")))
            }
        }

        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let webhooks = over(&sqlite, &clock, &subscribers, Slow(clock.clone()), out()).await;
        let webhooks = webhooks.at_once(1);
        for id in ["e-1", "e-2", "e-3"] {
            write(&sqlite, &webhooks, &["one"], id).await;
        }
        clock.advance(Duration::from_secs(1));
        write(&sqlite, &webhooks, &["two"], "e-1").await;
        let ran = webhooks.run().await.unwrap();
        assert_eq!((ran.taken, ran.more), (2, true), "twenty seconds");
        let took = webhooks.records(&to("one"), 1).await.unwrap()[0].took();
        assert_eq!(took, Duration::from_secs(10));
        assert_eq!(webhooks.records(&to("two"), 9).await.unwrap().len(), 0);
        // `one`, which waited longest, and then `two`.
        let ran = webhooks.run().await.unwrap();
        assert_eq!((ran.taken, ran.again, ran.more), (1, 1, false));

        clock.advance(Duration::from_mins(5));
        write(&sqlite, &webhooks, &["one"], "e-4").await;
        let ran = webhooks.run().await.unwrap();
        let first_alone = (ran.taken, ran.again, ran.more);
        assert_eq!(first_alone, (0, 1, true), "one was not begun");
    }

    #[tokio::test]
    async fn one_subscriber_has_a_hundred_of_a_run() {
        let sqlite = SqliteSql::in_memory().unwrap();
        let (clock, subscribers) = (StoppedClock::default(), both());
        let mut http = ScriptedHttp::default();
        for _ in 0..100 {
            http = http.answering(Method::Post, ONE, answer(200));
        }
        let webhooks = over(&sqlite, &clock, &subscribers, &http, out()).await;
        for id in 0..101 {
            write(&sqlite, &webhooks, &["one"], &format!("e-{id}")).await;
        }
        let ran = webhooks.run().await.unwrap();
        assert_eq!((ran.taken, ran.more), (100, true));
        http.finish().unwrap();
    }

    const DUE: &str = "SELECT queue FROM lunarlight_queue WHERE queue >= ?1 AND queue < ?2 AND state = 'waiting' AND visible_at <= ?3 GROUP BY queue ORDER BY MIN(visible_at), queue LIMIT ?4";

    #[test]
    fn a_thousand_subscribers_due_say_more_may_be() {
        for (rows, more) in [(999, false), (1_000, true)] {
            // The queue of no subscriber, for which nothing is asked.
            let rows = vec![vec!["webhooks-to-".into()]; rows];
            let sql = ScriptedSql::new(Dialect::Sqlite).answering([(DUE, Answer::rows(rows))]);
            let (http, subscribers) = (ScriptedHttp::default(), both());
            let client = Egress::new(&http, out(), Policy::STANDARD);
            let clock = StoppedClock::default();
            let webhooks = Webhooks::new(&subscribers, client, &sql, clock, Undrawn).unwrap();
            assert_eq!(answered(webhooks.run()).unwrap().unwrap().more, more);
            assert_eq!(sql.sent()[0][0].params[3], 1_000.into());
            http.finish().unwrap();
            sql.finish().unwrap();
        }
    }

    #[test]
    fn a_database_that_is_away_ends_the_run_and_nothing_is_shown_of_what_it_holds() {
        let away = StoreError::unavailable("away");
        let sql = ScriptedSql::new(Dialect::Sqlite).failing([DUE], away.clone());
        let (http, subscribers) = (ScriptedHttp::default(), both());
        let client = Egress::new(&http, out(), Policy::STANDARD);
        let clock = StoppedClock::default();
        let webhooks = Webhooks::new(&subscribers, client, &sql, clock, Undrawn).unwrap();
        assert_eq!(
            answered(webhooks.run()).unwrap(),
            Err(RunError::Store(away))
        );
        let shown = format!("{webhooks:?}");
        assert!(shown.starts_with("Webhooks { tries: ") && shown.ends_with("places: 16, .. }"));
        assert!(!shown.contains("hunter2"));
        let refused = webhooks.statements([&to("one")], &event("e.1"));
        assert_eq!(refused, Err(Unsignable));
        assert_eq!(Unsignable.kind(), "unsignable");
        assert!(Unsignable.to_string().contains("a full stop"));
        http.finish().unwrap();
        sql.finish().unwrap();
    }
}
