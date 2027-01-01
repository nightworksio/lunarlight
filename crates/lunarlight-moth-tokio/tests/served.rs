//! A native process served for real, on a listener of this machine: a
//! client of HTTP/1.1 and one of HTTP/2, a body past the limit, the
//! requests under way as it stops, an application that does not start, its
//! health and its meter's scrape, and the queues it polls, over SQLite and,
//! where a server is given, Postgres.

#[cfg(test)]
mod served {
    use std::future::{Future, poll_fn};
    use std::io;
    use std::net::SocketAddr;
    use std::num::{NonZeroU32, NonZeroUsize};
    use std::pin::pin;
    use std::time::{Duration, UNIX_EPOCH};

    use http::{HeaderMap, Request, StatusCode, Version};
    use hyper::body::{Body as _, Incoming};
    use hyper_util::rt::{TokioExecutor, TokioIo};
    use lunarlight_clock::{SystemClock, Timestamp};
    use lunarlight_crypto::SharedKey;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::proxy::Forwarding;
    use lunarlight_http::{HostName, Listening};
    use lunarlight_ledger::Ledger;
    use lunarlight_moth::doctor::{Check, Finding};
    use lunarlight_moth::{
        App, Body, Fails, Feature, Health, Later, Leave, Limits, Line, Peer, RateLimits, Refusal,
        TrustedProxies, Wake,
    };
    use lunarlight_moth_auth::{AppAuth, Bearer};
    use lunarlight_moth_otel::{AppOtel as _, Metering, Temporality};
    use lunarlight_moth_queue::AppQueues as _;
    use lunarlight_moth_tokio::{Backend, Config, DATABASE_URL, Host, HostError, Protocols};
    use lunarlight_queue::{
        Consumer, Envelope, Failure, MessageId, Outbox, Queue, QueueName, Received, Sender as _,
    };
    use lunarlight_rand::{SystemRandom, Undrawn};
    use lunarlight_redact::Redactor;
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_signin::Bearers;
    use lunarlight_sql::{Bound, Database};
    use lunarlight_store::{Answer, Dialect, Kv, Limit, Limiter, Rate, Sql as _, Statement, Value};
    use lunarlight_testkit::{FakeSender, FakeSubscribers};
    use lunarlight_token::{Keys, Mint, Signing};
    use lunarlight_webhook_sender::{
        OffKind, Record, RecordState, Rule, Subscriber, SubscriberId, Webhooks,
    };
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::{mpsc, oneshot, watch};
    use tokio::time::timeout;

    /// The longest a test waits for an answer before it fails, rather than
    /// waiting for ever on a server that never answers.
    const PATIENCE: Duration = Duration::from_secs(10);

    /// A process over `backend`, which writes what it says of itself to the
    /// channel it answers with.
    async fn opened(backend: Backend) -> (Host, mpsc::UnboundedReceiver<String>) {
        configured(Config::new(backend)).await
    }

    /// The same, over a database in memory, of clients that may speak
    /// HTTP/2.
    async fn speaking_both() -> (Host, mpsc::UnboundedReceiver<String>) {
        let mut config = Config::new(Backend::Memory);
        config.connections.protocols = Protocols::OneAndTwo {
            streams: NonZeroU32::MIN,
        };
        configured(config).await
    }

    /// The process `config` describes, its notes sent to the channel.
    async fn configured(mut config: Config) -> (Host, mpsc::UnboundedReceiver<String>) {
        config.grace = Duration::from_secs(5);
        let (sender, said) = mpsc::unbounded_channel();
        let host = Host::open(config).await.unwrap().notes(move |line: &Line| {
            sender.send(line.to_string()).ok();
        });
        (host, said)
    }

    /// Serves `app` on `host` while `client` asks it, on a listener of this
    /// machine, and stops it once the client is done: what the client
    /// answered, and what serving came to.
    async fn served<C, F, Fut, T>(host: Host, app: App<C>, client: F) -> (T, Result<(), HostError>)
    where
        C: Send + Sync + 'static,
        F: FnOnce(SocketAddr) -> Fut,
        Fut: Future<Output = T>,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        // On the heap, so that no test holds the whole server in its own future.
        let serving = Box::pin(host.serve_on(app, listener, async {
            stopped.await.ok();
        }));
        let asking = async {
            let answered = timeout(PATIENCE, client(address)).await.unwrap();
            stop.send(()).ok();
            answered
        };
        let (served, answered) = tokio::join!(serving, asking);
        (answered, served)
    }

    /// A response's head and its body, read whole.
    struct Answered {
        status: StatusCode,
        version: Version,
        headers: HeaderMap,
        body: Vec<u8>,
    }

    /// The bytes of `body`, read whole.
    async fn collected(body: Incoming) -> Vec<u8> {
        let mut body = pin!(body);
        let mut bytes = Vec::new();
        while let Some(frame) = poll_fn(|context| body.as_mut().poll_frame(context)).await {
            if let Ok(data) = frame.unwrap().into_data() {
                bytes.extend_from_slice(&data);
            }
        }
        bytes
    }

    /// What `response` answered.
    async fn answered(response: http::Response<Incoming>) -> Answered {
        let (parts, body) = response.into_parts();
        Answered {
            status: parts.status,
            version: parts.version,
            headers: parts.headers,
            body: collected(body).await,
        }
    }

    /// The answer to `request`, sent in HTTP/1.1 on a connection of its own.
    async fn http1(address: SocketAddr, request: Request<String>) -> Answered {
        let stream = TcpStream::connect(address).await.unwrap();
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .unwrap();
        tokio::spawn(connection);
        answered(sender.send_request(request).await.unwrap()).await
    }

    /// The answer to `request`, sent in HTTP/2 with no upgrade asked for, on a
    /// connection of its own.
    async fn http2(address: SocketAddr, request: Request<String>) -> Answered {
        let stream = TcpStream::connect(address).await.unwrap();
        let (mut sender, connection) =
            hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(stream))
                .await
                .unwrap();
        tokio::spawn(connection);
        answered(sender.send_request(request).await.unwrap()).await
    }

    /// What the server writes to a connection on which `written` was sent,
    /// until it closes it.
    async fn raw(address: SocketAddr, written: &[u8]) -> String {
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream.write_all(written).await.unwrap();
        let mut read = Vec::new();
        stream.read_to_end(&mut read).await.unwrap();
        String::from_utf8_lossy(&read).into_owned()
    }

    /// An application that greets, echoes what it is sent, eight bytes at most,
    /// and answers late once `late` says so.
    fn greeter(late: watch::Receiver<bool>, entered: mpsc::UnboundedSender<()>) -> App<()> {
        App::new(())
            .limits(Limits::new().body(8))
            .get("/hello", || async { "hello" })
            .unwrap()
            .post("/echo", |body: Body| async move { body.0 })
            .unwrap()
            .get("/late", move || {
                let mut late = late.clone();
                entered.send(()).ok();
                async move {
                    late.wait_for(|answer| *answer).await.ok();
                    "late"
                }
            })
            .unwrap()
    }

    /// An application that greets, and never answers late.
    fn hello() -> App<()> {
        let (_, late) = watch::channel(false);
        let (entered, _) = mpsc::unbounded_channel();
        greeter(late, entered)
    }

    /// Every note `said` holds by now.
    fn notes(said: &mut mpsc::UnboundedReceiver<String>) -> Vec<String> {
        let mut notes = Vec::new();
        while let Ok(note) = said.try_recv() {
            notes.push(note);
        }
        notes
    }

    #[tokio::test]
    async fn two_clients_of_one_proxy_s_connection_are_each_themselves() {
        let mut config = Config::new(Backend::Memory);
        let here = "127.0.0.1".parse().unwrap();
        config.proxies = TrustedProxies::new(Forwarding::XForwardedFor, [here]).ok();
        let (host, _said) = configured(config).await;
        let client =
            |peer: Option<Peer>| async move { peer.map_or_else(String::new, Peer::subject) };
        let app = App::new(()).get("/client", client).unwrap();
        let asked = |client: &str, connection: &str| {
            format!(
                "GET /client HTTP/1.1\r\nHost: notes.example\r\nX-Forwarded-For: {client}\r\n\
                 Connection: {connection}\r\n\r\n"
            )
        };
        let both = asked("192.0.2.7", "keep-alive") + &asked("6.6.6.6, 192.0.2.8", "close");
        let (answers, served) = served(host, app, |address| async move {
            raw(address, both.as_bytes()).await
        })
        .await;
        served.unwrap();
        assert!(answers.contains("\r\n\r\n192.0.2.7HTTP/1.1"), "{answers}");
        assert!(answers.ends_with("\r\n\r\n192.0.2.8"), "{answers}");
    }

    #[tokio::test]
    async fn a_request_is_answered_in_http_1_1_and_in_http_2() {
        let (host, mut said) = speaking_both().await;
        let (logging, mut logged) = mpsc::unbounded_channel();
        let app = hello().log(move |line: &Line| {
            logging.send(line.time().is_some()).ok();
        });
        let (answers, served) = served(host, app, |address| async move {
            let get = Request::get("/hello")
                .header("host", "notes.example")
                .body(String::new())
                .unwrap();
            let first = http1(address, get).await;
            let get = Request::get(format!("http://{address}/hello"))
                .body(String::new())
                .unwrap();
            let second = http2(address, get).await;
            let post = Request::post("/echo")
                .header("host", "notes.example")
                .body("a body".to_owned())
                .unwrap();
            let echoed = http1(address, post).await;
            [first, second, echoed]
        })
        .await;
        served.unwrap();
        let [first, second, echoed] = answers;
        assert_eq!(first.status, StatusCode::OK);
        assert_eq!(first.version, Version::HTTP_11);
        assert_eq!(first.body, b"hello");
        assert_eq!(second.status, StatusCode::OK);
        assert_eq!(second.version, Version::HTTP_2);
        assert_eq!(second.body, b"hello");
        assert_eq!(echoed.body, b"a body");
        // The host hands the application this machine's source of random
        // bytes, so a request's id is drawn and not counted out.
        let id = first.headers.get("x-request-id").unwrap().to_str().unwrap();
        assert_eq!(id.len(), 32, "{id}");
        assert!(id.bytes().all(|byte| byte.is_ascii_hexdigit()), "{id}");
        // And its clock, which times what the application logs.
        assert_eq!(logged.recv().await, Some(true));
        let notes = notes(&mut said);
        assert!(
            notes
                .first()
                .unwrap()
                .starts_with("info listening on 127.0.0.1:"),
            "{notes:?}"
        );
        assert_eq!(notes.last().unwrap(), "info stopped", "{notes:?}");
    }

    #[tokio::test]
    async fn a_body_past_the_limit_is_refused_whether_it_is_announced_or_not() {
        let (host, _) = opened(Backend::Memory).await;
        let (answers, served) = served(host, hello(), |address| async move {
            let announced = Request::post("/echo")
                .header("host", "notes.example")
                .body("0123456789".to_owned())
                .unwrap();
            let announced = http1(address, announced).await;
            let chunked = raw(
                address,
                b"POST /echo HTTP/1.1\r\nHost: notes.example\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n5\r\n01234\r\n5\r\n56789\r\n0\r\n\r\n",
            )
            .await;
            // The body is announced and never sent: it is refused all the same,
            // without being waited for.
            let unsent = raw(
                address,
                b"POST /echo HTTP/1.1\r\nHost: notes.example\r\nContent-Length: 1000000\r\nConnection: close\r\n\r\n",
            )
            .await;
            (announced, chunked, unsent)
        })
        .await;
        served.unwrap();
        let (announced, chunked, unsent) = answers;
        assert_eq!(announced.status, StatusCode::PAYLOAD_TOO_LARGE);
        assert!(chunked.starts_with("HTTP/1.1 413 "), "{chunked}");
        assert!(unsent.starts_with("HTTP/1.1 413 "), "{unsent}");
    }

    #[tokio::test]
    async fn the_requests_under_way_when_it_stops_are_answered() {
        let (host, mut said) = opened(Backend::Memory).await;
        let (answer, late) = watch::channel(false);
        let (entered, mut entering) = mpsc::unbounded_channel();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let serving = host.serve_on(greeter(late, entered), listener, async {
            stopped.await.ok();
        });
        let asking = async {
            let get = Request::get("/late")
                .header("host", "notes.example")
                .body(String::new())
                .unwrap();
            let asked = tokio::spawn(http1(address, get));
            timeout(PATIENCE, entering.recv()).await.unwrap().unwrap();
            stop.send(()).ok();
            answer.send_replace(true);
            timeout(PATIENCE, asked).await.unwrap().unwrap()
        };
        let (served, answered) = tokio::join!(serving, asking);
        served.unwrap();
        assert_eq!(answered.status, StatusCode::OK);
        assert_eq!(answered.body, b"late");
        assert_eq!(notes(&mut said).last().unwrap(), "info stopped");
    }

    #[tokio::test]
    async fn an_application_that_does_not_start_is_not_served() {
        let (host, _) = opened(Backend::Memory).await;
        let app = hello().starting("migrations", async {
            Err::<(), _>(io::Error::other("the database refused"))
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let refused = host
            .serve_on(app, listener, std::future::pending())
            .await
            .unwrap_err();
        assert_eq!(refused.kind(), "start");
        assert!(TcpStream::connect(address).await.is_err());
    }

    #[tokio::test]
    async fn the_guards_hold_each_request_by_where_it_was_sent_and_the_client_that_sent_it() {
        let (host, _) = speaking_both().await;
        let kv = host.kv("limits");
        let laid = kv.clone();
        let limiter = Limiter::new(kv, host.clock(), vec!["limits".to_owned()]);
        let per_client = Limit::new("per-client", Rate::every(Duration::from_secs(60)).burst(2));
        let limits = RateLimits::new(limiter).limit(per_client, Fails::Closed, Peer::subject_of);
        let app = App::new(())
            .starting("kv", async move { laid.lay_out().await })
            .listening(Listening::here(80).named(HostName::new("notes.example").unwrap()))
            .rate_limits(limits)
            .get("/peer", |peer: Option<Peer>| async move {
                peer.map_or_else(String::new, Peer::subject)
            })
            .unwrap();
        let (answers, served) = served(host, app, |address| async move {
            let get = |host: &str| {
                Request::get("/peer")
                    .header("host", host)
                    .body(String::new())
                    .unwrap()
            };
            let rebound = http1(address, get("attacker.example")).await;
            let first = http1(address, get("notes.example")).await;
            // A client of HTTP/2 names where it sent a request in its
            // `:authority`, and in no `Host`.
            let absolute = Request::get("http://notes.example/peer")
                .body(String::new())
                .unwrap();
            let second = http2(address, absolute).await;
            let third = http1(address, get("notes.example")).await;
            [rebound, first, second, third]
        })
        .await;
        served.unwrap();
        let [rebound, first, second, third] = answers;
        // A name rebound to the process costs its client nothing.
        assert_eq!(rebound.status, StatusCode::MISDIRECTED_REQUEST);
        assert_eq!(first.status, StatusCode::OK);
        assert_eq!(first.body, b"127.0.0.1");
        assert_eq!(second.status, StatusCode::OK);
        assert_eq!(second.version, Version::HTTP_2);
        assert_eq!(third.status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(third.headers["retry-after"], "60");
    }

    use lunarlight_moth_hyper::testing::Errand;

    fn errands() -> QueueName {
        QueueName::new("errands").unwrap()
    }

    /// The queue of errands.
    fn errand_queue() -> Queue<Errand> {
        let envelope = Envelope::new("/errands", "example.errand.sent").unwrap();
        Queue::new(errands(), envelope)
    }

    /// An application that greets, and consumes the errands, its handler
    /// handing each to `done`.
    fn consuming(done: mpsc::UnboundedSender<u64>) -> App<()> {
        let handler = move |received: Received<Errand>| {
            done.send(received.message().0).ok();
            async { Ok::<(), Failure>(()) }
        };
        let consumer = Consumer::new(errand_queue(), handler, Undrawn);
        hello().queue(consumer).unwrap()
    }

    /// Sends an errand of each number under its id through `host`'s queue,
    /// serves it with its errands consumed, and answers the numbers handled.
    async fn polled(host: Host, sent: &[(&str, u64)]) -> Vec<u64> {
        let queue = host.queue();
        queue.lay_out().await.unwrap();
        let errand = errand_queue();
        let outgoing = sent
            .iter()
            .map(|(id, n)| {
                let id = MessageId::new(id).unwrap();
                errand.outgoing(id, &Errand(*n)).unwrap()
            })
            .collect();
        queue.send(errand.name(), outgoing).await.unwrap();
        let (done, mut handled) = mpsc::unbounded_channel();
        let count = sent.len();
        let (numbers, served) = served(host, consuming(done), |_| async move {
            let mut numbers = Vec::new();
            while numbers.len() < count {
                numbers.push(handled.recv().await.unwrap());
            }
            numbers
        })
        .await;
        served.unwrap();
        numbers
    }

    /// Saves an order with an errand for the table's queue and one in an
    /// outbox, in one transaction of `host`'s database, then the same order
    /// with two more, and answers which errands reached each queue: the
    /// second transaction is refused, and keeps none of its own.
    async fn sent_with_data(host: &Host) -> [Vec<String>; 2] {
        let queue = host.queue();
        queue.lay_out().await.unwrap();
        let claimed = Duration::from_mins(1);
        let outbox = Outbox::new(host.store(), host.clock(), claimed).unwrap();
        outbox.lay_out().await.unwrap();
        let database = Database::new(host.store());
        let orders = "CREATE TABLE orders (id BIGINT PRIMARY KEY)";
        database.change(orders, ()).await.unwrap();
        let (errand, relayed) = (errand_queue(), QueueName::new("relayed").unwrap());
        for (name, kept) in [("first", true), ("second", false)] {
            let id = MessageId::new(name).unwrap();
            let outgoing = errand.outgoing(id, &Errand(1)).unwrap();
            let saved = database
                .together(&[
                    Bound::change("INSERT INTO orders (id) VALUES ($1)", (7_i64,)),
                    queue.statement(errand.name(), &outgoing).into(),
                    outbox.statement(&relayed, "order-7", &outgoing).into(),
                ])
                .await;
            assert_eq!(saved.is_ok(), kept, "{name}");
        }
        outbox.run(&*queue, 10).await.unwrap();
        let mut reached = [Vec::new(), Vec::new()];
        for (ids, name) in reached.iter_mut().zip([errand.name(), &relayed]) {
            let claimed = queue.claim(name).await.unwrap();
            ids.extend(claimed.iter().map(|one| one.id().to_string()));
        }
        reached
    }

    /// Writes a message about an order through `slow`, in a transaction that
    /// stays open a while after it, and meanwhile a second about the same
    /// order through `quick`; and answers what a relay sends as soon as the
    /// second is kept.
    async fn sent_in_turn(slow: &Host, quick: &Host) -> Vec<String> {
        let relayed = QueueName::new("turns").unwrap();
        let claimed = Duration::from_mins(1);
        let outbox = Outbox::new(quick.store(), quick.clock(), claimed).unwrap();
        let written = |name: &str| {
            let id = MessageId::new(name).unwrap();
            let outgoing = errand_queue().outgoing(id, &Errand(1)).unwrap();
            outbox.statement(&relayed, "order-8", &outgoing)
        };
        let open = Statement::change("SELECT pg_sleep(1)", Vec::new());
        let (slow, quick) = (slow.store(), quick.store());
        let second = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            quick.transaction(vec![written("second")]).await.unwrap();
            let sender = FakeSender::default();
            outbox.run(&sender, 10).await.unwrap();
            sender.sent()
        };
        let first = slow.transaction(vec![written("first"), open]);
        let (kept, sent) = tokio::join!(first, second);
        kept.unwrap();
        sent.iter().map(|(_, one)| one.id().to_string()).collect()
    }

    /// Writes two webhooks in `host`'s database for a subscriber whose
    /// address leads to this machine, and sends them through its client: the
    /// first is refused and has the subscriber switched off, so the second is
    /// not tried. Answers the state each is left in, the latest first, once
    /// the subscriber is on again.
    async fn sent_nowhere_inside(host: &Host) -> Vec<RecordState> {
        let here = SubscriberId::new("here").unwrap();
        let key = Secret::new("whsec_QUFBQUFBQUE=");
        let subscriber = Subscriber::new("https://127.0.0.1/hooks", key);
        let subscribers = FakeSubscribers::default().with(here.clone(), subscriber);
        let (client, clock) = (host.http(), host.clock());
        let webhooks = Webhooks::new(subscribers, client, host.store(), clock, Undrawn).unwrap();
        let webhooks = webhooks.rule(Rule {
            failures: 1,
            over: Duration::ZERO,
        });
        webhooks.lay_out().await.unwrap();
        for name in ["first", "second"] {
            let id = MessageId::new(name).unwrap();
            let event = errand_queue().outgoing(id, &Errand(1)).unwrap();
            let statements = webhooks.statements([&here], &event).unwrap();
            host.store().transaction(statements).await.unwrap();
            webhooks.run().await.unwrap();
            // The next is written down a later millisecond than this one.
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let off = webhooks.switched_off(&here).await.unwrap();
        assert_eq!(off, Some(OffKind::Failing));
        assert!(webhooks.switch_on(&here).await.unwrap());
        assert_eq!(webhooks.resend_all(&here).await.unwrap(), 2);
        let records = webhooks.records(&here, 9).await.unwrap();
        records.iter().map(Record::state).collect()
    }

    #[tokio::test]
    async fn a_webhook_never_leads_to_this_machine() {
        let (host, _) = opened(Backend::Memory).await;
        let left = [RecordState::Unsent, RecordState::GivenUp];
        assert_eq!(sent_nowhere_inside(&host).await, left);
    }

    #[tokio::test]
    async fn a_message_is_kept_with_its_data_or_not_at_all() {
        let (host, _) = opened(Backend::Memory).await;
        assert_eq!(sent_with_data(&host).await, [["first"], ["first"]]);
    }

    #[tokio::test]
    async fn the_queues_are_polled_while_it_serves() {
        let (host, _) = opened(Backend::Memory).await;
        assert_eq!(Box::pin(polled(host, &[("a", 1), ("b", 2)])).await, [1, 2]);
    }

    #[tokio::test]
    async fn a_queue_table_that_cannot_be_laid_out_is_a_start_that_failed() {
        let (host, _) = opened(Backend::Memory).await;
        let taken = Statement::change("CREATE TABLE lunarlight_queue (x INTEGER)", Vec::new());
        host.store().transaction(vec![taken]).await.unwrap();
        let (done, _) = mpsc::unbounded_channel();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let refused = host
            .serve_on(consuming(done), listener, std::future::ready(()))
            .await
            .unwrap_err();
        assert_eq!(refused.kind(), "start");
        let HostError::Start(failed) = refused else {
            panic!("the start failed");
        };
        assert_eq!(failed.step(), Some("the queues' table"));
    }

    #[tokio::test]
    async fn an_application_handed_the_queue_lays_its_table_out_as_it_starts() {
        let (host, _) = opened(Backend::Memory).await;
        let _sender = host.queue();
        let taken = Statement::change("CREATE TABLE lunarlight_queue (x INTEGER)", Vec::new());
        host.store().transaction(vec![taken]).await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let refused = host
            .serve_on(hello(), listener, std::future::ready(()))
            .await
            .unwrap_err();
        let HostError::Start(failed) = refused else {
            panic!("the start failed");
        };
        assert_eq!(failed.step(), Some("the queues' table"));
    }

    /// The workflows of an application, left to a host that has some.
    struct Kept;

    impl Feature for Kept {
        fn work(&self) -> Option<&'static str> {
            Some("its workflows")
        }
    }

    #[tokio::test]
    async fn an_application_that_leaves_its_workflows_to_this_host_is_not_started() {
        let (host, _) = opened(Backend::Memory).await;
        let (done, _) = mpsc::unbounded_channel();
        let app = consuming(done).keep(Kept);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let refused = host
            .serve_on(app, listener, std::future::ready(()))
            .await
            .unwrap_err();
        let HostError::Start(failed) = refused else {
            panic!("the application is not started");
        };
        assert_eq!(
            failed.to_string(),
            "the application keeps what its host does not run: its workflows"
        );
    }

    /// An application whose job `report` runs on New Year's Day.
    fn reporting() -> App<()> {
        let schedule = lunarlight_schedule::Schedule::new(
            lunarlight_schedule::Cron::parse("0 0 1 1 *").unwrap(),
            jiff::tz::TimeZone::UTC,
        );
        hello()
            .schedule("report", schedule, |_, _| async { Ok::<(), io::Error>(()) })
            .unwrap()
    }

    /// A scheduled job's wait runs beside the connections and stops with them,
    /// the job written in the ledger of the database as the application
    /// starts; the job's runs are the unit tests', on a clock that is not the
    /// machine's.
    #[tokio::test]
    async fn a_job_waits_beside_the_connections_and_stops_with_them() {
        let (host, mut said) = opened(Backend::Memory).await;
        let store = host.store();
        let (answer, served) = served(host, reporting(), |address| async move {
            let get = Request::get("/hello")
                .header("host", "notes.example")
                .body(String::new())
                .unwrap();
            http1(address, get).await
        })
        .await;
        served.unwrap();
        assert_eq!(answer.status, StatusCode::OK);
        assert_eq!(notes(&mut said).last().unwrap(), "info stopped");
        let read = Statement::query("SELECT job FROM lunarlight_cron", Vec::new());
        let ledger = Answer::first(store.transaction(vec![read]).await.unwrap());
        assert_eq!(ledger.rows, [vec![Value::from("report")]]);
    }

    /// A job of a moment is not written in the ledger before it runs, and the
    /// table it is claimed in is laid out.
    #[tokio::test]
    async fn an_application_of_a_moment_alone_lays_out_the_table_of_the_scheduled_jobs() {
        let (host, _) = opened(Backend::Memory).await;
        let store = host.store();
        let app = hello()
            .schedule_at(
                "post",
                |_| async { Ok::<Option<std::time::SystemTime>, io::Error>(None) },
                |_, _| async { Ok::<(), io::Error>(()) },
            )
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        host.serve_on(app, listener, std::future::ready(()))
            .await
            .unwrap();
        let read = Statement::query("SELECT job FROM lunarlight_cron", Vec::new());
        let ledger = Answer::first(store.transaction(vec![read]).await.unwrap());
        assert_eq!(ledger.rows.len(), 0);
    }

    /// An application whose answer to `/wake/passed` wakes the job `tidy` at
    /// once, and that to `/wake/far` in 2100, and which tells each run of it
    /// down `ran`.
    fn tidying(ran: mpsc::UnboundedSender<()>) -> App<()> {
        let wakes = |at: u64| {
            move || async move {
                let mut answer = lunarlight_moth::Response::new(b"woken".to_vec());
                let at = UNIX_EPOCH + Duration::from_secs(at);
                Wake::at("tidy", at).on(&mut answer);
                answer
            }
        };
        let yearly = lunarlight_testkit::schedule::utc("0 0 1 1 *").unwrap();
        hello()
            .get("/wake/passed", wakes(0))
            .unwrap()
            .get("/wake/far", wakes(4_102_444_800))
            .unwrap()
            .later(Later::new(NonZeroUsize::MIN))
            .get("/wake/left", |leave: Leave| async move {
                let at = UNIX_EPOCH + Duration::from_secs(4_102_444_801);
                let work = async move { Wake::at("tidy", at) };
                leave.place()?.leave("hold", work, |_| async {});
                Ok::<_, Refusal>("left")
            })
            .unwrap()
            .schedule("tidy", yearly, move |_, _| {
                ran.send(()).ok();
                async { Ok::<(), io::Error>(()) }
            })
            .unwrap()
    }

    #[tokio::test]
    async fn a_wake_is_held_in_the_database_until_a_run_takes_it() {
        let (host, mut said) = opened(Backend::Memory).await;
        let store = host.store();
        let (ran, mut running) = mpsc::unbounded_channel();
        let ((), served) = served(host, tidying(ran), |address| async move {
            let get = |path: &str| {
                let get = Request::get(path).header("host", "notes.example");
                get.body(String::new()).unwrap()
            };
            let answer = http1(address, get("/wake/passed")).await;
            assert_eq!(answer.status, StatusCode::OK);
            running.recv().await.unwrap();
            for path in ["/wake/far", "/wake/left"] {
                let answer = http1(address, get(path)).await;
                assert_eq!(answer.status, StatusCode::OK, "{path}");
            }
        })
        .await;
        served.unwrap();
        // The process stopped before the far one came, which waits for the next.
        assert_eq!(notes(&mut said).last().unwrap(), "info stopped");
        let read = Statement::query(
            "SELECT job, due FROM lunarlight_wakes ORDER BY due",
            Vec::new(),
        );
        let held = Answer::first(store.transaction(vec![read]).await.unwrap());
        // The work a handler left is done by the time the process ended, and its
        // wake was kept first.
        let far = [4_102_444_800_000_i64, 4_102_444_801_000];
        assert_eq!(
            held.rows,
            far.map(|at| vec![Value::from("tidy"), Value::from(at)])
        );
    }

    #[tokio::test]
    async fn a_wake_another_process_did_not_live_to_run_is_run_as_the_next_starts() {
        let (host, _) = opened(Backend::Memory).await;
        let ledger = Ledger::new(host.store());
        ledger.lay_out().await.unwrap();
        let left = Timestamp::UNIX_EPOCH;
        ledger.wake("tidy", left).await.unwrap();
        let (ran, mut running) = mpsc::unbounded_channel();
        let ((), served) = served(host, tidying(ran), |_| async move {
            running.recv().await.unwrap();
        })
        .await;
        served.unwrap();
        let held = ledger.wakes(Timestamp::MAX).await.unwrap();
        assert_eq!(held.all().count(), 0);
    }

    #[tokio::test]
    async fn a_table_of_the_scheduled_jobs_that_cannot_be_laid_out_is_a_start_that_failed() {
        let (host, _) = opened(Backend::Memory).await;
        let taken = Statement::change("CREATE TABLE lunarlight_cron (x INTEGER)", Vec::new());
        host.store().transaction(vec![taken]).await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let refused = host
            .serve_on(reporting(), listener, std::future::ready(()))
            .await
            .unwrap_err();
        let HostError::Start(failed) = refused else {
            panic!("the start failed");
        };
        assert_eq!(failed.step(), Some("the table of the scheduled jobs"));
    }

    /// Whether the store a key-value store is kept in answers: a check of
    /// the application's readiness.
    struct Reachable<K>(K);

    impl<K: Kv + Send> Check for Reachable<K> {
        fn id(&self) -> &'static str {
            "store.reachable"
        }

        fn title(&self) -> &'static str {
            "The store"
        }

        fn run(&self) -> impl Future<Output = Finding> + Send {
            let key = ["health".to_owned()];
            async move {
                match self.0.get(&key).await {
                    Ok(_) => Finding::ok("The store answers."),
                    Err(_) => Finding::fail(
                        "The store does not answer.",
                        "Nothing the application keeps can be read or written.",
                        "Start the database, or correct DATABASE_URL.",
                    ),
                }
            }
        }
    }

    /// A check the report alone runs, which fails and shows a credential
    /// as its evidence.
    struct Mail;

    impl Check for Mail {
        fn id(&self) -> &'static str {
            "config.mail"
        }

        fn title(&self) -> &'static str {
            "The mail relay"
        }

        fn run(&self) -> impl Future<Output = Finding> + Send {
            let password = Secret::new(MAIL_PASSWORD.to_owned());
            std::future::ready(
                Finding::fail(
                    "The mail relay refused us.",
                    "No mail is sent.",
                    "Renew it.",
                )
                .shown("password", SecretText::secret(password)),
            )
        }
    }

    /// The mail relay's password, which no answer may print.
    const MAIL_PASSWORD: &str = "Tr0ub4dor-and-3";

    /// The key the operator's bearer tokens are signed with, as an
    /// application reads it from its secrets.
    fn operator_key() -> SharedKey {
        SharedKey::new(Secret::named("OPERATOR_KEY", vec![7; 32])).unwrap()
    }

    /// A bearer token of the operator's for doctor's report, lasting an
    /// hour, signed under `id` with `key`.
    async fn operator_token(id: &str, key: SharedKey) -> String {
        let signing = Signing::hmac(id, key).unwrap();
        let mint = Mint::new("doctor", Duration::from_secs(3600)).subject("operator");
        let crypto = RustCrypto::new(SystemRandom);
        let minted = signing.mint(&crypto, &SystemRandom, &SystemClock, &mint);
        minted.await.unwrap().token().expose().to_owned()
    }

    /// An application of the three health routes over `host`'s store, its
    /// key-value table laid out as it starts where `laid_out`.
    fn checked(host: &Host, laid_out: bool) -> App<()> {
        let kv = host.kv("health");
        let laid = kv.clone();
        let health = Health::new("notes doctor")
            .ready(Reachable(kv))
            .reported(Mail);
        let keys = Keys::new().hmac("ops-1", operator_key()).unwrap();
        let verifier = RustCrypto::new(Undrawn);
        let app = App::new(())
            .bearers_outliving_resets(Bearers::new(keys, "doctor"), verifier, SystemClock)
            .unwrap();
        let app = if laid_out {
            app.starting("kv", async move { laid.lay_out().await })
        } else {
            app
        };
        app.liveness("/livez")
            .unwrap()
            .readiness("/readyz", &health)
            .unwrap()
            .doctor::<Bearer>("/doctor", &health)
            .unwrap()
    }

    /// A `GET` of `path`, carrying `token` as its bearer token where it
    /// carries one.
    fn probe(path: &str, token: Option<&str>) -> Request<String> {
        let request = Request::get(path).header("host", "notes.example");
        let request = match token {
            Some(token) => request.header("authorization", format!("Bearer {token}")),
            None => request,
        };
        request.body(String::new()).unwrap()
    }

    /// The status, the type, whether a cache may keep it and the body of
    /// `answered`.
    fn seen(answered: &Answered) -> (StatusCode, &str, &str, String) {
        (
            answered.status,
            answered.headers["content-type"].to_str().unwrap(),
            answered.headers["cache-control"].to_str().unwrap(),
            String::from_utf8_lossy(&answered.body).into_owned(),
        )
    }

    #[tokio::test]
    async fn health_is_answered_to_a_probe_and_the_report_past_its_guard() {
        let (host, _) = opened(Backend::Memory).await;
        let app = checked(&host, true);
        let token = operator_token("ops-1", operator_key()).await;
        let other_key = SharedKey::new(Secret::named("OTHER_KEY", vec![8; 32])).unwrap();
        let forged = operator_token("ops-1", other_key).await;
        let (answers, served) = served(host, app, |address| async move {
            let live = http1(address, probe("/livez", None)).await;
            let ready = http1(address, probe("/readyz", None)).await;
            let mut head = probe("/readyz", None);
            *head.method_mut() = http::Method::HEAD;
            let head = http1(address, head).await;
            let refused = http1(address, probe("/doctor", None)).await;
            let forged = http1(address, probe("/doctor", Some(&forged))).await;
            let report = http1(address, probe("/doctor", Some(&token))).await;
            [live, ready, head, refused, forged, report]
        })
        .await;
        served.unwrap();
        let [live, ready, head, refused, forged, report] = answers;
        let pass = r#"{"status":"pass"}"#.to_owned();
        let health = "application/health+json";
        assert_eq!(
            seen(&live),
            (StatusCode::OK, health, "no-store", pass.clone())
        );
        assert_eq!(seen(&ready), (StatusCode::OK, health, "no-store", pass));
        assert_eq!((head.status, head.body.len()), (StatusCode::OK, 0));
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
        assert_eq!(refused.headers["www-authenticate"], "Bearer");
        assert_eq!(forged.status, StatusCode::UNAUTHORIZED);
        assert_eq!(
            forged.headers["www-authenticate"],
            "Bearer error=\"invalid_token\""
        );
        let (status, media, cached, body) = seen(&report);
        assert_eq!(
            (status, media, cached),
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "application/json",
                "no-store"
            )
        );
        assert!(!body.contains(MAIL_PASSWORD), "{body}");
        // Every check, readiness's and the report's own, in the order given.
        let store = body.find(r#""id":"store.reachable","title":"The store","status":"ok""#);
        let mail = body.find(r#""id":"config.mail","title":"The mail relay","status":"fail""#);
        assert!(store.unwrap() < mail.unwrap(), "{body}");
    }

    #[tokio::test]
    async fn the_meter_is_scraped_past_its_guard_as_prometheus_text() {
        let (host, _) = speaking_both().await;
        let redactor = Redactor::builder().build().unwrap();
        let meter = Metering::new("notes", redactor, Temporality::Cumulative).start(SystemClock);
        let keys = Keys::new().hmac("ops-1", operator_key()).unwrap();
        let verifier = RustCrypto::new(Undrawn);
        let app = App::new(())
            .bearers_outliving_resets(Bearers::new(keys, "doctor"), verifier, SystemClock)
            .unwrap()
            .metered(&meter, SystemClock)
            .get("/notes/{id}", || async { "a note" })
            .unwrap()
            .prometheus::<Bearer>("/metrics", &meter)
            .unwrap();
        let token = operator_token("ops-1", operator_key()).await;
        let (answers, served) = served(host, app, |address| async move {
            let note = http1(address, probe("/notes/secret-token", None)).await;
            let refused = http1(address, probe("/metrics", None)).await;
            let scraped = http2(address, probe("/metrics", Some(&token))).await;
            [note, refused, scraped]
        })
        .await;
        served.unwrap();
        let [note, refused, scraped] = answers;
        assert_eq!(note.status, StatusCode::OK);
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
        let (status, media, cached, body) = seen(&scraped);
        assert_eq!(
            (status, media, cached),
            (
                StatusCode::OK,
                "text/plain; version=0.0.4; charset=utf-8",
                "no-store"
            )
        );
        // The note, and the scrape refused, each counted by its route and
        // its status; never by its path.
        assert!(
            body.contains(r#"http_server_request_duration_count{http_request_method="GET",http_response_status_code="200",http_route="/notes/{id}"} 1"#),
            "{body}"
        );
        assert!(
            body.contains(r#"http_response_status_code="401""#),
            "{body}"
        );
        assert!(!body.contains("secret-token"), "{body}");
    }

    #[tokio::test]
    async fn readiness_fails_while_the_store_cannot_answer() {
        let (host, _) = opened(Backend::Memory).await;
        let app = checked(&host, false);
        let (answers, served) = served(host, app, |address| async move {
            let live = http1(address, probe("/livez", None)).await;
            let ready = http1(address, probe("/readyz", None)).await;
            [live, ready]
        })
        .await;
        served.unwrap();
        let [live, ready] = answers;
        assert_eq!(live.status, StatusCode::OK);
        assert_eq!(
            (ready.status, ready.body.as_slice()),
            (
                StatusCode::SERVICE_UNAVAILABLE,
                br#"{"status":"fail"}"#.as_slice()
            )
        );
    }

    /// The address of a Postgres server whose database the test may do
    /// anything to, read as the tests are built, so that they read no
    /// environment of their own:
    ///
    /// ```text
    /// docker run --rm -d -p 5432:5432 -e POSTGRES_PASSWORD=lunarlight postgres:17-alpine
    /// export LUNARLIGHT_TEST_POSTGRES='postgres://postgres:lunarlight@127.0.0.1/postgres?sslmode=disable'
    /// cargo nextest run -p lunarlight-moth-tokio --run-ignored only
    /// ```
    const POSTGRES: Option<&str> = option_env!("LUNARLIGHT_TEST_POSTGRES");

    #[tokio::test]
    #[ignore = "needs a Postgres server, named by LUNARLIGHT_TEST_POSTGRES as the tests are built"]
    async fn a_process_over_postgres_keeps_its_queues_there() {
        let address = POSTGRES.expect("LUNARLIGHT_TEST_POSTGRES names a server");
        let server = Backend::from_address(Secret::named(DATABASE_URL, address)).unwrap();
        let (host, _) = opened(server).await;
        let schema = [
            Statement::change("DROP SCHEMA IF EXISTS moth_tokio CASCADE", Vec::new()),
            Statement::change("CREATE SCHEMA moth_tokio", Vec::new()),
        ];
        host.store().transaction(Vec::from(schema)).await.unwrap();
        // A connection that sees nothing but the test's schema.
        let address = format!("{address}&options=-c%20search_path%3Dmoth_tokio");
        let backend = || {
            let address = Secret::named(DATABASE_URL, address.clone());
            Backend::from_address(address).unwrap()
        };
        let (host, _) = opened(backend()).await;
        let (other, _) = opened(backend()).await;
        assert_eq!(host.store().dialect(), Dialect::Postgres);
        assert_eq!(sent_with_data(&host).await, [["first"], ["first"]]);
        assert_eq!(sent_in_turn(&other, &host).await, ["first", "second"]);
        let left = [RecordState::Unsent, RecordState::GivenUp];
        assert_eq!(sent_nowhere_inside(&host).await, left);
        assert_eq!(Box::pin(polled(host, &[("a", 1), ("b", 2)])).await, [1, 2]);
    }
}
