//! An application whose handler writes a webhook and whose job sends it,
//! over SQLite; and those that lack a part.

use std::time::{Duration, SystemTime};

use lunarlight_egress::{Egress, Policy};
use lunarlight_http::{Headers, Method, Response};
use lunarlight_json::{New, Node};
use lunarlight_moth::{Runs, TestHost};
use lunarlight_queue::{Envelope, Message, MessageId, Unfit};
use lunarlight_rand::Undrawn;
use lunarlight_schedule::Schedule;
use lunarlight_secret::Secret;
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::schedule::utc;
use lunarlight_testkit::{FakeResolver, FakeSubscribers, ScriptedHttp, StoppedClock};
use lunarlight_webhook_sender::{RecordState, Subscriber, SubscriberId};

use super::*;

/// The webhooks of the application the tests start.
type Hooks = Webhooks<
    FakeSubscribers,
    Arc<ScriptedHttp>,
    FakeResolver,
    Arc<SqliteSql>,
    StoppedClock,
    Undrawn,
>;

const HOOK: &str = "https://billing.out-there/hooks";

/// An order that was placed, which says nothing more.
struct Placed;

impl Message for Placed {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::Null)
    }

    fn read(_: Node<'_>) -> Result<Self, Unfit> {
        Ok(Self)
    }
}

fn billing() -> SubscriberId {
    SubscriberId::new("billing").unwrap()
}

/// The webhooks in `sql`, sent through `http`.
fn hooks(sql: &Arc<SqliteSql>, http: &Arc<ScriptedHttp>) -> Arc<Hooks> {
    let subscriber = Subscriber::new(HOOK, Secret::new("whsec_AAAA"));
    let subscribers = FakeSubscribers::default().with(billing(), subscriber);
    let resolver = FakeResolver::default().with("billing.out-there", [[192, 88, 99, 10]]);
    let client = Egress::new(Arc::clone(http), resolver, Policy::STANDARD);
    let clock = StoppedClock::default();
    Arc::new(Webhooks::new(subscribers, client, Arc::clone(sql), clock, Undrawn).unwrap())
}

/// What the application holds.
struct Shop {
    sql: Arc<SqliteSql>,
    hooks: Arc<Hooks>,
}

impl Holds<Arc<Hooks>> for Shop {
    fn part(&self) -> Arc<Hooks> {
        Arc::clone(&self.hooks)
    }
}

/// Places an order, and writes the webhook that tells of it.
async fn place(Sending(hooks): Sending<Hooks>, shop: Arc<Shop>) -> &'static str {
    let placed = Envelope::new("https://shop.example/orders", "example.shop.order.placed");
    let id = MessageId::new("order-7").unwrap();
    let event = placed.unwrap().outgoing(id, &Placed).unwrap();
    let statements = hooks.statements([&billing()], &event).unwrap();
    shop.sql.transaction(statements).await.unwrap();
    "placed"
}

fn minute() -> Schedule {
    utc("* * * * *").unwrap()
}

#[tokio::test]
async fn webhooks_chosen_as_a_program_starts_are_asked_as_any_are() {
    let sql = Arc::new(SqliteSql::in_memory().unwrap());
    let http = Arc::new(ScriptedHttp::default());
    let chosen: Box<dyn DynSends + Send> = Box::new(hooks(&sql, &http));
    assert!(chosen.lay_out().await.unwrap() > 0);
    assert_eq!(chosen.lay_out().await.unwrap(), 0, "its tables are made");
    // Nothing is due, so the client is asked nothing.
    chosen.run().await.unwrap();
    http.finish().unwrap();
}

#[tokio::test]
async fn a_webhook_a_handler_writes_is_sent_from_the_job() {
    let sql = Arc::new(SqliteSql::in_memory().unwrap());
    let answer = Response::new(200, Headers::new(), "");
    let http = Arc::new(ScriptedHttp::default().answering(Method::Post, HOOK, answer));
    let hooks = hooks(&sql, &http);
    let shop = Shop {
        sql,
        hooks: Arc::clone(&hooks),
    };
    let app = App::new(shop).post("/orders", place).unwrap();
    let app = app.run_webhooks::<Hooks>(minute()).unwrap();
    let host = TestHost::start(app).await.unwrap();
    let held = Sending(Arc::clone(&hooks)).clone();
    assert_eq!(format!("{held:?}"), "Sending { .. }");
    let request = http::Request::post("/orders")
        .body(Vec::<u8>::new())
        .unwrap();
    let answer = host.app().answer(request).await;
    assert_eq!(answer.status(), 200);
    assert_eq!(http.sent().len(), 0, "it is sent by the job");
    let due = SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_mins(1))
        .unwrap();
    host.app().fire(JOB, due).await.unwrap();
    let records = hooks.records(&billing(), 9).await.unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].state(), RecordState::Taken);
    http.finish().unwrap();
}

#[tokio::test]
async fn an_application_that_writes_webhooks_and_sends_none_does_not_start() {
    let sql = Arc::new(SqliteSql::in_memory().unwrap());
    let http = Arc::new(ScriptedHttp::default());
    let hooks = hooks(&sql, &http);
    let app = App::new(Shop { sql, hooks })
        .post("/orders", place)
        .unwrap();
    let refused = app.start(Runs::everything()).await.err().unwrap();
    assert_eq!(refused.kind(), "unwired");
    assert_eq!(
        refused.to_string(),
        "the application lacks what its routes take: POST /orders takes \
         the webhooks it sends, which `AppWebhooks::run_webhooks` gives"
    );
    http.finish().unwrap();
}

#[tokio::test]
async fn a_host_that_runs_no_job_and_a_second_job_are_refused() {
    let sql = Arc::new(SqliteSql::in_memory().unwrap());
    let http = Arc::new(ScriptedHttp::default());
    let app = || {
        let shop = Shop {
            sql: Arc::clone(&sql),
            hooks: hooks(&sql, &http),
        };
        App::new(shop).run_webhooks::<Hooks>(minute()).unwrap()
    };
    let unrun = app().start(Runs::nothing()).await.err().unwrap();
    assert_eq!(unrun.kind(), "unrun");
    // Its job is all a host is left with.
    assert!(app().start(Runs::nothing().jobs()).await.is_ok());
    let twice = app().run_webhooks::<Hooks>(minute());
    assert!(matches!(twice.err(), Some(JobError::Repeated { name }) if name == JOB));
    http.finish().unwrap();
}
