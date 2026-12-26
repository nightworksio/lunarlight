use std::sync::Mutex;

use http::{Method, Request};
use lunarlight_crypto::SharedKey;
use lunarlight_files::{FilesErrorKind, Lifetime, Upload};
use lunarlight_moth::{Limits, Line, Response, StreamBounds, TestHost};
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeClock, FakeFiles, answered};

use super::*;

/// What signs and checks the tests' grants, by `clock`.
fn grants(clock: &FakeClock) -> Grants<FakeClock> {
    let key = SharedKey::new(Secret::new(vec![7; 32])).unwrap();
    Grants::new(key, "files", clock.clone()).unwrap()
}

/// An application that serves `files`, what signs its links, and what it
/// logged.
struct Bench {
    files: FakeFiles,
    clock: FakeClock,
    host: TestHost<()>,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Bench {
    fn new() -> Self {
        Self::of(|served| served)
    }

    /// The same, serving its files as `set` has it.
    fn of(set: impl FnOnce(Served<FakeFiles, FakeClock>) -> Served<FakeFiles, FakeClock>) -> Self {
        let (files, clock) = (FakeFiles::new(), FakeClock::default());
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
        let path = Below::new(path).unwrap();
        let minute = Lifetime::new(std::time::Duration::from_secs(60)).unwrap();
        let (grant, _) = grants(&self.clock).grant(granted, &path, minute).unwrap();
        grant.expose().clone()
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
    let deep = vec!["a"; 16].join("/");
    assert_eq!(refused(&bench.get(&deep)), not_found);
    let ungranted = bench.asked(Method::GET, &deep, "", b"");
    assert_eq!(refused(&ungranted), kind(403, "file_ungranted"));
    let deeper = bench.asked(Method::GET, &format!("{deep}/a"), "", b"");
    assert_eq!(refused(&deeper), not_found);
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
        served.kept(Kept::SHARED).most_read(3).media(png)
    });
    assert_eq!(bench.put(text(9), b"abcd").status(), StatusCode::NO_CONTENT);
    let at = Below::new("a.txt").unwrap();
    assert_eq!(bench.files.kept(&at), Some(Kept::SHARED));
    assert_eq!(refused(&bench.get("a.txt")), kind(500, "file_failed"));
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
    let grant = bench.grant(&Granted::Read, "a.txt");
    let request = Request::get(format!("/files/a.txt?grant={grant}"))
        .header("host", "localhost")
        .header("range", "bytes=1-2")
        .body(Vec::new())
        .unwrap();
    let part = answered(bench.host.answer(request)).unwrap();
    assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(part.body(), b"bc");
}

#[test]
fn an_upload_past_what_the_application_reads_is_refused_whatever_its_grant_takes() {
    let clock = FakeClock::default();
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
