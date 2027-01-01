use std::sync::{Arc, Mutex};

use http::{Method, Request};
use lunarlight_testkit::answered;
use lunarlight_trace::{SpanId, TraceId};

use super::*;
use crate::app::App;
use crate::extract::Extract;
use crate::incoming::Incoming;
use crate::pipeline::Limits;
use crate::refusal::Refusal;
use crate::testing::Following;
use crate::wiring::Wiring;

/// What the tests' watches were told, in order.
type Told = Arc<Mutex<Vec<String>>>;

/// A watch that writes down what it is told, and follows each request and
/// job where `follows` says so.
struct Watcher {
    told: Told,
    follows: bool,
}

impl Watcher {
    /// What follows a request or a job, where the watch follows one.
    fn following(&self) -> Option<Box<dyn Watching>> {
        let following = Following(Arc::clone(&self.told));
        self.follows
            .then(|| Box::new(following) as Box<dyn Watching>)
    }
}

impl Watch for Watcher {
    fn request(&self, request: &mut Parts, id: Option<&RequestId>) -> Option<Box<dyn Watching>> {
        let id = id.map_or("none", RequestId::as_str);
        let begun = format!("begun {} {} {id}", request.method, request.uri.path());
        self.told.lock().unwrap().push(begun);
        request.extensions.insert(Marked("watched"));
        self.following()
    }

    fn job(&self, name: &str, due: SystemTime) -> Option<Box<dyn Watching>> {
        let seconds = due
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        self.told
            .lock()
            .unwrap()
            .push(format!("job {name} {seconds}"));
        self.following()
    }
}

/// A watch of requests alone, which follows none.
struct Glancing(Told);

impl Watch for Glancing {
    fn request(&self, request: &mut Parts, _: Option<&RequestId>) -> Option<Box<dyn Watching>> {
        let glanced = format!("glanced at {}", request.uri.path());
        self.0.lock().unwrap().push(glanced);
        None
    }
}

/// What a watch puts beside a request, which its handler takes.
#[derive(Clone)]
struct Marked(&'static str);

impl<C> Extract<C> for Marked {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        incoming
            .extensions()
            .get::<Self>()
            .cloned()
            .ok_or(Refusal::NotFound)
    }
}

async fn marked(Marked(mark): Marked) -> &'static str {
    mark
}

/// A watch that traces each request and each job in the span of the id
/// `span`, or follows them and traces none.
struct Tracing(Option<[u8; 8]>);

impl Watch for Tracing {
    fn request(&self, _: &mut Parts, _: Option<&RequestId>) -> Option<Box<dyn Watching>> {
        Some(Box::new(Traced(self.0)))
    }

    fn job(&self, _: &str, _: SystemTime) -> Option<Box<dyn Watching>> {
        Some(Box::new(Traced(self.0)))
    }
}

/// What follows one request or job for a [`Tracing`].
struct Traced(Option<[u8; 8]>);

impl Watching for Traced {
    fn context(&self) -> Option<SpanContext> {
        self.0.map(context)
    }

    fn ended(self: Box<Self>, _: &Ended<'_>) {}
}

/// The span of the id `span`, of the one trace.
fn context(span: [u8; 8]) -> SpanContext {
    let trace = TraceId::from_bytes([1; 16]).unwrap();
    SpanContext::new(trace, SpanId::from_bytes(span).unwrap(), true)
}

#[cfg(feature = "schedule")]
#[test]
fn each_line_of_a_request_and_of_a_job_is_in_the_span_of_the_first_watch_that_traces_it() {
    use crate::jobs::Fired;
    use crate::log::{Logger, kept};
    use lunarlight_log::Line;

    async fn hello(logger: Logger) -> &'static str {
        logger.info("hello");
        "hello"
    }

    let (lines, sink) = kept();
    let schedule = lunarlight_testkit::schedule::utc("* * * * *").unwrap();
    let app = App::new(())
        .log(move |line: &Line| sink.write(line))
        .watch(Watcher {
            told: Told::default(),
            follows: true,
        })
        .watch(Tracing(None))
        .watch(Tracing(Some([2; 8])))
        .watch(Tracing(Some([3; 8])))
        .get("/hello", hello)
        .unwrap()
        .schedule("sweep", schedule, |_: Arc<()>, fired: Fired| async move {
            fired.logger().info("swept");
            Ok::<(), std::io::Error>(())
        })
        .unwrap();
    let request = Request::get("/hello").body(Vec::<u8>::new()).unwrap();
    answered(app.answer(request)).unwrap();
    answered(app.fire("sweep", SystemTime::UNIX_EPOCH))
        .unwrap()
        .unwrap();
    let lines = lines.lock().unwrap();
    let texts: Vec<&str> = lines.iter().map(Line::text).collect();
    assert_eq!(
        texts,
        [
            "hello",
            "GET /hello answered 200",
            "swept",
            "the job `sweep` ran"
        ]
    );
    for line in lines.iter() {
        assert_eq!(line.trace(), Some(&context([2; 8])), "{line}");
    }
}

#[test]
fn a_watch_is_told_of_each_request_and_how_it_was_answered_and_its_handler_reads_what_it_put() {
    let told = Told::default();
    let watcher = Watcher {
        told: Arc::clone(&told),
        follows: true,
    };
    let app = App::new(())
        .watch(watcher)
        .get("/notes/{id}", marked)
        .unwrap();
    let response = answered(
        app.answer(
            Request::builder()
                .method(Method::GET)
                .uri("/notes/7")
                .body(b"".to_vec())
                .unwrap(),
        ),
    )
    .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.body(), b"watched");
    let response = answered(
        app.answer(
            Request::builder()
                .method(Method::GET)
                .uri("/elsewhere")
                .body(b"".to_vec())
                .unwrap(),
        ),
    )
    .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        *told.lock().unwrap(),
        [
            "begun GET /notes/7 1",
            r#"Answered { status: 200, route: Some("/notes/{id}") }"#,
            "begun GET /elsewhere 2",
            "Answered { status: 404, route: None }",
        ]
    );
}

#[test]
fn every_watch_is_told_in_the_order_it_was_taken_of_a_request_refused_before_it_is_routed() {
    let told = Told::default();
    let watcher = Watcher {
        told: Arc::clone(&told),
        follows: true,
    };
    let app = App::new(())
        .limits(Limits::new().body(1))
        .watch(Glancing(Arc::clone(&told)))
        .watch(watcher)
        .post("/notes", marked)
        .unwrap();
    let response = answered(
        app.answer(
            Request::builder()
                .method(Method::POST)
                .uri("/notes")
                .body(b"too long".to_vec())
                .unwrap(),
        ),
    )
    .unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(
        *told.lock().unwrap(),
        [
            "glanced at /notes",
            "begun POST /notes 1",
            "Answered { status: 413, route: None }",
        ]
    );
}

#[test]
fn a_request_the_fallback_answers_is_told_of_with_no_route() {
    let told = Told::default();
    let watcher = Watcher {
        told: Arc::clone(&told),
        follows: true,
    };
    let app = App::new(()).watch(watcher).fallback(marked).unwrap();
    let request = Request::get("/a/s3cret").body(Vec::<u8>::new()).unwrap();
    let response = answered(app.answer(request)).unwrap();
    assert_eq!(response.body(), b"watched");
    assert_eq!(
        *told.lock().unwrap(),
        [
            "begun GET /a/s3cret 1",
            "Answered { status: 200, route: None }",
        ]
    );
}

#[test]
fn a_watch_that_follows_nothing_is_told_only_that_each_request_began() {
    let told = Told::default();
    let watcher = Watcher {
        told: Arc::clone(&told),
        follows: false,
    };
    let app = App::new(()).watch(watcher).get("/", marked).unwrap();
    let response = answered(
        app.answer(
            Request::builder()
                .method(Method::GET)
                .uri("/")
                .body(b"".to_vec())
                .unwrap(),
        ),
    )
    .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(*told.lock().unwrap(), ["begun GET / 1"]);
}

#[test]
fn how_a_request_or_a_job_ended_shows_no_fault() {
    let fault = std::io::Error::other("postgres://admin:hunter2@db refused");
    let failed = Ended::Failed { fault: &fault };
    assert_eq!(format!("{failed:?}"), "Failed { .. }");
    assert_eq!(format!("{:?}", Ended::Ran), "Ran");
}

#[cfg(feature = "schedule")]
mod jobs {
    use std::time::{Duration, UNIX_EPOCH};

    use lunarlight_testkit::schedule::utc;

    use super::*;
    use crate::jobs::{Fired, JobError};

    /// A job's error, which quotes what it connected to.
    #[derive(Debug)]
    struct Stuck;

    impl fmt::Display for Stuck {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("postgres://admin:hunter2@db refused")
        }
    }

    impl Error for Stuck {}

    async fn swept(_: Arc<()>, _: Fired) -> Result<(), Stuck> {
        Ok(())
    }

    async fn stuck(_: Arc<()>, _: Fired) -> Result<(), Stuck> {
        Err(Stuck)
    }

    #[test]
    fn a_watch_is_told_of_each_job_that_runs_and_how_it_ended() {
        let told = Told::default();
        let watcher = Watcher {
            told: Arc::clone(&told),
            follows: true,
        };
        let app = App::new(())
            .watch(Glancing(Arc::clone(&told)))
            .watch(watcher)
            .schedule("sweep", utc("* * * * *").unwrap(), swept)
            .unwrap()
            .schedule("stuck", utc("* * * * *").unwrap(), stuck)
            .unwrap();
        let due = UNIX_EPOCH + Duration::from_secs(1_800_000_007);
        answered(app.fire("sweep", due)).unwrap().unwrap();
        assert!(matches!(
            answered(app.fire("stuck", due)).unwrap(),
            Err(JobError::Failed { .. })
        ));
        assert!(matches!(
            answered(app.fire("unknown", due)).unwrap(),
            Err(JobError::Unknown { .. })
        ));
        assert_eq!(
            *told.lock().unwrap(),
            [
                "job sweep 1800000007",
                "Ran",
                "job stuck 1800000007",
                "Failed { .. }",
            ]
        );
    }
}
