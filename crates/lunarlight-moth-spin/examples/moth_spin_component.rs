//! A small application as a Spin component, which `tests/spin.mjs` serves
//! in Spin over its SQLite or over a Postgres server: a greeting, an echo
//! held to a body limit, a queue a request sends to and a tick consumes,
//! in a table of its database and in a key-value store of Spin's alike,
//! and a job each tick runs once a minute. Each of the last two adds to a
//! mark in a table, which a request reads back. Webhooks a request writes
//! and a job sends, whose records a request reads. Its health: liveness,
//! readiness over its database, and doctor's report to a bearer token of
//! an operator's alone. Work a request leaves to be done after its answer,
//! which then waits for what never comes. And how its host shows itself,
//! which is nothing of a secret.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::fmt;
    use std::sync::{Arc, OnceLock};
    use std::task::Poll;
    use std::time::Duration;

    use http::StatusCode;
    use lunarlight_clock::SystemClock;
    use lunarlight_crypto::SharedKey;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_doctor::{Check, Finding};
    use lunarlight_egress::{NoResolver, Outward, Policy};
    use lunarlight_egress_wasi::WasiHttp;
    use lunarlight_json::{New, Node};
    use lunarlight_moth::{
        After, AnswerStream, App, Body, Fired, Health, Holds, Limits, Param, Parameter, Pieces,
        StreamBounds, Then,
    };
    use lunarlight_moth_auth::{AppAuth, Bearer};
    use lunarlight_moth_queue::AppQueues;
    use lunarlight_moth_spin::{Config, Host, HostKvQueue, HostQueue, HostSql, Variables};
    use lunarlight_moth_webhook::{AppWebhooks, Sending};
    use lunarlight_port::Boxed;
    use lunarlight_queue::{
        Consumer, Envelope, Message, MessageId, Queue, QueueName, Received, Sender, Unfit,
        WorkError,
    };
    use lunarlight_rand::{SystemRandom, Undrawn};
    use lunarlight_schedule::{Cron, Schedule};
    use lunarlight_secret::{EnvSecrets, Secret, Secrets as _};
    use lunarlight_settings::Error;
    use lunarlight_signin::Bearers;
    use lunarlight_store::{Answer, Migration, Sql, Statement, StoreError, Value, migrate};
    use lunarlight_token::Keys;
    use lunarlight_webhook_sender::{Notice, Subscriber, SubscriberId, Subscribers, Webhooks};

    /// The table of the marks, by name.
    const MARKS: &str =
        "CREATE TABLE example_marks (name TEXT NOT NULL PRIMARY KEY, count BIGINT NOT NULL)";

    /// What the handlers, the consumer and the job reach, and how the
    /// host the application was built over shows itself.
    struct Context {
        sql: HostSql,
        queue: HostQueue,
        kv_queue: Arc<HostKvQueue>,
        hooks: Arc<Hooks>,
        shown: String,
        left: Arc<OnceLock<String>>,
    }

    /// The webhooks it sends, which a handler takes as `Sending`.
    impl Holds<Arc<Hooks>> for Context {
        fn part(&self) -> Arc<Hooks> {
            Arc::clone(&self.hooks)
        }
    }

    /// The work a request leaves for after its answer: a mark of the name it
    /// left, and then a wait for what never comes, which the host cuts.
    struct Left {
        sql: HostSql,
        name: Arc<OnceLock<String>>,
    }

    impl After for Left {
        fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
            let (sql, name) = (self.sql.clone(), self.name.get()?.clone());
            Some(Box::pin(async move {
                add(&sql, &name).await.ok();
                std::future::pending::<()>().await;
            }))
        }
    }

    /// Whether the database answers: what the component cannot serve
    /// without.
    struct Database(HostSql);

    impl Check for Database {
        fn id(&self) -> &'static str {
            "database.reachable"
        }

        fn title(&self) -> &'static str {
            "The database"
        }

        fn run(&self) -> impl Future<Output = Finding> + Send {
            let asked = self
                .0
                .transaction(vec![Statement::query("SELECT 1", Vec::new())]);
            async move {
                match asked.await {
                    Ok(_) => Finding::ok("The database answers."),
                    Err(_) => Finding::fail(
                        "The database does not answer.",
                        "No mark can be read or written, and no message consumed.",
                        "Correct DATABASE_URL, or give the component Spin's SQLite.",
                    ),
                }
            }
        }
    }

    /// A message of the queue `marks`: the name of the mark it adds to.
    struct Mark(String);

    impl Message for Mark {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::String(&self.0))
        }

        fn read(node: Node<'_>) -> Result<Self, Unfit> {
            let name = node
                .as_str()
                .ok_or_else(|| Unfit::new("it is no mark's name"))?;
            Ok(Self(name.to_owned()))
        }
    }

    fn marks() -> Result<Queue<Mark>, Unbuilt> {
        let name = QueueName::new("marks").map_err(|_| Unbuilt("the queue's name"))?;
        let envelope = Envelope::new("https://marks.example", "example.mark.added")
            .map_err(|_| Unbuilt("the queue's envelope"))?;
        Ok(Queue::new(name, envelope))
    }

    /// Adds one to the mark `name`.
    async fn add(sql: &HostSql, name: &str) -> Result<(), StoreError> {
        let dialect = sql.dialect();
        let text = format!(
            "INSERT INTO example_marks (name, count) VALUES ({}, 1) ON CONFLICT (name) DO UPDATE SET count = example_marks.count + 1",
            dialect.at(1)
        );
        let added = Statement::change(text, vec![name.into()]);
        sql.transaction(vec![added]).await.map(|_| ())
    }

    async fn hello() -> &'static str {
        "hello"
    }

    async fn echo(body: Body) -> Vec<u8> {
        body.into_vec()
    }

    /// An answer of 16 MiB, which is more than whatever lies between it and a
    /// client that reads nothing holds.
    async fn long(answer: AnswerStream) -> Pieces {
        answer.sized(1, 16 << 20, |mut writer| async move {
            for _ in 0..16 {
                writer.send(vec![b'a'; 1 << 20]).await?;
            }
            writer.end()
        })
    }

    /// How the host shows itself: its configuration, and nothing of the
    /// database's address or of a secret.
    async fn shown(context: Arc<Context>) -> String {
        context.shown.clone()
    }

    /// The mark a path names.
    struct MarkName;

    impl Parameter for MarkName {
        const NAME: &str = "name";
        type Value = String;
    }

    /// Sends a mark of the name in the path to the queue, under that name
    /// as its id.
    async fn send(context: Arc<Context>, Param(name): Param<MarkName>) -> StatusCode {
        sent(&context.queue, name).await
    }

    /// The same, to the queue kept in the key-value store.
    async fn send_kv(context: Arc<Context>, Param(name): Param<MarkName>) -> StatusCode {
        sent(&context.kv_queue, name).await
    }

    /// Leaves a mark of the name in the path to be added after the answer.
    async fn leave(context: Arc<Context>, Param(name): Param<MarkName>) -> StatusCode {
        context.left.set(name).ok();
        StatusCode::ACCEPTED
    }

    /// Sends a mark of `name` to `queue`.
    async fn sent(queue: &impl Sender, name: String) -> StatusCode {
        let Ok(id) = MessageId::new(&name) else {
            return StatusCode::BAD_REQUEST;
        };
        let Ok(marks) = marks() else {
            return StatusCode::INTERNAL_SERVER_ERROR;
        };
        match marks.send(queue, id, &Mark(name)).await {
            Ok(()) => StatusCode::ACCEPTED,
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The count of the mark in the path, `0` where it has none.
    async fn read(
        context: Arc<Context>,
        Param(name): Param<MarkName>,
    ) -> Result<String, StatusCode> {
        let dialect = context.sql.dialect();
        let text = format!(
            "SELECT count FROM example_marks WHERE name = {}",
            dialect.at(1)
        );
        let read = Statement::query(text, vec![name.into()]);
        let answers = context.sql.transaction(vec![read]).await;
        let rows = answers.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        match Answer::first(rows).rows.first().map(Vec::as_slice) {
            Some([Value::Integer(count)]) => Ok(count.to_string()),
            _ => Ok("0".to_owned()),
        }
    }

    /// The job: adds one to the mark `job`.
    async fn minutely(context: Arc<Context>, _: Fired) -> Result<(), StoreError> {
        add(&context.sql, "job").await
    }

    /// Who is sent the component's webhooks: one whose address leads inside,
    /// for each id that begins with `in-`, and one out on the internet, at a
    /// name nobody has, for each other.
    struct Subscribed;

    impl Subscribers for Subscribed {
        fn find(
            &self,
            id: &SubscriberId,
        ) -> impl Future<Output = Result<Option<Subscriber>, WorkError>> + Send {
            let address = if id.as_str().starts_with("in-") {
                "https://10.0.0.5/marks"
            } else {
                "https://hooked.out-there/marks"
            };
            let key = Secret::new("whsec_QUFBQUFBQUE=");
            std::future::ready(Ok(Some(Subscriber::new(address, key))))
        }

        fn told(&self, _: &Notice) -> impl Future<Output = Result<(), WorkError>> + Send {
            std::future::ready(Ok(()))
        }
    }

    /// The component's webhooks, kept in its database and sent through Spin.
    type Hooks = Webhooks<Subscribed, WasiHttp, NoResolver, HostSql, SystemClock, SystemRandom>;

    fn hooks(host: &Host) -> Result<Arc<Hooks>, Unbuilt> {
        let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
        let client = host.egress(policy).map_err(|_| Unbuilt("the client"))?;
        let hooks = Webhooks::new(Subscribed, client, host.sql(), SystemClock, SystemRandom);
        Ok(Arc::new(hooks.map_err(|_| Unbuilt("the webhooks"))?))
    }

    /// The two subscribers told of the mark `name`.
    fn subscribers(name: &str) -> Result<[SubscriberId; 2], StatusCode> {
        let of = |side: &str| SubscriberId::new(&format!("{side}-{name}"));
        match (of("in"), of("out")) {
            (Ok(inside), Ok(outside)) => Ok([inside, outside]),
            _ => Err(StatusCode::BAD_REQUEST),
        }
    }

    /// Writes a webhook that tells two subscribers of a mark.
    async fn tell(
        Sending(hooks): Sending<Hooks>,
        context: Arc<Context>,
        Param(name): Param<MarkName>,
    ) -> Result<StatusCode, StatusCode> {
        let failed = StatusCode::INTERNAL_SERVER_ERROR;
        let to = subscribers(&name)?;
        let id = MessageId::new(&name).map_err(|_| StatusCode::BAD_REQUEST)?;
        let event = marks().map_err(|_| failed)?.outgoing(id, &Mark(name));
        let written = hooks.statements(&to, &event.map_err(|_| failed)?);
        let written = context.sql.transaction(written.map_err(|_| failed)?);
        written.await.map_err(|_| failed)?;
        Ok(StatusCode::ACCEPTED)
    }

    /// What came of the webhook that told each of the two of a mark, a line
    /// for each, and none before it was tried.
    async fn told(
        Sending(hooks): Sending<Hooks>,
        Param(name): Param<MarkName>,
    ) -> Result<String, StatusCode> {
        let mut lines = Vec::new();
        for to in subscribers(&name)? {
            let records = hooks.records(&to, 1).await;
            for record in records.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)? {
                let said = record.said().unwrap_or("taken");
                lines.push(format!("{to} {}: {said}", record.state().name()));
            }
        }
        Ok(lines.join("\n"))
    }

    /// Why the application could not be built: which part.
    #[derive(Debug)]
    struct Unbuilt(&'static str);

    impl fmt::Display for Unbuilt {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{} could not be made", self.0)
        }
    }

    /// The component's configuration, read from its environment, which its
    /// manifest gives under `environment`.
    async fn config() -> Result<Config, Error> {
        Config::from_secrets(&EnvSecrets::from_env()).await
    }

    /// The key an operator's bearer tokens are signed with, `TOKEN_KEY` of
    /// the component's variables. Spin answers as the variable is asked for,
    /// so it answers when it is first polled.
    fn token_key() -> Result<Secret<String>, Unbuilt> {
        match lunarlight_port::poll_once(Variables.get("TOKEN_KEY")) {
            Poll::Ready(Ok(key)) => Ok(key),
            Poll::Ready(Err(_)) | Poll::Pending => Err(Unbuilt("the token's key")),
        }
    }

    fn app(host: &Host) -> Result<App<Context>, Unbuilt> {
        let sql = host.sql();
        let queue = host.queue().map_err(|_| Unbuilt("the queue"))?;
        let kv_queue = host
            .kv_queue("default")
            .map_err(|_| Unbuilt("the queue in the key-value store"))?;
        let marking = sql.clone();
        let consumer = move |received: Received<Mark>| {
            let (sql, name) = (marking.clone(), received.message().0.clone());
            async move { add(&sql, &name).await.map_err(WorkError::again) }
        };
        let hooks = hooks(host)?;
        let every = Cron::parse("* * * * *").map_err(|_| Unbuilt("the job's schedule"))?;
        let every = Schedule::new(every, jiff::tz::TimeZone::UTC);
        let laid = sql.clone();
        let left = Arc::new(OnceLock::new());
        let after = Left {
            sql: sql.clone(),
            name: Arc::clone(&left),
        };
        let health = Health::new("moth spin doctor").ready(Database(sql.clone()));
        let context = Context {
            sql,
            queue,
            kv_queue,
            hooks,
            shown: format!("{host:?}"),
            left,
        };
        // Doctor's report opens to a bearer token of an operator's, made
        // under the key the variables hold. Without one nothing could
        // open the route, so there is no component without one.
        let key = SharedKey::from_text(&token_key()?).map_err(|_| Unbuilt("the token's key"))?;
        let keys = Keys::new().hmac("ops-1", key);
        let keys = keys.map_err(|_| Unbuilt("the token's key"))?;
        App::new(context)
            .bearers_outliving_resets(
                Bearers::new(keys, "operator"),
                RustCrypto::new(Undrawn),
                SystemClock,
            )
            .map_err(|_| Unbuilt("the operator's tokens"))?
            .log(host.log())
            .after(after)
            // A few seconds, so that a client that sends or reads nothing is late
            // soon.
            .limits(
                Limits::new()
                    .body(1024)
                    .reading(StreamBounds::new(1024, Duration::from_secs(2)))
                    .writing(StreamBounds::new(16 << 20, Duration::from_secs(4))),
            )
            .starting("the table of the marks", async move {
                let layout = Migration::new("the marks", [MARKS]);
                migrate(&laid, "example-marks", &[layout]).await
            })
            .queue(Consumer::new(marks()?, consumer, SystemRandom))
            .map_err(|_| Unbuilt("the queue's consumer"))?
            .schedule("minutely", every.clone(), minutely)
            .and_then(|app| app.run_webhooks::<Hooks>(every))
            .map_err(|_| Unbuilt("a job"))?
            .get("/hello", hello)
            .and_then(|app| app.get("/long", long))
            .and_then(|app| app.post("/echo", echo))
            .and_then(|app| app.get("/shown", shown))
            .and_then(|app| app.post("/queue/{name}", send))
            .and_then(|app| app.post("/kv-queue/{name}", send_kv))
            .and_then(|app| app.get("/marks/{name}", read))
            .and_then(|app| app.post("/after/{name}", leave))
            .and_then(|app| app.post("/hooks/{name}", tell))
            .and_then(|app| app.get("/hooks/{name}", told))
            .and_then(|app| app.liveness("/livez"))
            .and_then(|app| app.readiness("/readyz", &health))
            .and_then(|app| app.doctor::<Bearer>("/doctor", &health))
            .map_err(|_| Unbuilt("a route"))
    }

    lunarlight_moth_spin::export!(app, config);
}
