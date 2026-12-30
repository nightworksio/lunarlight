use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use http::Request;
use jiff::tz::TimeZone;
use lunarlight_moth::{After, Fired, Limits, StreamBounds};
use lunarlight_schedule::{Cron, Interval, Schedule};
use lunarlight_testkit::{FakeTimer, answered};

use super::*;

/// A body the host holds as `bytes`, or could not read whole where `unread`
/// says why.
struct Held {
    bytes: Vec<u8>,
    unread: Option<Unread>,
}

impl DynHostBody for Held {
    fn whole(self: Box<Self>, mut taken: Taken) -> Boxed<'static, Result<Vec<u8>, Unread>> {
        let read = match self.unread {
            Some(unread) => Err(unread),
            None => {
                taken.took(&self.bytes);
                Ok(taken.into_body())
            }
        };
        Box::pin(std::future::ready(read))
    }

    fn pieces(self: Box<Self>) -> Box<dyn BodySource> {
        Box::new(InPieces(vec![self.bytes]))
    }
}

/// What `app` answers a request of `method` to `path` whose body the host
/// holds as `bytes`, or could not read where `unread` says why, let in by
/// `admits`.
fn handed(
    app: &dyn Answering,
    method: &str,
    path: &str,
    bytes: &[u8],
    unread: Option<Unread>,
    admits: Option<Admits<'_>>,
) -> Handed {
    let head = Request::builder().method(method).uri(path).body(());
    let (head, ()) = head.unwrap().into_parts();
    let body = Box::new(Held {
        bytes: bytes.to_vec(),
        unread,
    });
    let timer = Box::new(FakeTimer::default());
    answered(app.answer_from(head, body, timer, admits)).unwrap()
}

async fn hello() -> &'static str {
    "hello"
}

async fn swept(_: Arc<()>, _: Fired) -> Result<(), std::io::Error> {
    Ok(())
}

/// An application of one route, a body limit of 8 bytes read within three
/// seconds, a job every five
/// minutes of the clock and one every ninety, as a host over Fetch keeps
/// it.
fn kept() -> Box<dyn Answering> {
    let every = Schedule::new(Cron::parse("*/5 * * * *").unwrap(), TimeZone::UTC);
    let app = App::new(())
        .limits(
            Limits::new()
                .body(8)
                .reading(StreamBounds::new(64, Duration::from_secs(3))),
        )
        .get("/hello", hello)
        .unwrap()
        .schedule("sweep", every, swept)
        .unwrap()
        .schedule("poll", Interval::minutes(90).unwrap(), swept)
        .unwrap();
    Box::new(app)
}

#[test]
fn it_reads_the_limit_and_answers_as_the_application_does() {
    let app = kept();
    assert_eq!(app.most_body(), Some(8));
    assert_eq!(app.most_read().within(), Duration::from_secs(3));
    let hello = handed(&*app, "GET", "/hello", b"", None, None);
    assert_eq!(hello.response.status(), 200);
    assert_eq!(hello.response.body(), b"hello");
    assert_eq!(hello.unread, None);
    let long = handed(&*app, "GET", "/hello", b"0123456789", None, None);
    assert_eq!(long.response.status(), 413, "read one byte past the limit");
}

#[test]
fn an_application_without_its_body_limit_names_no_most() {
    let app: Box<dyn Answering> = Box::new(App::new(()).without(lunarlight_moth::Stage::BodyLimit));
    assert_eq!(app.most_body(), None);
}

#[test]
fn a_body_the_host_could_not_read_is_refused_by_the_application() {
    let app = kept();
    let broken = handed(&*app, "POST", "/hello", b"", Some(Unread::Broken), None);
    assert_eq!(broken.response.status(), 400);
    let kind = &broken.response.headers()["content-type"];
    assert_eq!(kind, "application/problem+json");
    assert_eq!(broken.unread, Some(Unread::Broken));
    let late = handed(&*app, "POST", "/hello", b"", Some(Unread::Late), None);
    assert_eq!(late.response.status(), 408);
    assert_eq!(late.unread, Some(Unread::Late));
}

#[test]
fn a_line_of_the_host_s_own_passes_through_the_application_s_redactor() {
    let line = kept().host_line(Level::Warning, "the job sync failed: password=hunter2");
    assert_eq!(line.level(), Level::Warning);
    assert!(line.text().starts_with("the job sync failed: password="));
    assert!(!line.text().contains("hunter2"));
}

#[test]
fn its_jobs_are_listed_with_the_period_of_one_that_has_one() {
    let jobs = kept().jobs();
    assert_eq!(
        jobs,
        [
            Job {
                name: "sweep".to_owned(),
                every: None
            },
            Job {
                name: "poll".to_owned(),
                every: Some(Duration::from_mins(90))
            },
        ]
    );
}

#[test]
fn its_jobs_are_due_and_fired_by_their_names() {
    let app = kept();
    // The instant `minutes` past a round number of minutes.
    let at = |minutes: u64| {
        let seconds = minutes.saturating_mul(60).saturating_add(1_800_000_000);
        UNIX_EPOCH
            .checked_add(Duration::from_secs(seconds))
            .unwrap()
    };
    let due = [("sweep".to_owned(), at(5)), ("sweep".to_owned(), at(10))];
    assert_eq!(app.due(at(0), at(10)), due);
    assert_eq!(app.next_due(at(3)), Some(("sweep".to_owned(), at(5))));
    assert!(answered(app.fire("sweep", at(5))).unwrap().is_ok());
    let unknown = answered(app.fire("report", at(5))).unwrap().unwrap_err();
    assert_eq!(unknown.kind(), "unknown");
}

#[test]
fn an_application_of_no_job_has_none_due() {
    let app: Box<dyn Answering> = Box::new(App::new(()));
    assert_eq!(app.jobs(), []);
    assert_eq!(app.next_due(UNIX_EPOCH), None);
}

/// What counts the times its work was done where the host may stop.
struct Counted(Arc<AtomicUsize>);

impl After for Counted {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let counted = Arc::clone(&self.0);
        (then == Then::Stops).then(|| -> Boxed<'static, ()> {
            Box::pin(async move {
                counted.fetch_add(1, Ordering::SeqCst);
            })
        })
    }
}

#[test]
fn the_work_after_an_answer_is_the_application_s() {
    assert!(kept().afterwards(Then::Stops).is_none());
    let counted = Arc::<AtomicUsize>::default();
    let app = App::new(()).after(Counted(Arc::clone(&counted)));
    let app = answered(app.start(runs(false))).unwrap().unwrap();
    let app: Box<dyn Answering> = Box::new(app);
    assert!(app.afterwards(Then::Runs).is_none());
    answered(app.afterwards(Then::Stops).unwrap()).unwrap();
    assert_eq!(counted.load(Ordering::SeqCst), 1);
}

#[test]
fn a_held_connection_s_route_answers_once_the_connections_let_it_in() {
    let app: Box<dyn Answering> =
        Box::new(App::new(()).get("/rooms/private/stream", hello).unwrap());
    let refused = |_: &Parts| Err(Refusal::Unwritten);
    let path = "/rooms/private/stream";
    let shut = handed(&*app, "GET", path, b"", None, Some(&refused)).response;
    assert_eq!(shut.status(), 500, "refused in the handler's place");
    let open = handed(&*app, "GET", path, b"", None, Some(&|_: &Parts| Ok(()))).response;
    assert_eq!(
        (open.status().as_u16(), open.body().as_slice()),
        (200, &b"hello"[..])
    );
}

#[test]
fn what_it_answers_is_packed_by_the_application_unless_the_runtime_packs() {
    let long = || async { "a line\n".repeat(400) };
    let packed = |packs: bool| {
        let app = App::new(()).get("/", long).unwrap();
        let app = answered(app.start(runs(packs))).unwrap().unwrap();
        let request = Request::get("/").header("accept-encoding", "gzip");
        let (head, ()) = request.body(()).unwrap().into_parts();
        let body = Box::new(Held {
            bytes: Vec::new(),
            unread: None,
        });
        let timer = Box::new(FakeTimer::default());
        let handed = answered(Answering::answer_from(&app, head, body, timer, None)).unwrap();
        handed.response.headers().get("content-encoding").cloned()
    };
    assert_eq!(packed(false).unwrap(), "gzip");
    assert_eq!(packed(true), None);
}

/// A body handed over a piece at a time, the last piece first.
struct InPieces(Vec<Vec<u8>>);

impl BodySource for InPieces {
    fn poll_piece(
        &mut self,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<Vec<u8>, Unread>>> {
        std::task::Poll::Ready(self.0.pop().map(Ok))
    }
}

#[test]
fn a_body_its_handler_asks_for_is_handed_over_as_it_asks() {
    async fn measured(mut body: lunarlight_moth::BodyStream) -> String {
        while let Ok(Some(_)) = body.piece().await {}
        format!("{} bytes", body.read())
    }
    let app = App::new(()).post("/measured", measured).unwrap();
    let app = answered(app.start(runs(false))).unwrap().unwrap();
    let app: Box<dyn Answering> = Box::new(app);
    let measured = handed(&*app, "POST", "/measured", b"abcde", None, None);
    assert_eq!(measured.response.body(), b"5 bytes");
    // Read piece by piece, a body is never read whole, so the fault a whole
    // read would meet is never met.
    let unread = Some(Unread::Broken);
    let measured = handed(&*app, "POST", "/measured", b"abc", unread, None);
    assert_eq!(measured.response.body(), b"3 bytes");
    assert_eq!(measured.unread, None);
}

#[test]
fn its_jobs_of_a_moment_are_listed_and_asked_for_their_moment() {
    let held = UNIX_EPOCH.checked_add(Duration::from_secs(60)).unwrap();
    let app = App::new(held)
        .schedule("poll", Interval::minutes(90).unwrap(), |_, _| async {
            Ok::<(), std::io::Error>(())
        })
        .unwrap()
        .schedule_at(
            "post",
            |held: Arc<std::time::SystemTime>| async move { Ok::<_, std::io::Error>(Some(*held)) },
            |_, _| async { Ok::<(), std::io::Error>(()) },
        )
        .unwrap();
    let app: Box<dyn Answering> = Box::new(app);
    let names: Vec<(String, Option<Duration>)> = app
        .jobs()
        .into_iter()
        .map(|job| (job.name, job.every))
        .collect();
    let poll = ("poll".to_owned(), Some(Duration::from_mins(90)));
    assert_eq!(names, [poll, ("post".to_owned(), None)]);
    assert_eq!(app.moments(), ["post"]);
    assert_eq!(answered(app.moment("post")).unwrap(), Some(held));
    assert_eq!(answered(app.moment("poll")).unwrap(), None);
    assert!(answered(app.moments_due(UNIX_EPOCH)).unwrap().is_empty());
    let due = answered(app.moments_due(held)).unwrap();
    assert_eq!(due, [("post".to_owned(), held)]);
    // The schedule's jobs alone are read ahead of time.
    assert_eq!(app.next_due(UNIX_EPOCH).unwrap().0, "poll");
}
