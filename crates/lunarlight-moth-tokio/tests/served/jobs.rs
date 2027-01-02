//! The jobs an application schedules and the wakes it leaves, run beside the
//! connections.

use std::num::NonZeroUsize;
use std::time::UNIX_EPOCH;

use lunarlight_clock::Timestamp;
use lunarlight_ledger::Ledger;
use lunarlight_moth::{Later, Leave, Refusal, Wake};
use lunarlight_store::{Answer, Value};

use super::*;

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
