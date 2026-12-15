//! A small application as a Spin component, which `tests/spin.mjs` serves
//! in Spin over its SQLite or over a Postgres server: a greeting, an echo
//! held to a body limit, a queue a request sends to and a tick consumes,
//! and a job each tick runs once a minute. Each of the last two adds to a
//! mark in a table, which a request reads back. Its health: liveness,
//! readiness over its database, and doctor's report to an operator alone.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::fmt;
    use std::pin::pin;
    use std::sync::Arc;
    use std::task::{self, Poll, Waker};

    use http::StatusCode;
    use lunarlight_json::{New, Node};
    use lunarlight_moth::doctor::{Check, Finding};
    use lunarlight_moth::{App, Body, Extract, Fired, Health, Incoming, Limits, Path};
    use lunarlight_moth_queue::{
        AppQueues, Consumer, Failure, Message, MessageId, Queue, QueueName, Received, Unfit,
    };
    use lunarlight_moth_spin::{Host, HostQueue, HostSql};
    use lunarlight_rand::SystemRandom;
    use lunarlight_schedule::{Cron, Schedule};
    use lunarlight_secret::{Secret, Secrets as _};
    use lunarlight_store::{Answer, Migration, Sql, Statement, StoreError, Value, migrate};

    /// The table of the marks, by name.
    const MARKS: &str =
        "CREATE TABLE example_marks (name TEXT NOT NULL PRIMARY KEY, count BIGINT NOT NULL)";

    /// What the handlers, the consumer and the job reach, and the key an
    /// operator reads doctor's report with, where its secrets hold one.
    struct Context {
        sql: HostSql,
        queue: HostQueue,
        operator: Option<Secret<String>>,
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

    /// An operator: a request whose `x-operator-key` is the secret
    /// `OPERATOR_KEY`, compared in time that says nothing of it, and `401`
    /// for any other, every request where the secrets hold no key.
    struct Operator;

    impl Extract<Context> for Operator {
        type Refused = StatusCode;

        fn extract(incoming: &Incoming, context: &Arc<Context>) -> Result<Self, StatusCode> {
            let presented = incoming.headers().get("x-operator-key");
            match (&context.operator, presented) {
                (Some(key), Some(presented)) if key.matches(presented.as_bytes()) => Ok(Self),
                _ => Err(StatusCode::UNAUTHORIZED),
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
        Ok(Queue::new(name))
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
        body.0
    }

    /// Sends a mark of the name in the path to the queue, under that name
    /// as its id.
    async fn send(context: Arc<Context>, path: Path) -> StatusCode {
        let name = path.get("name").unwrap_or_default().to_owned();
        let Ok(id) = MessageId::new(&name) else {
            return StatusCode::BAD_REQUEST;
        };
        let Ok(marks) = marks() else {
            return StatusCode::INTERNAL_SERVER_ERROR;
        };
        match marks.send(&context.queue, id, &Mark(name)).await {
            Ok(()) => StatusCode::ACCEPTED,
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The count of the mark in the path, `0` where it has none.
    async fn read(context: Arc<Context>, path: Path) -> Result<String, StatusCode> {
        let dialect = context.sql.dialect();
        let text = format!(
            "SELECT count FROM example_marks WHERE name = {}",
            dialect.at(1)
        );
        let name = path.get("name").unwrap_or_default();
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

    /// Why the application could not be built: which part.
    #[derive(Debug)]
    struct Unbuilt(&'static str);

    impl fmt::Display for Unbuilt {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{} could not be made", self.0)
        }
    }

    /// The operator's key, `OPERATOR_KEY` of the component's secrets,
    /// where they hold one. The environment is read as the secret is asked
    /// for, so it answers when it is first polled.
    fn operator_key(host: &Host) -> Option<Secret<String>> {
        let asked = pin!(host.secrets().get("OPERATOR_KEY"));
        match asked.poll(&mut task::Context::from_waker(Waker::noop())) {
            Poll::Ready(Ok(key)) => Some(key),
            Poll::Ready(Err(_)) | Poll::Pending => None,
        }
    }

    fn app(host: &Host) -> Result<App<Context>, Unbuilt> {
        let sql = host.sql();
        let queue = host.queue().map_err(|_| Unbuilt("the queue"))?;
        let marking = sql.clone();
        let consumer = move |received: Received<Mark>| {
            let (sql, name) = (marking.clone(), received.message().0.clone());
            async move { add(&sql, &name).await.map_err(Failure::again) }
        };
        let every = Cron::parse("* * * * *").map_err(|_| Unbuilt("the job's schedule"))?;
        let every = Schedule::new(every, jiff::tz::TimeZone::UTC);
        let laid = sql.clone();
        let health = Health::new("moth spin doctor").ready(Database(sql.clone()));
        let operator = operator_key(host);
        let context = Context {
            sql,
            queue,
            operator,
        };
        App::new(context)
            .log(host.log())
            .limits(Limits::new().body(1024))
            .starting("the table of the marks", async move {
                let layout = Migration::new("the marks", [MARKS]);
                migrate(&laid, "example-marks", &[layout]).await
            })
            .queue(Consumer::new(marks()?, consumer, SystemRandom))
            .map_err(|_| Unbuilt("the queue's consumer"))?
            .schedule("minutely", every, minutely)
            .map_err(|_| Unbuilt("the job"))?
            .get("/hello", hello)
            .and_then(|app| app.post("/echo", echo))
            .and_then(|app| app.post("/queue/{name}", send))
            .and_then(|app| app.get("/marks/{name}", read))
            .and_then(|app| app.liveness("/livez"))
            .and_then(|app| app.readiness("/readyz", &health))
            .and_then(|app| app.doctor::<Operator>("/doctor", &health))
            .map_err(|_| Unbuilt("a route"))
    }

    lunarlight_moth_spin::export!(app);
}
