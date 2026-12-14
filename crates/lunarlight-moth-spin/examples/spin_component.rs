//! A small application as a Spin component, which `tests/spin.mjs` serves
//! in Spin over its SQLite or over a Postgres server: a greeting, an echo
//! held to a body limit, a queue a request sends to and a tick consumes,
//! and a job each tick runs once a minute. Each of the last two adds to a
//! mark in a table, which a request reads back.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::fmt;
    use std::sync::Arc;

    use http::StatusCode;
    use lunarlight_json::{New, Node};
    use lunarlight_moth::{App, Body, Fired, Limits, Path};
    use lunarlight_moth_queue::{
        AppQueues, Consumer, Failure, Message, MessageId, Queue, QueueName, Received, Unfit,
    };
    use lunarlight_moth_spin::{Host, HostQueue, HostSql};
    use lunarlight_rand::SystemRandom;
    use lunarlight_schedule::{Cron, Schedule};
    use lunarlight_store::{Answer, Migration, Sql, Statement, StoreError, Value, migrate};

    /// The table of the marks, by name.
    const MARKS: &str =
        "CREATE TABLE example_marks (name TEXT NOT NULL PRIMARY KEY, count BIGINT NOT NULL)";

    /// What the handlers, the consumer and the job reach.
    struct Context {
        sql: HostSql,
        queue: HostQueue,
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
    async fn queue(context: Arc<Context>, path: Path) -> StatusCode {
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

    fn app(host: &Host) -> Result<App<Context>, Unbuilt> {
        let sql = host.sql();
        let queue = host.queue().map_err(|_| Unbuilt("the queue"))?;
        let consumed = sql.clone();
        let consumer = move |received: Received<Mark>| {
            let (sql, name) = (consumed.clone(), received.message().0.clone());
            async move { add(&sql, &name).await.map_err(Failure::again) }
        };
        let every = Cron::parse("* * * * *").map_err(|_| Unbuilt("the job's schedule"))?;
        let every = Schedule::new(every, jiff::tz::TimeZone::UTC);
        let laid = sql.clone();
        App::new(Context { sql, queue })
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
            .and_then(|app| app.post("/queue/{name}", queue))
            .and_then(|app| app.get("/marks/{name}", read))
            .map_err(|_| Unbuilt("a route"))
    }

    lunarlight_moth_spin::export!(app);
}
