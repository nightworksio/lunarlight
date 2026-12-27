//! A small application served as a Worker, which `tests/workerd.mjs` runs
//! inside workerd: its routes over D1 and a Durable Object's database, the
//! suite of the files port over an R2 bucket, a job a cron trigger fires, a
//! queue whose messages are done, tried again and set aside, a workflow
//! whose steps Cloudflare's Workflows record, a stream of events and a
//! WebSocket held in the isolate, the same stream answered in a Durable
//! Object, a room of sockets and streams held there, a private room whose
//! socket and stream open to a bearer token alone, a session kept in D1, and its
//! health: liveness, readiness over D1, and doctor's report past an
//! operator's bearer token; a counter of its own, written to an Analytics
//! Engine dataset once each request is answered; the webhooks it sends,
//! kept in D1; and how its glue shows itself, none of it with a binding.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
#[path = "held/object.rs"]
mod object;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::sync::{Arc, OnceLock};
    use std::time::{Duration, UNIX_EPOCH};

    use http::StatusCode;
    use http::request::Parts;
    use jiff::tz::TimeZone;
    use lunarlight_clock::SystemClock;
    use lunarlight_crypto::SharedKey;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_egress::{Outward, Policy, Timed};
    use lunarlight_egress_fetch::{FetchHttp, FetchTimer};
    use lunarlight_http::Listening;
    use lunarlight_json::{New, Node, Step};
    use lunarlight_moth::doctor::{Check, Finding};
    use lunarlight_moth::{
        App, EventStream, Events, Extract, Fired, Health, Held, Limits, Logger, Param, Parameter,
        Refusal, Response, RouteError, Text, Upgrade, Upgraded, Wiring,
    };
    use lunarlight_moth_auth::{AppAuth, AuthRefusal, Bearer, Session};
    use lunarlight_moth_queue::AppQueues;
    use lunarlight_moth_webhook::{AppWebhooks, Sending};
    use lunarlight_moth_workers::d1::D1;
    use lunarlight_moth_workers::durable_object::Reached;
    use lunarlight_moth_workers::files_r2::R2Files;
    use lunarlight_moth_workers::{
        Analytics, Connections, Console, Env, Handled, Object, Opened, Said, Socket, Worker,
        WorkersQueues, WorkersWorkflows, serve,
    };
    use lunarlight_moth_workflow::AppWorkflows;
    use lunarlight_queue::{
        Consumer, Envelope, EventError, Failure, Message, MessageId, Outbox, Queue, QueueName,
        Received, Receivers, Sender as _, SqlQueue, Topic, Tries, UNREAD, Unfit,
    };
    use lunarlight_rand::{SystemRandom, Undrawn};
    use lunarlight_redact::Redactor;
    use lunarlight_schedule::{Cron, Schedule};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_signin::{Bearers, Sessions};
    use lunarlight_socket::{Received as Heard, WebSocket as _};
    use lunarlight_sse::Frame;
    use lunarlight_store::{Answer, Sql, SqlKv, Statement, StoreError, Value};
    use lunarlight_testkit::conformance::files_conformance;
    use lunarlight_testkit::hosted::said;
    use lunarlight_token::Keys;
    use lunarlight_trace::{Counter, Metering, Temporality};
    use lunarlight_webhook_sender::{Notice, Subscriber, SubscriberId, Subscribers, Webhooks};
    use lunarlight_workflow::{
        self as workflow, Attempt, Flow, InstanceId, Started, Status, Steps, Stop, Workflow,
        WorkflowName, Workflows,
    };
    use send_wrapper::SendWrapper;

    use crate::object::{answering, routed};

    /// What the handlers use: the D1 database, the queues it sends to, the
    /// outbox it sends from and who receives a word paid for, the database of the Durable Object `kept`, the workflow of orders with
    /// the Workflow its instances run in, the files of an R2 bucket, and
    /// the sessions it begins, kept in D1; the counter of its requests to
    /// `/counted`, whose points are written to Analytics Engine; and how
    /// the Worker's `Env` and the `Worker` itself show themselves, which
    /// is known once the Worker is built.
    struct Notes {
        db: Arc<D1>,
        files: R2Files,
        queues: WorkersQueues,
        outbox: Arc<Words>,
        paid: Topic<Word>,
        kept: Reached,
        orders: Flow<String>,
        flows: WorkersWorkflows,
        sessions: Sessions,
        kv: SessionKv,
        counted: Counter,
        analytics: Analytics,
        shown: Arc<OnceLock<String>>,
    }

    /// A word on a queue.
    struct Word(String);

    impl Message for Word {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::Object(vec![("word", New::String(&self.0))]))
        }

        fn read(node: Node<'_>) -> Result<Self, Unfit> {
            let word = node.get(Step::Key("word")).and_then(|word| word.as_str());
            let word = word.ok_or_else(|| Unfit::new("it has no word"))?;
            Ok(Self(word.to_owned()))
        }
    }

    /// A letter of the dead-letter queue: the word of the message set
    /// aside, the text its body was where it held no message, or `unread`
    /// where it was no text.
    struct Dead(String);

    impl Message for Dead {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::Object(vec![("word", New::String(&self.0))]))
        }

        fn read(node: Node<'_>) -> Result<Self, Unfit> {
            let word = node.get(Step::Key("word")).and_then(|word| word.as_str());
            let said = match (word, node.as_str()) {
                (Some(word), _) => word.to_owned(),
                (None, Some(text)) => format!("text {text}"),
                (None, None) => "unread".to_owned(),
            };
            Ok(Self(said))
        }
    }

    /// What each word says of itself as an event.
    fn words() -> Result<Envelope, EventError> {
        Envelope::new("https://words.example", "example.word.said")
    }

    /// The queue of words, each tried three times.
    fn work() -> Result<Queue<Word>, Box<dyn Error>> {
        let tries = Tries {
            attempts: 3,
            ..Tries::STANDARD
        };
        Ok(Queue::new(QueueName::new("work")?, words()?).tries(tries))
    }

    /// Who receives a word that is paid for, each in a queue of its own:
    /// the mailing, which writes down that it had the word, and the
    /// counting, which is busy at its first try.
    fn paid(db: &Arc<D1>) -> Result<Receivers<Word>, Box<dyn Error>> {
        let envelope = Envelope::new("https://words.example", "example.word.paid")?;
        let receiving = |name: &'static str, busy: bool| {
            let db = Arc::clone(db);
            move |received: Received<Word>| {
                let db = Arc::clone(&db);
                async move {
                    let attempt = received.attempt();
                    if busy && attempt == 1 {
                        return Err(Failure::after("busy", Duration::from_secs(1)));
                    }
                    let word = received.into_message().0;
                    kept_said(&db, format!("{name}:{word}:{attempt}"))
                        .await
                        .map_err(Failure::again)
                }
            }
        };
        let (mailing, counting) = (QueueName::new("mailing")?, QueueName::new("counting")?);
        let tries = Tries::STANDARD;
        Ok(Receivers::new(envelope)
            .with(mailing, tries, receiving("mailing", false), Undrawn)?
            .with(counting, tries, receiving("counting", true), Undrawn)?)
    }

    /// The queues the Worker sends to, each by its producer binding.
    fn queues(env: &Env) -> Result<WorkersQueues, Box<dyn Error>> {
        Ok(env.queues(&[
            (QueueName::new("work")?, "WORK"),
            (QueueName::new("mailing")?, "MAILING"),
            (QueueName::new("counting")?, "COUNTING"),
        ])?)
    }

    /// The words an application writes in D1 with their data, and what
    /// sends them to Workers Queues from there.
    type Words = Outbox<Arc<D1>, SystemClock>;

    /// The texts of the first column of `answer`'s rows, joined by commas.
    fn joined(answer: Answer) -> String {
        let texts: Vec<String> = answer
            .rows
            .into_iter()
            .filter_map(|row| match row.into_iter().next() {
                Some(Value::Text(text)) => Some(text),
                _ => None,
            })
            .collect();
        texts.join(",")
    }

    /// Writes `said` down in the table the queue's work is kept in.
    async fn kept_said(db: &D1, said: String) -> Result<(), StoreError> {
        let insert = "INSERT INTO queued (said) VALUES (?1)";
        db.transaction(vec![Statement::change(insert, vec![Value::Text(said)])])
            .await
            .map(drop)
    }

    /// The bytes of the value of the charge of a `huge` order: past the
    /// MiB the platform records of a step's value.
    const HUGE: usize = 3 << 20;

    /// The workflow of an order of `word`: its charge, which is busy at its
    /// first try and done at its second, refused for good where the word
    /// is `never`, or answers more than the platform records of a step
    /// where it is `huge`; three seconds' cool-off; and its word written
    /// down with the try its charge took and the key of its shipping's try.
    fn orders(flow: Flow<String>, db: Arc<D1>) -> Result<Workflows, workflow::Doubled> {
        let body = move |steps: Steps, word: String| {
            let db = Arc::clone(&db);
            async move {
                let (refused, huge) = (word == "never", word == "huge");
                let charge = move |attempt: Attempt| async move {
                    match attempt.number() {
                        _ if refused => Err(workflow::Failure::never("the card was refused")),
                        _ if huge => Ok("x".repeat(HUGE)),
                        1 => Err(workflow::Failure::after("busy", Duration::from_secs(1))),
                        took => Ok(took.to_string()),
                    }
                };
                let took: String = steps
                    .run("charge", workflow::Tries::STANDARD, charge)
                    .await?;
                steps.sleep("cool off", Duration::from_secs(3)).await?;
                let ship = move |attempt: Attempt| {
                    let db = Arc::clone(&db);
                    let said = format!("{word}:{took}:{}", attempt.key());
                    async move {
                        let insert = "INSERT INTO flowed (said) VALUES (?1)";
                        let statement = Statement::change(insert, vec![Value::Text(said)]);
                        db.transaction(vec![statement])
                            .await
                            .map(|_| String::new())
                            .map_err(workflow::Failure::again)
                    }
                };
                let _shipped: String = steps.run("ship", workflow::Tries::STANDARD, ship).await?;
                Ok::<(), Stop>(())
            }
        };
        Workflows::new().with(Workflow::new(flow, body))
    }

    /// The order a request's path names, `/flows/{id}`.
    struct OrderId;

    impl Parameter for OrderId {
        const NAME: &str = "id";
        type Value = String;
    }

    /// The instance of the order `id`.
    fn instance(id: &str) -> Result<InstanceId, StatusCode> {
        InstanceId::new(id).map_err(|_| StatusCode::BAD_REQUEST)
    }

    /// Starts an order of the body's word, once under its id.
    async fn order(
        notes: Arc<Notes>,
        Param(id): Param<OrderId>,
        Text(word): Text,
    ) -> Result<StatusCode, StatusCode> {
        let id = instance(&id)?;
        let started = notes.orders.start(&notes.flows, &id, &word).await;
        match started.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)? {
            Started::Created => Ok(StatusCode::CREATED),
            Started::Already => Ok(StatusCode::OK),
        }
    }

    /// Where an order stands, by the name of its status, and why where it
    /// failed.
    async fn ordered(notes: Arc<Notes>, Param(id): Param<OrderId>) -> Result<String, StatusCode> {
        let id = instance(&id)?;
        let status = notes.orders.status(&notes.flows, &id).await;
        let status = status.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        match status.ok_or(StatusCode::NOT_FOUND)? {
            Status::Failed(why) => Ok(format!("failed: {why}")),
            status => Ok(status.name().to_owned()),
        }
    }

    async fn flowed(notes: Arc<Notes>) -> Result<String, StatusCode> {
        listed(notes, "SELECT said FROM flowed ORDER BY said").await
    }

    /// Counts the request, and answers what came of the points written to
    /// Analytics Engine once each request before it was answered, as the
    /// writer shows itself: its counts, and nothing of the dataset.
    async fn count(notes: Arc<Notes>) -> String {
        notes.counted.add(1, [("route", "/counted")]);
        format!("{:?}", notes.analytics)
    }

    /// How the Worker's glue shows itself, a line each: its `Env` and the
    /// `Worker`, its queues and its workflows; none shows a binding.
    async fn show(notes: Arc<Notes>) -> String {
        let built = notes.shown.get().map_or("", String::as_str);
        format!("{built}\n{:?}\n{:?}", notes.queues, notes.flows)
    }

    /// Answers, having written a line at each level, which the console
    /// writes at a level of its own.
    async fn hello(logger: Logger) -> &'static str {
        logger.debug("hello, at debug");
        logger.info("hello, at info");
        logger.warning("hello, at warning");
        logger.error("hello, at error");
        "hello from a Worker"
    }

    /// The room a path names.
    struct RoomName;

    impl Parameter for RoomName {
        const NAME: &str = "room";
        type Value = String;
    }

    async fn room(Param(room): Param<RoomName>) -> String {
        format!("hello from {room}")
    }

    async fn note(notes: Arc<Notes>, Text(word): Text) -> Result<StatusCode, StatusCode> {
        let insert = "INSERT INTO notes (word) VALUES (?1)";
        let statement = Statement::change(insert, vec![Value::Text(word)]);
        notes
            .db
            .transaction(vec![statement])
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(StatusCode::CREATED)
    }

    async fn listed(notes: Arc<Notes>, sql: &'static str) -> Result<String, StatusCode> {
        let answers = notes
            .db
            .transaction(vec![Statement::query(sql, Vec::new())])
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(joined(Answer::first(answers)))
    }

    /// Whether D1 answers: what the Worker cannot serve without.
    struct D1Answers(Arc<D1>);

    impl Check for D1Answers {
        fn id(&self) -> &'static str {
            "d1.reachable"
        }

        fn title(&self) -> &'static str {
            "The D1 database"
        }

        fn run(&self) -> impl Future<Output = Finding> + Send {
            let asked = self
                .0
                .transaction(vec![Statement::query("SELECT 1", Vec::new())]);
            async move {
                match asked.await {
                    Ok(_) => Finding::ok("D1 answers."),
                    Err(_) => Finding::fail(
                        "D1 does not answer.",
                        "Nothing the Worker keeps can be read or written.",
                        "Bind a D1 database as DB.",
                    ),
                }
            }
        }
    }

    /// That the key bearer tokens are signed with is set, which doctor's
    /// report alone says, and never the key.
    struct TokenKey;

    impl Check for TokenKey {
        fn id(&self) -> &'static str {
            "token.key"
        }

        fn title(&self) -> &'static str {
            "The key of bearer tokens"
        }

        fn run(&self) -> impl Future<Output = Finding> + Send {
            std::future::ready(Finding::ok("The key is set.").withheld("TOKEN_KEY"))
        }
    }

    /// Whom a path names.
    struct Subject;

    impl Parameter for Subject {
        const NAME: &str = "subject";
        type Value = String;
    }

    /// A session begun for the subject the path names, as a sign-in that
    /// proved who they are begins one, and the cookie that carries it.
    async fn sign_in(
        notes: Arc<Notes>,
        Param(subject): Param<Subject>,
    ) -> Result<Response, Refusal> {
        let (kv, headers) = (&*notes.kv, http::HeaderMap::new());
        let proving = notes.sessions.proving(kv, &subject).await;
        // Whatever proves who they are is asked for here.
        let proven = proving.map_err(AuthRefusal::from)?.held();
        let random = SystemRandom;
        let started = notes
            .sessions
            .start(kv, &random, &SystemClock, &headers, &proven)
            .await
            .map_err(AuthRefusal::from)?;
        let mut response = Response::new(subject.into_bytes());
        started.set(&mut response).map_err(AuthRefusal::from)?;
        Ok(response)
    }

    /// Whose session the request carries.
    async fn me(session: Session) -> String {
        session.subject().to_owned()
    }

    /// Whose bearer token the request carries.
    async fn whoami(bearer: Bearer) -> String {
        bearer.subject().unwrap_or_default().to_owned()
    }

    /// The suite of the files port, run over the R2 bucket: what failed of
    /// it, or that it conforms.
    ///
    /// A suite's cases are not asked to be `Send`, as a port of a host with
    /// one thread is held to them too, and a Worker has one thread: so the
    /// run is wrapped to be sent, which a handler's future must be.
    async fn files(notes: Arc<Notes>) -> String {
        let ran = SendWrapper::new(async move { files_conformance().run(&notes.files).await });
        said([ran.await])
    }

    async fn notes(notes: Arc<Notes>) -> Result<String, StatusCode> {
        listed(notes, "SELECT word FROM notes ORDER BY rowid").await
    }

    async fn queued(notes: Arc<Notes>) -> Result<String, StatusCode> {
        listed(notes, "SELECT said FROM queued ORDER BY said").await
    }

    async fn fired(notes: Arc<Notes>) -> Result<String, StatusCode> {
        listed(notes, "SELECT name || ' ' || due FROM fired ORDER BY due").await
    }

    /// The word a path writes.
    struct Written;

    impl Parameter for Written {
        const NAME: &str = "word";
        type Value = String;
    }

    async fn send(
        notes: Arc<Notes>,
        Param(word): Param<Written>,
    ) -> Result<StatusCode, StatusCode> {
        let id = MessageId::new(&word).map_err(|_| StatusCode::BAD_REQUEST)?;
        let queue = work().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let outgoing = queue.outgoing(id, &Word(word.clone()));
        let outgoing = outgoing.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        // `later` is held back two seconds before it is first delivered.
        let outgoing = if word == "later" {
            outgoing.after(Duration::from_secs(2))
        } else {
            outgoing
        };
        notes
            .queues
            .send(queue.name(), vec![outgoing])
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(StatusCode::ACCEPTED)
    }

    /// Keeps a word once, and its message with it: a word that is kept
    /// already is answered `409`, and no message of it is written.
    async fn place(
        notes: Arc<Notes>,
        Param(word): Param<Written>,
    ) -> Result<StatusCode, StatusCode> {
        let failed = StatusCode::INTERNAL_SERVER_ERROR;
        let id = MessageId::new(&word).map_err(|_| StatusCode::BAD_REQUEST)?;
        let queue = work().map_err(|_| failed)?;
        let outgoing = queue.outgoing(id, &Word(word.clone()));
        let outgoing = outgoing.map_err(|_| failed)?;
        let sent = notes.outbox.statement(queue.name(), &word, &outgoing);
        let kept = Statement::change(
            "INSERT INTO placed (word) VALUES (?1)",
            vec![Value::Text(word)],
        );
        let both = notes.db.transaction(vec![kept, sent]).await;
        both.map_err(|_| StatusCode::CONFLICT)?;
        Ok(StatusCode::ACCEPTED)
    }

    /// Tells each receiver that a word is paid for.
    async fn pay(notes: Arc<Notes>, Param(word): Param<Written>) -> Result<StatusCode, StatusCode> {
        let failed = StatusCode::INTERNAL_SERVER_ERROR;
        let id = MessageId::new(&word).map_err(|_| StatusCode::BAD_REQUEST)?;
        let event = notes.paid.outgoing(id, &Word(word)).map_err(|_| failed)?;
        let sent = notes.paid.send(&notes.queues, &event).await;
        sent.map_err(|_| failed)?;
        Ok(StatusCode::ACCEPTED)
    }

    /// The job that sends the words of the outbox, a hundred at most.
    async fn relay(notes: Arc<Notes>, _: Fired) -> Result<(), StoreError> {
        notes.outbox.run(&notes.queues, 10).await.map(drop)
    }

    /// `app`, whose words are kept with their messages in `outbox`, laid out
    /// as it starts, and sent from there every five minutes, and whose words
    /// that are paid for go to each of `receivers`.
    fn outboxed(
        app: App<Notes>,
        outbox: Arc<Words>,
        receivers: Receivers<Word>,
    ) -> Result<App<Notes>, Box<dyn Error>> {
        let every_five = Schedule::new(Cron::parse("*/5 * * * *")?, TimeZone::UTC);
        let app = app
            .receivers(receivers)?
            .starting("outbox", async move { outbox.lay_out().await })
            .post("/outbox/{word}", place)?
            .post("/paid/{word}", pay)?
            .schedule("relay", every_five, relay)?;
        Ok(app)
    }

    /// The table of the Durable Object's database, made where it is not.
    const KEPT: &str = "CREATE TABLE IF NOT EXISTS kept (word TEXT NOT NULL)";

    async fn keep(
        notes: Arc<Notes>,
        Param(word): Param<Written>,
    ) -> Result<StatusCode, StatusCode> {
        let insert = "INSERT INTO kept (word) VALUES (?1)";
        let statements = vec![
            Statement::change(KEPT, Vec::new()),
            Statement::change(insert, vec![Value::Text(word)]),
        ];
        notes
            .kept
            .transaction(statements)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(StatusCode::CREATED)
    }

    async fn kept(notes: Arc<Notes>) -> Result<String, StatusCode> {
        let statements = vec![
            Statement::change(KEPT, Vec::new()),
            Statement::query("SELECT word FROM kept ORDER BY rowid", Vec::new()),
        ];
        let answers = notes
            .kept
            .transaction(statements)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(answers.into_iter().nth(1).map(joined).unwrap_or_default())
    }

    /// The job: writes down that it ran, and the instant it was due at.
    async fn tick(notes: Arc<Notes>, fired: Fired) -> Result<(), StoreError> {
        let due = fired.due().duration_since(UNIX_EPOCH).unwrap_or_default();
        let due = i64::try_from(due.as_millis()).unwrap_or(i64::MAX);
        let insert = "INSERT INTO fired (name, due) VALUES (?1, ?2)";
        let params = vec![Value::Text(fired.name().to_owned()), Value::Integer(due)];
        notes
            .db
            .transaction(vec![Statement::change(insert, params)])
            .await
            .map(drop)
    }

    /// Three ticks, each an event whose id is its number, after the last
    /// one a reconnecting client read.
    async fn ticks(stream: EventStream) -> Events {
        let after = stream
            .last_event_id()
            .and_then(|id| id.parse::<u32>().ok())
            .unwrap_or(0);
        stream.produced(2, move |publisher| async move {
            for tick in after.saturating_add(1)..=after.saturating_add(3) {
                let event = Frame::message(&format!("tick {tick}")).id(&tick.to_string());
                let Ok(event) = event else {
                    return;
                };
                if publisher.send(&event).await.is_err() {
                    return;
                }
            }
        })
    }

    /// A stream of a room, which its object holds open and writes each text
    /// a socket of the room sends to: its handler keeps no publisher of its
    /// own.
    async fn listen(stream: EventStream) -> Events {
        let (_publisher, events) = stream.channel(8);
        events
    }

    /// A socket that echoes each text it is sent, until it is closed.
    async fn echo(upgrade: Upgrade) -> Upgraded {
        upgrade.on(|mut socket| async move {
            while let Ok(Heard::Text(text)) = socket.receive().await {
                if socket.send(SecretText::plain(text)).await.is_err() {
                    return;
                }
            }
        })
    }

    /// The room a request names, `/rooms/{room}/…`, whose object holds it.
    fn room_of(head: &Parts) -> Option<String> {
        let mut segments = head.uri.path().split('/').skip(1);
        match (segments.next(), segments.next()) {
            (Some("rooms"), Some(room)) => Some(room.to_owned()),
            _ => None,
        }
    }

    /// The rooms: a socket or a stream for each, every text a socket sends
    /// handed to each socket and each stream of its room, and the room's
    /// streams let go of where the text is `end`. A socket's close is told
    /// to the streams of its room.
    struct Rooms;

    impl Connections for Rooms {
        fn opening(&self, head: &Parts) -> Opened {
            let mut segments = head.uri.path().split('/').skip(2);
            match (segments.next(), segments.next()) {
                (Some(room), Some("socket")) => Opened::Socket {
                    tags: vec![room.to_owned()],
                },
                (Some(room), Some("stream")) => Opened::Stream {
                    tags: vec![room.to_owned()],
                },
                _ => Opened::Answer,
            }
        }

        /// The bearer token a private room is opened to.
        fn wiring(&self) -> Wiring {
            <Bearer as Extract<()>>::wiring()
        }

        /// The room `private` opens its socket and its stream to a bearer
        /// token alone, which the application admitted beside the request.
        fn admits(&self, head: &Parts) -> Result<(), Refusal> {
            if room_of(head).as_deref() != Some("private") {
                return Ok(());
            }
            Bearer::admitted(&head.extensions)
                .map(drop)
                .map_err(Refusal::from)
        }

        fn said<'a>(&'a self, object: &'a Object, socket: Socket, said: Said) -> Handled<'a> {
            Box::pin(async move {
                // A binary frame, or the text `shown`, is answered to its
                // socket alone with how the three show themselves.
                if matches!(said, Said::Bytes(_)) || said == Said::Text("shown".to_owned()) {
                    let _sent = socket.send_text(&format!("{socket:?} {said:?} {object:?}"));
                    return;
                }
                let Said::Text(text) = said else {
                    return;
                };
                // The text `bytes` is answered with three bytes; `unsent`
                // with what a close with a code no endpoint sends says,
                // and its kind; `close` with a close of the object's own.
                let _sent = match text.as_str() {
                    "bytes" => socket.send_bytes(&[1, 2, 3]),
                    "unsent" => match socket.close(1, "") {
                        Err(unsent) => socket.send_text(&format!("{} {unsent}", unsent.kind())),
                        Ok(()) => socket.send_text("closed with 1"),
                    },
                    "close" => socket.close(4000, "bye"),
                    _ => Ok(()),
                };
                if ["bytes", "unsent", "close"].contains(&text.as_str()) {
                    return;
                }
                for room in socket.tags() {
                    if text == "end" {
                        object.let_go(room);
                        continue;
                    }
                    for one in object.sockets(room) {
                        // A socket that is closing takes nothing, and needs
                        // nothing more.
                        let _sent = one.send_text(&text);
                    }
                    let event = Frame::message(&text);
                    for stream in object.streams(room) {
                        // A stream that keeps as many events as it may
                        // misses this one, so that no client that reads
                        // slowly holds the room back.
                        let _published = stream.try_send(&event);
                    }
                }
            })
        }

        fn closed<'a>(
            &'a self,
            object: &'a Object,
            socket: Socket,
            code: u16,
            reason: &'a str,
        ) -> Handled<'a> {
            Box::pin(async move {
                let event = Frame::message(&format!("closed {code} {reason}"));
                for room in socket.tags() {
                    for stream in object.streams(room) {
                        let _published = stream.try_send(&event);
                    }
                }
            })
        }
    }

    /// Who is sent the Worker's webhooks: one that takes them, and whose key
    /// is being replaced, and one whose address leads inside.
    struct Subscribed;

    impl Subscribers for Subscribed {
        fn find(
            &self,
            id: &SubscriberId,
        ) -> impl Future<Output = Result<Option<Subscriber>, Failure>> + Send {
            let address = match id.as_str() {
                "hooked" => "https://hooked.out-there/words",
                _ => "https://10.0.0.5/words",
            };
            let subscriber = Subscriber::new(address, Secret::new("whsec_QUFBQUFBQUE="))
                .retiring(Secret::new("whsec_QkJCQkJCQkI="));
            std::future::ready(Ok(Some(subscriber)))
        }

        fn told(&self, _: &Notice) -> impl Future<Output = Result<(), Failure>> + Send {
            std::future::ready(Ok(()))
        }
    }

    /// The Worker's webhooks, kept in D1 and sent through `fetch`.
    type Hooks = Webhooks<Subscribed, FetchHttp, Timed<FetchTimer>, Arc<D1>, SystemClock, Undrawn>;

    /// `app`, sending its webhooks every five minutes.
    fn hooked(app: App<Notes>, db: &Arc<D1>) -> Result<App<Notes>, Box<dyn Error>> {
        let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
        let client = lunarlight_egress_fetch::client(policy)?;
        let hooks: Hooks = Webhooks::new(Subscribed, client, Arc::clone(db), SystemClock, Undrawn)?;
        let every_five = Schedule::new(Cron::parse("*/5 * * * *")?, TimeZone::UTC);
        let app = app.run_webhooks(Arc::new(hooks), every_five)?;
        Ok(app.post("/hooks/{word}", tell)?.get("/hooks", hooks_kept)?)
    }

    /// Writes a webhook that tells both subscribers of a word.
    async fn tell(
        Sending(hooks): Sending<Hooks>,
        notes: Arc<Notes>,
        Param(word): Param<Written>,
    ) -> Result<StatusCode, StatusCode> {
        let failed = StatusCode::INTERNAL_SERVER_ERROR;
        let id = MessageId::new(&word).map_err(|_| StatusCode::BAD_REQUEST)?;
        let event = words().map_err(|_| failed)?.outgoing(id, &Word(word));
        let to = ["hooked", "inside"].map(SubscriberId::new);
        let to = to.iter().flatten();
        let written = hooks.statements(to, &event.map_err(|_| failed)?);
        let written = notes.db.transaction(written.map_err(|_| failed)?).await;
        written.map_err(|_| failed)?;
        Ok(StatusCode::ACCEPTED)
    }

    /// What each subscriber was sent and answered.
    async fn hooks_kept(notes: Arc<Notes>) -> Result<String, StatusCode> {
        let told = "SELECT subscriber || ':' || id || ':' || state || ':' || COALESCE(answer, '') FROM lunarlight_webhook_delivery ORDER BY subscriber";
        listed(notes, told).await
    }

    /// `app`, answering its liveness, its readiness over `db`, and doctor's
    /// report to a bearer token of its operator's.
    fn checked(app: App<Notes>, db: &Arc<D1>) -> Result<App<Notes>, RouteError> {
        let health = Health::new("moth worker doctor")
            .ready(D1Answers(Arc::clone(db)))
            .reported(TokenKey);
        app.liveness("/livez")?
            .readiness("/readyz", &health)?
            .doctor::<Bearer>("/doctor", &health)
    }

    /// The store sessions are kept in, in `db`.
    type SessionKv = Arc<SqlKv<Arc<D1>>>;

    /// How the Worker's bearer tokens and sessions are checked: tokens
    /// made for an operator under its secret `TOKEN_KEY`, and sessions
    /// kept in `db` as long as its variable `SESSION_SECONDS` says, at
    /// most.
    fn signing(env: &Env, db: &Arc<D1>) -> Result<(Bearers, Sessions, SessionKv), Box<dyn Error>> {
        let key = SharedKey::from_text(&env.secret("TOKEN_KEY")?)?;
        let bearers = Bearers::new(Keys::new().hmac("ops-1", key)?, "operator");
        let lasting = Duration::from_secs(env.var("SESSION_SECONDS")?.parse()?);
        let kv = Arc::new(SqlKv::new(Arc::clone(db), "sessions"));
        Ok((bearers, Sessions::new().absolute(lasting), kv))
    }

    /// `app`, admitting each request's bearer token and its session, kept
    /// in `kv`, whose table it lays out as it starts, and its routes that
    /// begin a session and read who is signed in.
    fn signed_in(
        app: App<Notes>,
        bearers: Bearers,
        sessions: Sessions,
        kv: &SessionKv,
    ) -> Result<App<Notes>, RouteError> {
        let laid = Arc::clone(kv);
        let (verifier, held) = (RustCrypto::new(Undrawn), sessions.clone());
        app.bearers(bearers, verifier, SystemClock, held, Arc::clone(kv))
            .sessions(sessions, Arc::clone(kv), SystemClock)
            .starting("sessions", async move { laid.lay_out().await })
            .post("/sign-in/{subject}", sign_in)?
            .get("/me", me)?
            .get("/whoami", whoami)
    }

    /// The application's tables, laid out in `db` as it starts.
    async fn laid_out(db: Arc<D1>) -> Result<Vec<Answer>, StoreError> {
        let tables = [
            "CREATE TABLE IF NOT EXISTS notes (word TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS queued (said TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS placed (word TEXT NOT NULL PRIMARY KEY)",
            "CREATE TABLE IF NOT EXISTS fired (name TEXT NOT NULL, due INTEGER NOT NULL)",
            "CREATE TABLE IF NOT EXISTS flowed (said TEXT NOT NULL)",
        ];
        let statements = tables
            .into_iter()
            .map(|table| Statement::change(table, Vec::new()))
            .collect();
        db.transaction(statements).await
    }

    /// The queues the Worker keeps itself in `db`, which its cron trigger
    /// polls.
    type Table = SqlQueue<Arc<D1>, SystemClock>;

    /// `app`, whose start lays the queues' table out in `db` and sends it the
    /// word `polled`, once; and that table.
    fn polled(app: App<Notes>, db: &Arc<D1>) -> Result<(App<Notes>, Arc<Table>), Box<dyn Error>> {
        let table = SqlQueue::new(Arc::clone(db), SystemClock, Duration::from_mins(5))?;
        let table = Arc::new(table);
        let (laid, sent) = (Arc::clone(&table), Arc::clone(&table));
        let (work, id) = (work()?, MessageId::new("polled")?);
        let word = work.outgoing(id, &Word("polled".to_owned()))?;
        let app = app
            .starting("queues", async move { laid.lay_out().await })
            .starting(
                "polled",
                async move { sent.send(work.name(), vec![word]).await },
            );
        Ok((app, table))
    }

    /// The counter of requests to `/counted`, of a meter of delta points,
    /// and what writes them to the Analytics Engine dataset `METRICS`.
    fn metered(env: &Env) -> Result<(Counter, Analytics), Box<dyn Error>> {
        let meter = Metering::new("notes", Redactor::builder().build()?, Temporality::Delta)
            .start(SystemClock);
        let analytics = Analytics::new(env.binding("METRICS")?, &meter)?;
        let counted = meter.counter("notes.counted", "Requests to /counted.", "{request}");
        Ok((counted, analytics))
    }

    fn build(env: &Env) -> Result<Worker<Notes, Held>, Box<dyn Error>> {
        let db = Arc::new(env.d1("DB")?);
        let queue = work()?;
        let dead = Queue::new(QueueName::new("dead")?, words()?.also(UNREAD));
        let outbox = Outbox::new(Arc::clone(&db), SystemClock, Duration::from_mins(5))?;
        let (outbox, receivers) = (Arc::new(outbox), paid(&db)?);
        let orders_flow = Flow::new(WorkflowName::new("orders")?);
        let (bearers, sessions, kv) = signing(env, &db)?;
        let (counted, analytics) = metered(env)?;
        let shown = Arc::new(OnceLock::new());
        let context = Notes {
            db: Arc::clone(&db),
            files: env.r2("FILES")?,
            queues: queues(env)?,
            outbox: Arc::clone(&outbox),
            paid: receivers.topic(),
            kept: env.object_sql("HELD", "kept")?,
            orders: orders_flow.clone(),
            flows: env.workflows("FLOWS")?,
            sessions: sessions.clone(),
            kv: Arc::clone(&kv),
            counted,
            analytics: analytics.clone(),
            shown: Arc::clone(&shown),
        };
        let worked = {
            let db = Arc::clone(&db);
            move |received: Received<Word>| {
                let db = Arc::clone(&db);
                async move {
                    let attempt = received.attempt();
                    let word = received.into_message().0;
                    match word.as_str() {
                        "never" => return Err(Failure::never("gone")),
                        "again" if attempt == 1 => {
                            return Err(Failure::after("busy", Duration::from_secs(3)));
                        }
                        _ => {}
                    }
                    kept_said(&db, format!("{word}:{attempt}"))
                        .await
                        .map_err(Failure::again)
                }
            }
        };
        let buried = {
            let db = Arc::clone(&db);
            move |received: Received<Dead>| {
                let db = Arc::clone(&db);
                async move {
                    let word = received.into_message().0;
                    kept_said(&db, format!("dead:{word}"))
                        .await
                        .map_err(Failure::again)
                }
            }
        };
        let every_five = Schedule::new(Cron::parse("*/5 * * * *")?, TimeZone::UTC);
        let (app, table) = polled(App::new(context), &db)?;
        let app = signed_in(routed(app, env)?, bearers, sessions, &kv)?;
        let app = outboxed(hooked(checked(app, &db)?, &db)?, outbox, receivers)?
            .log(Console)
            .listening(Listening::here(env.var("PORT")?.parse()?))
            .limits(Limits::new().body(16))
            .starting("tables", laid_out(Arc::clone(&db)))
            .after(analytics)
            .get("/hello", hello)?
            .get("/counted", count)?
            .get("/shown", show)?
            .get("/rooms/{room}/hello", room)?
            .get("/rooms/{room}/counted", count)?
            .post("/notes", note)?
            .get("/notes", notes)?
            .get("/files", files)?
            .post("/queue/{word}", send)?
            .get("/queued", queued)?
            .get("/fired", fired)?
            .post("/kept/{word}", keep)?
            .get("/kept", kept)?
            .post("/flows/{id}", order)?
            .get("/flows/{id}", ordered)?
            .get("/flowed", flowed)?
            .events("/ticks", ticks)?
            .events("/rooms/{room}/ticks", ticks)?
            .events("/rooms/{room}/stream", listen)?
            .socket("/echo", echo)?
            .keep_workflows(orders(orders_flow, Arc::clone(&db))?)
            .schedule("tick", every_five, tick)?
            .queue(Consumer::new(queue, worked, Undrawn))?
            .queue(Consumer::new(dead, buried, Undrawn))?;
        let served = answering(Worker::new(app))
            .polling(table, 5)
            .dead_letters("DEAD")
            .forward("HELD", room_of)
            .connections(Rooms);
        // What a binding the Worker lacks says, beside how the glue shows
        // itself, set once, as the Worker is built once each isolate.
        let unbound = env
            .binding("NOWHERE")
            .err()
            .map(|unbound| format!("{} {} {unbound}", unbound.kind(), unbound.name()));
        let _set = shown.set(format!("{env:?}\n{served:?}\n{unbound:?}"));
        Ok(served)
    }

    serve!(build);
}
