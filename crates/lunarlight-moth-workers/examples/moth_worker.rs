//! A small application served as a Worker, which `tests/workerd.mjs` runs
//! inside workerd: its routes over D1 and a Durable Object's database, the
//! suite of the files port over an R2 bucket, a job a cron trigger fires, a
//! queue whose messages are done, tried again and set aside, a workflow
//! whose steps Cloudflare's Workflows record, a stream of events and a
//! WebSocket held in the isolate, the same stream answered in a Durable
//! Object, a room of sockets and streams held there, and its health:
//! liveness, readiness over D1, and doctor's report past an operator's key.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::sync::Arc;
    use std::time::{Duration, UNIX_EPOCH};

    use http::StatusCode;
    use http::request::Parts;
    use jiff::tz::TimeZone;
    use lunarlight_http::{Authorization, Headers, Listening};
    use lunarlight_json::{New, Node, Step};
    use lunarlight_moth::doctor::{Check, Finding};
    use lunarlight_moth::{
        App, EventStream, Events, Extract, Fired, Health, Held, Incoming, Limits, Path, Refusal,
        RouteError, Text, Upgrade, Upgraded,
    };
    use lunarlight_moth_queue::{
        AppQueues, Consumer, Failure, Message, MessageId, Queue, QueueName, Received, Tries, Unfit,
    };
    use lunarlight_moth_workers::d1::D1;
    use lunarlight_moth_workers::durable_object::Reached;
    use lunarlight_moth_workers::files_r2::R2Files;
    use lunarlight_moth_workers::{
        Connections, Console, Env, Handled, Object, Opened, Said, Socket, Worker, WorkersQueues,
        WorkersWorkflows, serve,
    };
    use lunarlight_moth_workflow::{
        self as workflow, AppWorkflows, Attempt, Flow, InstanceId, Started, Steps, Stop, Workflow,
        WorkflowName, Workflows,
    };
    use lunarlight_rand::Undrawn;
    use lunarlight_schedule::{Cron, Schedule};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_socket::{Received as Heard, WebSocket as _};
    use lunarlight_sse::Frame;
    use lunarlight_store::{Answer, Sql, Statement, StoreError, Value};
    use lunarlight_testkit::conformance::files_conformance;
    use lunarlight_testkit::hosted::said;
    use send_wrapper::SendWrapper;

    /// What the handlers use: the D1 database, the queue it sends to, the
    /// database of the Durable Object `kept`, the workflow of orders with
    /// the Workflow its instances run in, the files of an R2 bucket, and
    /// the key an operator reads doctor's report with.
    struct Notes {
        db: Arc<D1>,
        files: R2Files,
        queues: WorkersQueues,
        kept: Reached,
        orders: Flow<String>,
        flows: WorkersWorkflows,
        operator: Secret<String>,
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

    /// The workflow of an order of `word`: its charge, which is busy at its
    /// first try and done at its second, or refused for good where the
    /// word is `never`; a second's cool-off; and its word written down
    /// with the try its charge took.
    fn orders(flow: Flow<String>, db: Arc<D1>) -> Result<Workflows, workflow::Doubled> {
        let body = move |steps: Steps, word: String| {
            let db = Arc::clone(&db);
            async move {
                let refused = word == "never";
                let charge = move |attempt: Attempt| async move {
                    match attempt.number() {
                        _ if refused => Err(workflow::Failure::never("the card was refused")),
                        1 => Err(workflow::Failure::after("busy", Duration::from_secs(1))),
                        took => Ok(took.to_string()),
                    }
                };
                let took: String = steps
                    .run("charge", workflow::Tries::STANDARD, charge)
                    .await?;
                steps.sleep("cool off", Duration::from_secs(1)).await?;
                let ship = move |_: Attempt| {
                    let (db, said) = (Arc::clone(&db), format!("{word}:{took}"));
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

    /// The instance a request's path names, `/flows/{id}`.
    fn instance(path: &Path) -> Result<InstanceId, StatusCode> {
        let id: String = path.parse("id").map_err(|_| StatusCode::BAD_REQUEST)?;
        InstanceId::new(&id).map_err(|_| StatusCode::BAD_REQUEST)
    }

    /// Starts an order of the body's word, once under its id.
    async fn order(
        notes: Arc<Notes>,
        path: Path,
        Text(word): Text,
    ) -> Result<StatusCode, StatusCode> {
        let id = instance(&path)?;
        let started = notes.orders.start(&notes.flows, &id, &word).await;
        match started.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)? {
            Started::Created => Ok(StatusCode::CREATED),
            Started::Already => Ok(StatusCode::OK),
        }
    }

    /// Where an order stands, by the name of its status.
    async fn ordered(notes: Arc<Notes>, path: Path) -> Result<String, StatusCode> {
        let id = instance(&path)?;
        let status = notes.orders.status(&notes.flows, &id).await;
        let status = status.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let status = status.ok_or(StatusCode::NOT_FOUND)?;
        Ok(status.name().to_owned())
    }

    async fn flowed(notes: Arc<Notes>) -> Result<String, StatusCode> {
        listed(notes, "SELECT said FROM flowed ORDER BY said").await
    }

    async fn hello() -> &'static str {
        "hello from a Worker"
    }

    async fn room(path: Path) -> Result<String, Refusal> {
        let room: String = path.parse("room")?;
        Ok(format!("hello from {room}"))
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

    /// That the operator's key is set, which doctor's report alone says,
    /// and never the key.
    struct OperatorKey;

    impl Check for OperatorKey {
        fn id(&self) -> &'static str {
            "operator.key"
        }

        fn title(&self) -> &'static str {
            "The operator's key"
        }

        fn run(&self) -> impl Future<Output = Finding> + Send {
            std::future::ready(Finding::ok("The key is set.").withheld("OPERATOR_KEY"))
        }
    }

    /// An operator: a request whose bearer token is the Worker's secret
    /// `OPERATOR_KEY`, compared in time that says nothing of it, and `401`
    /// for any other.
    struct Operator;

    impl Extract<Notes> for Operator {
        type Refused = StatusCode;

        fn extract(incoming: &Incoming, notes: &Arc<Notes>) -> Result<Self, StatusCode> {
            let presented = Authorization::read(&Headers::from(incoming.headers()));
            match presented.as_ref().and_then(Authorization::bearer) {
                Some(token) if notes.operator.matches(token.expose().as_bytes()) => Ok(Self),
                _ => Err(StatusCode::UNAUTHORIZED),
            }
        }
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

    async fn send(notes: Arc<Notes>, path: Path) -> Result<StatusCode, StatusCode> {
        let word: String = path.parse("word").map_err(|_| StatusCode::BAD_REQUEST)?;
        let id = MessageId::new(&word).map_err(|_| StatusCode::BAD_REQUEST)?;
        let queue = QueueName::new("work").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Queue::new(queue)
            .send(&notes.queues, id, &Word(word))
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(StatusCode::ACCEPTED)
    }

    /// The table of the Durable Object's database, made where it is not.
    const KEPT: &str = "CREATE TABLE IF NOT EXISTS kept (word TEXT NOT NULL)";

    async fn keep(notes: Arc<Notes>, path: Path) -> Result<StatusCode, StatusCode> {
        let word: String = path.parse("word").map_err(|_| StatusCode::BAD_REQUEST)?;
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
    /// streams let go of where the text is `end`.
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

        fn said<'a>(&'a self, object: &'a Object, socket: Socket, said: Said) -> Handled<'a> {
            Box::pin(async move {
                let Said::Text(text) = said else {
                    return;
                };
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
    }

    /// `app`, answering its liveness, its readiness over `db`, and doctor's
    /// report to its operator.
    fn checked(app: App<Notes>, db: &Arc<D1>) -> Result<App<Notes>, RouteError> {
        let health = Health::new("moth worker doctor")
            .ready(D1Answers(Arc::clone(db)))
            .reported(OperatorKey);
        app.liveness("/livez")?
            .readiness("/readyz", &health)?
            .doctor::<Operator>("/doctor", &health)
    }

    fn build(env: &Env) -> Result<Worker<Notes, Held>, Box<dyn Error>> {
        let db = Arc::new(env.d1("DB")?);
        let queue = QueueName::new("work")?;
        let dead = QueueName::new("dead")?;
        let orders_flow = Flow::new(WorkflowName::new("orders")?);
        let context = Notes {
            db: Arc::clone(&db),
            files: env.r2("FILES")?,
            queues: env.queues(&[(queue.clone(), "WORK")])?,
            kept: env.object_sql("HELD", "kept")?,
            orders: orders_flow.clone(),
            flows: env.workflows("FLOWS")?,
            operator: env.secret("OPERATOR_KEY")?,
        };
        let tables = Arc::clone(&db);
        let made = async move {
            let tables_of = [
                "CREATE TABLE IF NOT EXISTS notes (word TEXT NOT NULL)",
                "CREATE TABLE IF NOT EXISTS queued (said TEXT NOT NULL)",
                "CREATE TABLE IF NOT EXISTS fired (name TEXT NOT NULL, due INTEGER NOT NULL)",
                "CREATE TABLE IF NOT EXISTS flowed (said TEXT NOT NULL)",
            ];
            let statements = tables_of
                .into_iter()
                .map(|table| Statement::change(table, Vec::new()))
                .collect();
            tables.transaction(statements).await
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
                            return Err(Failure::after("busy", Duration::from_secs(1)));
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
            move |received: Received<Word>| {
                let db = Arc::clone(&db);
                async move {
                    let word = received.into_message().0;
                    kept_said(&db, format!("dead:{word}"))
                        .await
                        .map_err(Failure::again)
                }
            }
        };
        let tries = Tries {
            attempts: 3,
            ..Tries::STANDARD
        };
        let every_five = Schedule::new(Cron::parse("*/5 * * * *")?, TimeZone::UTC);
        let app = checked(App::new(context), &db)?
            .log(Console)
            .listening(Listening::here(env.var("PORT")?.parse()?))
            .limits(Limits::new().body(16))
            .starting("tables", made)
            .get("/hello", hello)?
            .get("/rooms/{room}/hello", room)?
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
            .queue(Consumer::new(
                Queue::new(queue).tries(tries),
                worked,
                Undrawn,
            ))?
            .queue(Consumer::new(Queue::new(dead), buried, Undrawn))?;
        Ok(Worker::new(app)
            .dead_letters("DEAD")
            .forward("HELD", room_of)
            .connections(Rooms))
    }

    serve!(build);
}
