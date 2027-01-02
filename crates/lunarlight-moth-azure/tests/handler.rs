//! The handler as the Functions host reaches it: a client's request and a
//! timer's invocation sent to it over HTTP, and the port it is told.

#![cfg(test)]

use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use jiff::tz::TimeZone;
use lunarlight_moth::{App, Fired, Response, Wake};
use lunarlight_moth_azure::{Azure, PORT, PrefixError, handler_address};
use lunarlight_moth_hyper::testing::{Errand, errand_queue, kept, said};
use lunarlight_moth_hyper::{Connections, HostError};
use lunarlight_moth_queue::AppQueues as _;
use lunarlight_queue::{Consumer, Received, WorkError};
use lunarlight_rand::Undrawn;
use lunarlight_redact::Redactor;
use lunarlight_schedule::{Cron, Schedule};
use lunarlight_secret::EnvSecrets;
use lunarlight_settings::Reader;
use lunarlight_testkit::{answered, pairs};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

/// How many times the tests' job ran.
type Count = Arc<Mutex<u32>>;

/// A job that counts its runs.
async fn tidy(runs: Arc<Count>, _: Fired) -> Result<(), io::Error> {
    *runs.lock().unwrap() += 1;
    Ok(())
}

/// What the handler on `port` answers to `method` of `path` with `body`,
/// as its first line and its body.
async fn sent(port: u16, method: &str, path: &str, body: &str) -> (String, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let first = head.lines().next().unwrap().to_owned();
    (first, body.to_owned())
}

/// Half past four in the morning, on UTC's wall clock.
fn early() -> Schedule {
    Schedule::new(Cron::parse("30 4 * * *").unwrap(), TimeZone::UTC)
}

#[tokio::test(flavor = "current_thread")]
async fn a_client_s_request_is_the_application_s_and_a_timer_s_its_job_s() {
    let runs = Arc::new(Mutex::new(0));
    let app = App::new(Arc::clone(&runs))
        .get("/api/tidy", || async { "the application's" })
        .unwrap()
        .schedule("tidy", early(), tidy)
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (notes, lines) = kept(None);
    let mut connections = Connections::new();
    connections.held = 400;
    let azure = Azure::new()
        .route_prefix("api")
        .connections(connections)
        .grace(Duration::from_secs(1))
        .notes(move |line| (notes.sink)(line))
        .redactor(Redactor::builder().build().unwrap());
    assert_eq!(
        format!("{azure:?}"),
        format!("Azure {{ connections: {connections:?}, grace: 1s, .. }}")
    );
    assert_eq!(
        format!("{:?}", Azure::default()),
        format!("{:?}", Azure::new()),
        "a default handler is a new one"
    );
    let (stop, stopped) = oneshot::channel::<()>();
    let asked = async move {
        let (status, body) = sent(port, "GET", "/api/tidy", "").await;
        assert_eq!(status, "HTTP/1.1 200 OK");
        assert_eq!(body, "the application's");
        let invocation = r#"{"Data":{},"Metadata":{"sys":{"UtcNow":"2026-12-14T03:00:00Z"}}}"#;
        let (status, body) = sent(port, "POST", "/tidy", invocation).await;
        assert_eq!(status, "HTTP/1.1 200 OK");
        assert_eq!(body, r#"{"Outputs":{},"Logs":[],"ReturnValue":null}"#);
        // A client's request to the path of an invocation is the
        // application's, under the route prefix.
        let (status, _) = sent(port, "POST", "/api/tidy", invocation).await;
        assert_eq!(status, "HTTP/1.1 405 Method Not Allowed");
        stop.send(()).unwrap();
    };
    let stopping = async move {
        stopped.await.ok();
    };
    let (served, ()) = tokio::join!(azure.serve_on(app, listener, stopping), asked);
    served.unwrap();
    assert_eq!(*runs.lock().unwrap(), 1);
    let said = said(&lines);
    assert!(
        said.iter()
            .any(|line| line.contains("listening on 127.0.0.1:")),
        "{said:?}"
    );
}

/// A job an answer wakes, and one a timer's job wakes, each run at its instant,
/// here one that has passed, in the process, which fires no job itself.
#[tokio::test(flavor = "current_thread")]
async fn a_job_an_answer_or_a_timer_s_job_wakes_is_run_in_the_process() {
    let (ran, mut running) = tokio::sync::mpsc::unbounded_channel();
    let app = App::new(())
        .post("/api/wake", || async {
            let mut answer = Response::new(b"woken".to_vec());
            Wake::at("tidy", UNIX_EPOCH).on(&mut answer);
            answer
        })
        .unwrap()
        .schedule("tidy", early(), move |_, _| {
            ran.send("tidy").ok();
            async { Ok::<(), io::Error>(()) }
        })
        .unwrap()
        .schedule("early", early(), |_, _| async {
            Ok::<_, io::Error>(Wake::at("tidy", UNIX_EPOCH))
        })
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (notes, lines) = kept(Redactor::builder().build().ok());
    let azure = Azure::new()
        .route_prefix("api")
        .notes(move |line| (notes.sink)(line));
    let (stop, stopped) = oneshot::channel::<()>();
    let asked = async move {
        let (status, body) = sent(port, "POST", "/api/wake", "").await;
        assert_eq!(
            (status.as_str(), body.as_str()),
            ("HTTP/1.1 200 OK", "woken")
        );
        assert_eq!(running.recv().await, Some("tidy"));
        let invocation = r#"{"Data":{},"Metadata":{"sys":{"UtcNow":"2026-12-14T04:30:00Z"}}}"#;
        let (status, _) = sent(port, "POST", "/early", invocation).await;
        assert_eq!(status, "HTTP/1.1 200 OK");
        assert_eq!(running.recv().await, Some("tidy"));
        stop.send(()).unwrap();
    };
    let stopping = async move {
        stopped.await.ok();
    };
    let (served, ()) = tokio::join!(azure.serve_on(app, listener, stopping), asked);
    served.unwrap();
    let said = said(&lines);
    assert!(!said.iter().any(|line| line.contains("woken")), "{said:?}");
}

#[tokio::test(flavor = "current_thread")]
async fn a_handler_whose_address_is_taken_does_not_serve() {
    let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let listen = taken.local_addr().unwrap();
    let (notes, _) = kept(None);
    let served = Azure::new()
        .notes(move |line| (notes.sink)(line))
        .serve(App::new(()), listen)
        .await;
    assert!(
        matches!(served, Err(lunarlight_moth_hyper::HostError::Bind(_))),
        "{served:?}"
    );
}

/// Why `azure` does not serve `app`, whose start step is not run.
async fn refused(azure: Azure, app: App<()>) -> PrefixError {
    let app = app.starting("migrations", async {
        Err::<(), _>(io::Error::other("the step ran"))
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let served = azure.serve_on(app, listener, std::future::pending()).await;
    let Err(HostError::Exposed(why)) = served else {
        panic!("{served:?}");
    };
    why.downcast_ref::<PrefixError>().unwrap().clone()
}

/// An application with the job `tidy`.
fn tidying() -> App<()> {
    App::new(())
        .schedule("tidy", early(), |_, _| async { Ok::<(), io::Error>(()) })
        .unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn an_application_whose_jobs_a_client_could_start_is_not_served() {
    let open = refused(Azure::new().route_prefix(""), tidying()).await;
    assert_eq!(open, PrefixError::Open);
    let named = refused(Azure::new().route_prefix("tidy"), tidying()).await;
    assert_eq!(named, PrefixError::Named("tidy".to_owned()));
    // No host.json is beside this test, so no prefix is known.
    let unread = refused(Azure::new(), tidying()).await;
    assert_eq!(unread, PrefixError::Unread);
    let moment = App::new(())
        .schedule_at(
            "post",
            |_| async { Ok::<_, io::Error>(None) },
            |_, _| async { Ok::<(), io::Error>(()) },
        )
        .unwrap();
    let open = refused(Azure::new().route_prefix("/"), moment).await;
    assert_eq!(open, PrefixError::Open);
    let consuming = App::new(())
        .queue(Consumer::new(
            errand_queue().unwrap(),
            |_: Received<Errand>| async { Ok::<(), WorkError>(()) },
            Undrawn,
        ))
        .unwrap();
    let open = refused(Azure::new().route_prefix(""), consuming).await;
    assert_eq!(open, PrefixError::Open);
}

#[tokio::test(flavor = "current_thread")]
async fn an_application_of_requests_alone_is_served_under_any_prefix() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (notes, _) = kept(None);
    let azure = Azure::new()
        .route_prefix("")
        .notes(move |line| (notes.sink)(line));
    let served = azure.serve_on(App::new(()), listener, std::future::ready(()));
    served.await.unwrap();
}

#[test]
fn the_handler_listens_on_this_machine_at_the_port_it_is_told() {
    assert_eq!(PORT, "FUNCTIONS_CUSTOMHANDLER_PORT");
    let listening = |variables: &[(&str, &str)]| {
        let secrets = EnvSecrets::from_vars(pairs(variables));
        let mut from = Reader::new(&secrets);
        let listen = answered(handler_address(&mut from)).unwrap();
        from.finish(|| listen)
            .map(|listen| listen.to_string())
            .map_err(|refused| refused.to_string())
    };
    assert_eq!(
        listening(&[(PORT, "7071")]),
        Ok("127.0.0.1:7071".to_owned())
    );
    for variables in [&[][..], &[(PORT, "a port")]] {
        let refused = listening(variables).unwrap_err();
        assert!(refused.contains(PORT), "{refused}");
    }
}
