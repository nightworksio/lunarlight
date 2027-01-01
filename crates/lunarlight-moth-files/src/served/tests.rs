use std::collections::VecDeque;
use std::future::{Future, ready};
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use http::{Method, Request};
use lunarlight_crypto::SharedKey;
use lunarlight_files::{Files, FilesErrorKind, Lifetime, ObjectFiles, Opened, Upload, Version};
use lunarlight_log::Line;
use lunarlight_moth::{
    BodySource, Connection, Limits, Piece, Response, Runs, StreamBounds, TestHost, Unread,
};
use lunarlight_port::poll_once;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeFiles, FakeObjects, StoppedClock, StoppedTimer, answered};

use super::*;

/// What signs and checks the tests' grants, by `clock`.
fn grants(clock: &StoppedClock) -> Grants<StoppedClock> {
    let key = SharedKey::new(Secret::new(vec![7; 32])).unwrap();
    Grants::new(key, "files", clock.clone()).unwrap()
}

/// The grant of `granted` for the file at `path`, for a minute from now by
/// `clock`.
fn grant(clock: &StoppedClock, granted: &Granted, path: &str) -> String {
    let path = Below::new(path).unwrap();
    let minute = Lifetime::new(std::time::Duration::from_secs(60)).unwrap();
    let (grant, _) = grants(clock).grant(granted, &path, minute).unwrap();
    grant.expose().clone()
}

/// An application that serves `files`, what signs its links, and what it
/// logged.
struct Bench {
    files: FakeFiles,
    clock: StoppedClock,
    host: TestHost<()>,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Bench {
    fn new() -> Self {
        Self::of(|served| served)
    }

    /// The same, serving its files as `set` has it.
    fn of(
        set: impl FnOnce(Served<FakeFiles, StoppedClock>) -> Served<FakeFiles, StoppedClock>,
    ) -> Self {
        let (files, clock) = (FakeFiles::new(), StoppedClock::default());
        let lines = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&lines);
        let app = App::new(())
            .limits(Limits::new().body(1))
            .log(move |line: &Line| kept.lock().unwrap().push(line.to_string()))
            .serve_files("/files", set(Served::new(files.clone(), grants(&clock))))
            .unwrap();
        Self {
            files,
            clock,
            host: answered(TestHost::start(app)).unwrap().unwrap(),
            lines,
        }
    }

    /// The grant of `granted` for the file at `path`, for a minute.
    fn grant(&self, granted: &Granted, path: &str) -> String {
        grant(&self.clock, granted, path)
    }

    /// The answer to a request of `method` for `path` with `grant`, its body
    /// `sent`, said to be `text/plain`.
    fn asked(&self, method: Method, path: &str, grant: &str, sent: &[u8]) -> Response {
        let request = Request::builder()
            .method(method)
            .uri(format!("/files/{path}?grant={grant}"))
            .header("host", "localhost")
            .header("content-type", "text/plain")
            .body(sent.to_vec())
            .unwrap();
        answered(self.host.answer(request)).unwrap()
    }

    /// The answer to a `PUT` of `sent` to `a.txt` under a grant of `upload`.
    fn put(&self, upload: Upload, sent: &[u8]) -> Response {
        let grant = self.grant(&Granted::Write(upload), "a.txt");
        self.asked(Method::PUT, "a.txt", &grant, sent)
    }

    /// The answer to a `GET` of `path` under a grant to read it.
    fn get(&self, path: &str) -> Response {
        let grant = self.grant(&Granted::Read, path);
        self.asked(Method::GET, path, &grant, b"")
    }

    /// The answer to a `GET` of `a.txt` under a grant to read it, with
    /// `headers`.
    fn get_with(&self, headers: &[(&str, &str)]) -> Response {
        let grant = self.grant(&Granted::Read, "a.txt");
        let request = Request::get(format!("/files/a.txt?grant={grant}"));
        let request = headers
            .iter()
            .fold(request, |request, (name, value)| {
                request.header(*name, *value)
            })
            .header("host", "localhost");
        answered(self.host.answer(request.body(Vec::new()).unwrap())).unwrap()
    }

    /// Whether a line of its log holds `text`.
    fn said(&self, text: &str) -> bool {
        let lines = self.lines.lock().unwrap();
        lines.iter().any(|line| line.contains(text))
    }
}

/// The kind of the problem document `response` holds, and its status.
fn refused(response: &Response) -> (u16, String) {
    let document: serde_json::Value = serde_json::from_slice(response.body()).unwrap();
    let kind = document["kind"].as_str().unwrap().to_owned();
    (response.status().as_u16(), kind)
}

/// `(status, kind)` as [`refused`] answers it.
fn kind(status: u16, kind: &str) -> (u16, String) {
    (status, kind.to_owned())
}

/// An upload of text of at most `most` bytes.
fn text(most: u64) -> Upload {
    Upload::new("text/plain", most)
}

#[test]
fn the_clock_of_the_application_every_host_is_held_to_stands() {
    let now = lunarlight_clock::Clock::now(&crate::conformance::Stopped);
    assert_eq!(now.as_second(), 1);
}

#[test]
fn a_file_is_written_whole_and_served_so_that_no_browser_runs_it() {
    let bench = Bench::new();
    // Longer than a body read whole may be, and than one piece.
    let sent = b"<script>".repeat(300);
    let written = bench.put(text(4096), &sent);
    assert_eq!(written.status(), StatusCode::NO_CONTENT);
    let at = Below::new("a.txt").unwrap();
    assert_eq!(bench.files.kept(&at), Some(Kept::PRIVATE));
    let read = bench.get("a.txt");
    assert_eq!(read.status(), StatusCode::OK);
    assert_eq!(*read.body(), sent);
    for (name, value) in [
        ("content-type", "application/octet-stream"),
        (
            "content-disposition",
            "attachment; filename=\"a.txt\"; filename*=UTF-8''a.txt",
        ),
        ("x-content-type-options", "nosniff"),
        ("content-security-policy", "default-src 'none'; sandbox"),
        ("cache-control", "private, no-store"),
    ] {
        assert_eq!(read.headers()[name], value, "{name}");
    }
}

#[test]
fn an_upload_that_is_not_its_grant_s_is_not_kept() {
    let bench = Bench::new();
    assert_eq!(
        refused(&bench.put(text(3), b"four")),
        kind(413, "too_large")
    );
    let html = Upload::new("text/html", 9);
    assert_eq!(
        refused(&bench.put(html, b"a")),
        kind(415, "file_media_type")
    );
    let other = text(9).sha256([0; 32]);
    assert_eq!(refused(&bench.put(other, b"a")), kind(400, "file_checksum"));
    assert_eq!(bench.files.paths(), Vec::<String>::new());
    assert_eq!(refused(&bench.get("a.txt")), kind(404, "not_found"));
}

#[test]
fn an_upload_refused_by_its_head_makes_no_file() {
    let bench = Bench::new();
    let grant = bench.grant(&Granted::Write(text(3)), "a.txt");
    let request = Request::put(format!("/files/a.txt?grant={grant}"))
        .header("host", "localhost")
        .header("content-type", "text/plain")
        .header("content-length", "4")
        .body(b"four".to_vec())
        .unwrap();
    let answer = answered(bench.host.answer(request)).unwrap();
    assert_eq!(refused(&answer), kind(413, "too_large"));
    assert_eq!(bench.files.writes(&Below::new("a.txt").unwrap()), 0);
}

#[test]
fn a_request_is_let_do_what_its_grant_says_and_nothing_else() {
    let bench = Bench::new();
    let ungranted = kind(403, "file_ungranted");
    let read = bench.grant(&Granted::Read, "a.txt");
    let write = bench.grant(&Granted::Write(text(9)), "a.txt");
    let twice = format!("{read}&grant={read}");
    for (method, path, grant, cause) in [
        (Method::GET, "a.txt", "", "malformed"),
        (Method::GET, "a.txt", twice.as_str(), "malformed"),
        (Method::GET, "a.txt", write.as_str(), "other_method"),
        (Method::HEAD, "a.txt", read.as_str(), "other_method"),
        (Method::PUT, "a.txt", read.as_str(), "other_method"),
        (Method::GET, "b.txt", read.as_str(), "other_path"),
        (Method::PUT, "in/a.txt", write.as_str(), "other_path"),
    ] {
        let answer = bench.asked(method.clone(), path, grant, b"a");
        if method == Method::HEAD {
            assert_eq!(answer.status(), StatusCode::FORBIDDEN);
        } else {
            assert_eq!(refused(&answer), ungranted, "{method} {path}");
            let document = String::from_utf8(answer.into_body()).unwrap();
            assert!(!document.contains(cause), "{document}");
        }
        assert!(bench.said(cause), "{cause}");
    }
    bench.clock.advance(std::time::Duration::from_secs(60));
    let late = bench.asked(Method::GET, "a.txt", &read, b"");
    assert_eq!(refused(&late), ungranted);
    assert!(bench.said("expired"));
    assert_eq!(bench.files.paths(), Vec::<String>::new());
}

#[test]
fn a_path_that_names_no_file_is_not_found_whatever_it_carries() {
    let bench = Bench::new();
    let not_found = kind(404, "not_found");
    for path in ["a%2Fb", "a%00", "%FF", "CON", "a%5Cb", "a%3Ab", "a."] {
        let answer = bench.asked(Method::GET, path, "", b"");
        assert_eq!(refused(&answer), not_found, "{path}");
    }
    for path in ["", "in//a", "in/", "in/../a", "in/%2e%2e/a"] {
        let answer = bench.asked(Method::GET, path, "", b"");
        assert_eq!(refused(&answer), not_found, "{path}");
    }
    // However deep a path is, it is a file's.
    let deep = vec!["a"; 40].join("/");
    assert_eq!(refused(&bench.get(&deep)), not_found);
    let ungranted = bench.asked(Method::GET, &deep, "", b"");
    assert_eq!(refused(&ungranted), kind(403, "file_ungranted"));
}

#[test]
fn a_file_the_platform_refuses_is_a_fault_whose_words_are_in_the_log() {
    let bench = Bench::new();
    let at = Below::new("a.txt").unwrap();
    let full = || FilesError::new(FilesErrorKind::Refused, &at, "the disk is full");
    bench.files.fail_next(full());
    let failed = kind(500, "file_failed");
    assert_eq!(refused(&bench.put(text(9), b"a")), failed);
    assert!(bench.said("the disk is full"));
    bench.files.fail_next(full());
    assert_eq!(refused(&bench.get("a.txt")), failed);
    assert_eq!(bench.files.paths(), Vec::<String>::new());
}

#[test]
fn a_file_is_kept_read_and_typed_as_the_application_says() {
    let bench = Bench::of(|served| {
        let png = |path: &Below| {
            let (_, kind) = path.name().rsplit_once('.')?;
            (kind == "png").then_some("image/png")
        };
        served.kept(Kept::SHARED).media(png)
    });
    assert_eq!(bench.put(text(9), b"abcd").status(), StatusCode::NO_CONTENT);
    let at = Below::new("a.txt").unwrap();
    assert_eq!(bench.files.kept(&at), Some(Kept::SHARED));
    for name in ["in/a.png", "in/a.gif"] {
        let at = Below::new(name).unwrap();
        let wrote = bench.files.write(&at, b"png".to_vec(), Kept::PRIVATE);
        answered(wrote).unwrap().unwrap();
    }
    let types = ["in/a.png", "in/a.gif"].map(|name| bench.get(name));
    assert_eq!(types[0].headers()["content-type"], "image/png");
    assert_eq!(
        types[1].headers()["content-type"],
        "application/octet-stream"
    );
    let served = Served::new(FakeFiles::new(), grants(&bench.clock));
    let shown = format!("{served:?}");
    assert!(
        shown.starts_with("Served { grants: Grants { route: \"files\""),
        "{shown}"
    );
}

#[test]
fn a_part_of_a_file_is_read_by_its_range() {
    let bench = Bench::new();
    bench.put(text(9), b"abcd");
    let part = bench.get_with(&[("range", "bytes=1-2")]);
    assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(part.body(), b"bc");
}

#[test]
fn a_download_that_broke_off_is_gone_on_with_where_the_file_is_still_the_same() {
    let bench = Bench::new();
    bench.put(text(9), b"abcd");
    let whole = bench.get("a.txt");
    let tag = whole.headers()["etag"].to_str().unwrap().to_owned();
    assert!(!whole.headers().contains_key("last-modified"));
    let rest = |held: &str| {
        let answer = bench.get_with(&[("range", "bytes=2-"), ("if-range", held)]);
        (answer.status().as_u16(), answer.into_body())
    };
    assert_eq!(rest(&tag), (206, b"cd".to_vec()));
    // The second the file was changed at names no version of it.
    let second = "Thu, 01 Jan 1970 00:00:01 GMT";
    assert_eq!(rest(second), (200, b"abcd".to_vec()));
    let held = bench.get_with(&[("if-none-match", &tag)]);
    assert_eq!((held.status().as_u16(), held.body().len()), (304, 0));
    bench.put(text(9), b"ABCD");
    assert_eq!(rest(&tag), (200, b"ABCD".to_vec()));
    let other = bench.get_with(&[("if-match", &tag)]);
    assert_eq!(other.status(), StatusCode::PRECONDITION_FAILED);
}

#[test]
fn a_file_changed_as_it_is_sent_breaks_its_answer_off() {
    let (objects, clock) = (
        Arc::new(FakeObjects::new().parting(2)),
        StoppedClock::default(),
    );
    objects.hold("a.txt", *b"abcdef");
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&lines);
    let files = ObjectFiles::new(Arc::clone(&objects));
    let app = App::new(())
        .log(move |line: &Line| kept.lock().unwrap().push(line.to_string()))
        .serve_files("/files", Served::new(files, grants(&clock)))
        .unwrap();
    let app = answered(app.start(Runs::nothing().streams()));
    let app = app.unwrap().unwrap();
    let grant = grant(&clock, &Granted::Read, "a.txt");
    let request = Request::get(format!("/files/a.txt?grant={grant}")).header("host", "localhost");
    let mut head = answered(app.answer(request.body(Vec::new()).unwrap())).unwrap();
    assert_eq!(head.headers()["content-length"], "6");
    let Some(Connection::Body(pieces)) = Connection::taken(&mut head) else {
        panic!("a file is sent as it is read");
    };
    let mut writing = pieces.writing(StoppedTimer::default());
    let mut next = || answered(writing.piece()).unwrap();
    assert_eq!(next(), Some(Ok(Piece::from(b"ab".to_vec()))));
    objects.hold("a.txt", *b"ABCDEF");
    // One piece was read before the file was changed, and is the old one's.
    assert_eq!(next(), Some(Ok(Piece::from(b"cd".to_vec()))));
    assert_eq!(next(), Some(Err(BodyFault::Broken)));
    assert_eq!(next(), None);
    let said = lines.lock().unwrap().concat();
    assert!(said.contains("could not be read on"), "{said}");
}

#[test]
fn an_upload_past_what_the_application_reads_is_refused_whatever_its_grant_takes() {
    let clock = StoppedClock::default();
    let files = FakeFiles::new();
    let bounds = StreamBounds::new(2, std::time::Duration::from_secs(1));
    let app = App::new(())
        .limits(Limits::new().reading(bounds))
        .serve_files("/files", Served::new(files.clone(), grants(&clock)))
        .unwrap();
    let bench = Bench {
        files,
        clock,
        host: answered(TestHost::start(app)).unwrap().unwrap(),
        lines: Arc::default(),
    };
    assert_eq!(refused(&bench.put(text(9), b"abc")), kind(413, "too_large"));
    assert_eq!(bench.files.paths(), Vec::<String>::new());
}

#[test]
fn a_file_longer_than_an_answer_may_be_is_read_a_part_at_a_time() {
    let (files, clock) = (FakeFiles::new(), StoppedClock::default());
    let bounds = StreamBounds::new(3, std::time::Duration::from_secs(1));
    let app = App::new(())
        .limits(Limits::new().writing(bounds))
        .serve_files("/files", Served::new(files.clone(), grants(&clock)))
        .unwrap();
    let bench = Bench {
        files,
        clock,
        host: answered(TestHost::start(app)).unwrap().unwrap(),
        lines: Arc::default(),
    };
    bench.put(text(9), b"abcd");
    assert_eq!(refused(&bench.get("a.txt")), kind(500, "file"));
    let part = bench.get_with(&[("range", "bytes=0-2")]);
    assert_eq!(part.body(), b"abc");
    assert_eq!(part.headers()["content-range"], "bytes 0-2/4");
}

#[test]
fn a_file_of_nothing_is_served() {
    let bench = Bench::new();
    bench.put(text(9), b"");
    let empty = bench.get("a.txt");
    assert_eq!((empty.status().as_u16(), empty.body().len()), (200, 0));
}

/// What a client does next of the upload it sends.
#[derive(Clone, Copy)]
enum Step {
    Sends(&'static [u8]),
    Ends,
    BreaksOff,
    /// Reading its body panics.
    Panics,
}

/// The rest of a body, whose client sends nothing where no step is left.
#[derive(Clone, Default)]
struct Steps(Arc<Mutex<VecDeque<Step>>>);

impl Steps {
    fn then(&self, step: Step) {
        self.0.lock().unwrap().push_back(step);
    }
}

impl BodySource for Steps {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        let step = self.0.lock().unwrap().pop_front();
        match step {
            None => Poll::Pending,
            Some(Step::Sends(piece)) => Poll::Ready(Some(Ok(piece.to_vec()))),
            Some(Step::Ends) => Poll::Ready(None),
            Some(Step::BreaksOff) => Poll::Ready(Some(Err(Unread::Broken))),
            Some(Step::Panics) => panic!("the body cannot be read"),
        }
    }
}

/// An application that takes uploads as `set` has it, and what signs its
/// grants.
struct Busy {
    files: FakeFiles,
    clock: StoppedClock,
    app: App<()>,
}

/// An answer that is waited for.
type Waited<'a> = Pin<Box<dyn Future<Output = Response> + Send + 'a>>;

impl Busy {
    fn of(
        set: impl FnOnce(Served<FakeFiles, StoppedClock>) -> Served<FakeFiles, StoppedClock>,
    ) -> Self {
        let (files, clock) = (FakeFiles::new(), StoppedClock::default());
        let served = set(Served::new(files.clone(), grants(&clock)));
        let app = App::new(()).serve_files("/files", served).unwrap();
        let app = answered(app.start(Runs::nothing().streams()));
        let app = app.unwrap().unwrap();
        Self { files, clock, app }
    }

    /// The answer to an upload of `body` to `path`, of at most four bytes.
    fn sent(&self, path: &str, body: &Steps) -> Waited<'_> {
        let grant = grant(&self.clock, &Granted::Write(text(4)), path);
        let request = Request::put(format!("/files/{path}?grant={grant}"))
            .header("host", "localhost")
            .header("content-type", "text/plain")
            .body(body.clone())
            .unwrap();
        Box::pin(
            self.app
                .answer_pieces(request, StoppedTimer::default(), None),
        )
    }

    /// The answer to an upload to `path` that is there whole.
    fn whole(&self, path: &str) -> Response {
        let body = Steps::default();
        body.then(Step::Sends(b"a"));
        body.then(Step::Ends);
        answered(self.sent(path, &body)).unwrap()
    }

    /// An upload to `path` that is under way, and what is to come of it.
    fn under_way(&self, path: &str) -> (Waited<'_>, Steps) {
        let body = Steps::default();
        body.then(Step::Sends(b"a"));
        let mut sent = self.sent(path, &body);
        assert!(polled(&mut sent).is_none(), "{path}");
        (sent, body)
    }
}

/// What `sent` is answered with, once it is.
fn polled(sent: &mut Waited<'_>) -> Option<Response> {
    match poll_once(sent.as_mut()) {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}

/// Asserts that an upload to `path` is told to wait, and leaves no file.
fn waits(busy: &Busy, path: &str) {
    let answer = busy.whole(path);
    assert_eq!(refused(&answer), kind(503, "file_crowded"), "{path}");
    assert_eq!(answer.headers()["retry-after"], "5");
    assert!(!busy.files.paths().contains(&path.to_owned()));
}

/// Asserts that the one place there is, is taken by an upload under way, and
/// is free once that ended as `end` ends it, answered with `status`.
fn frees_its_place(end: impl FnOnce(&Busy, &Steps), status: u16) {
    let busy = Busy::of(|served| served.uploads_at_once(1));
    let (mut sent, body) = busy.under_way("a.txt");
    waits(&busy, "b.txt");
    end(&busy, &body);
    assert_eq!(polled(&mut sent).unwrap().status().as_u16(), status);
    assert_eq!(busy.whole("b.txt").status(), StatusCode::NO_CONTENT);
}

#[test]
fn an_upload_that_is_done_gives_its_place_back() {
    frees_its_place(|_, body| body.then(Step::Ends), 204);
}

#[test]
fn an_upload_that_is_refused_gives_its_place_back() {
    frees_its_place(|_, body| body.then(Step::Sends(b"longer")), 413);
}

#[test]
fn an_upload_that_breaks_off_gives_its_place_back() {
    frees_its_place(|_, body| body.then(Step::BreaksOff), 400);
}

#[test]
fn an_upload_that_panics_gives_its_place_back() {
    frees_its_place(|_, body| body.then(Step::Panics), 500);
}

#[test]
fn an_upload_whose_file_cannot_be_written_gives_its_place_back() {
    let full = |busy: &Busy| {
        let at = Below::new("a.txt").unwrap();
        let full = FilesError::new(FilesErrorKind::Refused, &at, "the disk is full");
        busy.files.fail_next(full);
    };
    for step in [Step::Sends(b"b"), Step::Ends] {
        let end = |busy: &Busy, body: &Steps| {
            full(busy);
            body.then(step);
        };
        frees_its_place(end, 500);
    }
}

#[test]
fn an_upload_that_is_dropped_gives_its_place_back() {
    let busy = Busy::of(|served| served.uploads_at_once(1));
    let (sent, _body) = busy.under_way("a.txt");
    waits(&busy, "b.txt");
    drop(sent);
    assert_eq!(busy.whole("b.txt").status(), StatusCode::NO_CONTENT);
    assert_eq!(busy.files.paths(), ["b.txt"]);
}

#[test]
fn one_grant_has_two_uploads_under_way_and_leaves_the_rest_to_others() {
    let busy = Busy::of(|served| served);
    let first = busy.under_way("a.txt");
    let _second = busy.under_way("a.txt");
    waits(&busy, "a.txt");
    assert_eq!(busy.whole("b.txt").status(), StatusCode::NO_CONTENT);
    drop(first);
    assert_eq!(busy.whole("a.txt").status(), StatusCode::NO_CONTENT);
    let more = Busy::of(|served| served.uploads_by_one_grant(3));
    let _held = [more.under_way("a.txt"), more.under_way("a.txt")];
    assert_eq!(more.whole("a.txt").status(), StatusCode::NO_CONTENT);
}

#[test]
fn a_request_that_is_let_do_nothing_takes_no_place_and_a_download_needs_none() {
    let busy = Busy::of(|served| served.uploads_at_once(1));
    let (_sent, _body) = busy.under_way("a.txt");
    let asked = |request: http::request::Builder| {
        let request = request.header("host", "localhost").body(Steps::default());
        let answer = busy
            .app
            .answer_pieces(request.unwrap(), StoppedTimer::default(), None);
        answered(answer).unwrap()
    };
    let ungranted = asked(Request::put("/files/b.txt").header("content-type", "text/plain"));
    assert_eq!(refused(&ungranted), kind(403, "file_ungranted"));
    let read = grant(&busy.clock, &Granted::Read, "b.txt");
    let missing = Request::get(format!("/files/b.txt?grant={read}")).header("host", "localhost");
    let missing = answered(busy.app.answer(missing.body(Vec::new()).unwrap())).unwrap();
    assert_eq!(refused(&missing), kind(404, "not_found"));
}

/// Files whose one file ends before it was said to, and which count how often
/// it is read.
struct Shortened {
    files: FakeFiles,
    reads: Arc<AtomicUsize>,
}

/// The file of [`Shortened`]: four bytes by its version, and two of them.
struct Short(Arc<AtomicUsize>);

impl Opened for Short {
    fn version(&self) -> Version {
        Version {
            length: 4,
            tag: "\"v1\"".to_owned(),
            modified: None,
        }
    }

    /// Two bytes, then nothing, and then a refusal, so that whoever asks on
    /// for ever is stopped.
    fn read(&mut self, _: u64, _: u64) -> impl Future<Output = Result<Vec<u8>, FilesError>> + Send {
        let at = Below::new("a.txt").unwrap();
        ready(match self.0.fetch_add(1, Ordering::Relaxed) {
            0 => Ok(b"ab".to_vec()),
            1 => Ok(Vec::new()),
            _ => Err(FilesError::new(FilesErrorKind::Refused, &at, "read on")),
        })
    }
}

impl OpenedFiles for Shortened {
    fn open(
        &self,
        _: &Below,
    ) -> impl Future<Output = Result<Option<Box<dyn DynOpened>>, FilesError>> + Send {
        let file: Box<dyn DynOpened> = Box::new(Short(Arc::clone(&self.reads)));
        ready(Ok(Some(file)))
    }
}

impl StagedFiles for Shortened {
    fn stage(
        &self,
        path: &Below,
        kept: Kept,
    ) -> impl Future<Output = Result<Box<dyn DynStaged>, FilesError>> + Send {
        self.files.stage(path, kept)
    }

    fn sweep(
        &self,
        before: std::time::SystemTime,
        most: usize,
    ) -> impl Future<Output = Result<usize, FilesError>> + Send {
        self.files.sweep(before, most)
    }
}

#[test]
fn a_file_that_ends_before_it_was_said_to_is_read_no_further() {
    let clock = StoppedClock::default();
    let reads = Arc::new(AtomicUsize::new(0));
    let files = Shortened {
        files: FakeFiles::new(),
        reads: Arc::clone(&reads),
    };
    let app = App::new(()).serve_files("/files", Served::new(files, grants(&clock)));
    let host = answered(TestHost::start(app.unwrap())).unwrap().unwrap();
    let grant = grant(&clock, &Granted::Read, "a.txt");
    let asking = host.request(Method::GET, &format!("/files/a.txt?grant={grant}"));
    let answer = asking.answer().unwrap();
    assert_eq!(answer.broke_off(), Some(BodyFault::Broken));
    assert_eq!(answer.into_response().body(), b"ab");
    assert_eq!(reads.load(Ordering::Relaxed), 2);
}

#[test]
fn an_upload_to_a_bucket_that_is_refused_leaves_none_of_its_parts() {
    let clock = StoppedClock::default();
    let objects = Arc::new(FakeObjects::new().parting(2));
    let files = ObjectFiles::new(Arc::clone(&objects));
    let app = App::new(()).serve_files("/files", Served::new(files, grants(&clock)));
    let app = answered(app.unwrap().start(Runs::nothing().streams()));
    let app = app.unwrap().unwrap();
    let upload = Granted::Write(text(9).sha256([0; 32]));
    let grant = grant(&clock, &upload, "a.txt");
    let body = Steps::default();
    body.then(Step::Sends(b"abcde"));
    let request = Request::put(format!("/files/a.txt?grant={grant}"))
        .header("host", "localhost")
        .header("content-type", "text/plain")
        .body(body.clone())
        .unwrap();
    let mut sent: Waited<'_> = Box::pin(app.answer_pieces(request, StoppedTimer::default(), None));
    assert!(polled(&mut sent).is_none());
    assert_eq!(objects.uploads(), ["a.txt"]);
    body.then(Step::Ends);
    let answer = polled(&mut sent).unwrap();
    assert_eq!(refused(&answer), kind(400, "file_checksum"));
    assert_eq!(objects.uploads(), Vec::<String>::new());
    assert_eq!(objects.keys(), Vec::<String>::new());
}

/// The route of a write is a `PUT`, and holds its grant to be of one itself.
#[test]
fn a_grant_to_read_lets_nothing_be_written_whatever_the_route() {
    let (files, clock) = (FakeFiles::new(), StoppedClock::default());
    let served = Arc::new(Served::new(files.clone(), grants(&clock)));
    let write = move |asked: Asked, body: BodyStream, logger: Logger| {
        let served = Arc::clone(&served);
        async move { served.write(&asked, body, &logger).await }
    };
    let app = App::new(()).get(&template("/files"), write).unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let grant = grant(&clock, &Granted::Read, "a.txt");
    let request = Request::get(format!("/files/a.txt?grant={grant}"))
        .header("host", "localhost")
        .header("content-type", "text/plain");
    let answer = answered(host.answer(request.body(b"new".to_vec()).unwrap())).unwrap();
    assert_eq!(refused(&answer), kind(403, "file_ungranted"));
    assert_eq!(files.paths(), Vec::<String>::new());
}
