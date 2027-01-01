use std::convert::Infallible;
use std::fmt;
use std::sync::Mutex;

use std::future::Future;
use std::num::NonZeroUsize;
use std::task::{Context, Poll};

use lunarlight_clock::SystemClock;
use lunarlight_moth::handover::HostBody;
use lunarlight_moth::{
    After, BodySource, Feature, Later, Leave, PolledTimer, Refusal, Taken, Then, Unread,
};
use lunarlight_secret::Secret;

use super::*;

#[test]
fn a_line_passes_through_the_rules_that_ship_before_it_is_written() {
    let written = shipped(
        Level::Error,
        "the job sync failed: postgres://app:hunter2@db.example/app refused",
    );
    assert!(
        written
            .to_string()
            .starts_with("error the job sync failed: ")
    );
    assert!(!written.to_string().contains("hunter2"));
    let ran = shipped(Level::Info, "the job sync ran");
    assert_eq!(ran.to_string(), "info the job sync ran");
}

#[test]
fn a_line_with_no_redactor_is_withheld_as_an_error() {
    let secret: Secret<String> = Secret::new("hunter2".to_owned());
    let written = host_line(None, Level::Info, secret.expose());
    assert_eq!(written.level(), Level::Error);
    assert!(!written.text().contains("hunter2"));
}

#[test]
fn each_line_is_written_on_a_line_of_its_own_and_nothing_where_there_is_none() {
    let mut written = Vec::new();
    write(&mut written, &[]);
    assert_eq!(written, b"");
    write(
        &mut written,
        &[
            shipped(Level::Info, "the job sync ran"),
            shipped(Level::Error, "the job mail failed"),
        ],
    );
    assert_eq!(
        String::from_utf8(written).unwrap(),
        concat!(
            r#"{"level":"INFO","message":"the job sync ran","attributes":{}}"#,
            "\n",
            r#"{"level":"ERROR","message":"the job mail failed","attributes":{}}"#,
            "\n",
        )
    );
}

/// Why an application could not be built, which quotes what it read.
struct Unbuildable;

impl fmt::Display for Unbuildable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("postgres://app:hunter2@db.example/app refused")
    }
}

/// A part of an application whose work no host of `Runs::nothing` runs.
struct Kept;

impl Feature for Kept {
    fn work(&self) -> Option<&'static str> {
        Some("its workflows")
    }
}

/// The lines `notes` holds, each as it reads.
fn read(notes: &[Line]) -> Vec<String> {
    notes.iter().map(ToString::to_string).collect()
}

#[test]
fn an_application_that_could_not_be_built_is_unbuilt_and_says_why_redacted() {
    let mut notes = Vec::new();
    let built: Result<App<()>, Unbuildable> = Err(Unbuildable);
    let refused = started(built, Runs::nothing(), &mut notes, |_: &Line| {}).err();
    assert_eq!(refused, Some(Unserved::Unbuilt));
    let [line] = read(&notes).try_into().unwrap();
    let said = format!("error {}: ", Unserved::Unbuilt);
    assert!(line.starts_with(&said), "{line}");
    assert!(!line.contains("hunter2"), "{line}");
}

#[test]
fn an_application_whose_start_fails_is_unstarted_and_says_why() {
    let mut notes = Vec::new();
    let built = Ok::<_, Infallible>(App::new(()).keep(Kept));
    let refused = started(built, Runs::nothing(), &mut notes, |_: &Line| {}).err();
    assert_eq!(refused, Some(Unserved::Unstarted));
    let [line] = read(&notes).try_into().unwrap();
    let said = format!("error {}: ", Unserved::Unstarted);
    assert!(line.starts_with(&said), "{line}");
}

#[test]
fn an_application_whose_start_waits_for_nothing_that_wakes_has_waited() {
    let mut notes = Vec::new();
    let waits = std::future::pending::<Result<(), fmt::Error>>();
    let built = Ok::<_, Infallible>(App::new(()).starting("the wait", waits));
    let refused = started(built, Runs::nothing(), &mut notes, |_: &Line| {}).err();
    assert_eq!(refused, Some(Unserved::Waited));
    let [line] = read(&notes).try_into().unwrap();
    let said = format!("error {}: ", Unserved::Unstarted);
    assert!(line.starts_with(&said), "{line}");
}

/// The lines a panic was written as, by the hook of an application that
/// started.
static PANICS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The hook is the process's, and an application that keeps its own leaves it
/// alone for every other from then on, so both are of one test.
#[test]
fn a_panic_of_an_application_that_started_is_a_line_unless_it_keeps_its_own_hook() {
    let mut notes = Vec::new();
    let built = Ok::<_, Infallible>(App::new(()));
    let hooked = |line: &Line| PANICS.lock().unwrap().push(line.to_string());
    assert!(started(built, Runs::nothing(), &mut notes, hooked).is_ok());
    assert_eq!(notes, Vec::<Line>::new());
    let unwound =
        std::panic::catch_unwind(|| panic!("postgres://app:hunter2@db.example/app refused"));
    // The standard library's own hook again, for every other test.
    drop(std::panic::take_hook());
    assert!(unwound.is_err());
    let written = PANICS.lock().unwrap().clone();
    let [line] = written.try_into().unwrap();
    assert!(line.starts_with("error a panic at "), "{line}");
    assert!(!line.contains("hunter2"), "{line}");

    let built = Ok::<_, Infallible>(App::new(()).keeping_panic_hook());
    let begun = started(built, Runs::nothing(), &mut notes, |_: &Line| {});
    assert!(begun.is_ok());
    assert_eq!(notes, Vec::<Line>::new());
}

/// Work an application does after it has answered: none, some that ends,
/// or some that waits for what never comes.
enum Left {
    Nothing,
    Ends,
    Waits,
}

impl After for Left {
    fn after(&self, then: Then) -> Option<lunarlight_port::Boxed<'static, ()>> {
        assert_eq!(then, Then::Stops, "an instance stops once it answered");
        match self {
            Self::Nothing => None,
            Self::Ends => Some(Box::pin(async {})),
            Self::Waits => Some(Box::pin(std::future::pending())),
        }
    }
}

#[test]
fn the_work_after_an_answer_is_done_and_a_line_says_where_it_was_cut() {
    assert!(worked(&App::new(())).is_none());
    assert!(worked(&App::new(()).after(Left::Nothing)).is_none());
    assert!(worked(&App::new(()).after(Left::Ends)).is_none());
    let line = worked(&App::new(()).after(Left::Waits)).unwrap();
    assert_eq!(line.level(), Level::Error);
    assert!(
        line.text()
            .starts_with("the work after an answer was cut: "),
        "{line}"
    );
}

/// A body of nothing, there whole.
struct Nothing;

impl HostBody for Nothing {
    type Pieces = Self;

    fn whole(self, taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send {
        std::future::ready(Ok(taken.into_body()))
    }

    fn pieces(self) -> Self {
        self
    }
}

impl BodySource for Nothing {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        Poll::Ready(None)
    }
}

/// Leaves work that waits for what never comes.
async fn stuck(leave: Leave) -> Result<&'static str, Refusal> {
    leave
        .place()?
        .leave("stuck", std::future::pending::<()>(), |_| async {});
    Ok("left")
}

#[test]
fn the_work_a_handler_left_that_the_end_leaves_undone_is_named_once() {
    let app = || {
        let app = App::new(()).later(Later::new(NonZeroUsize::MIN));
        app.post("/", stuck).unwrap()
    };
    // What is asked at the end takes no work after it.
    assert_eq!(unfinished(&app()), Vec::<Line>::new());
    let app = app();
    let request = http::Request::post("/").header("host", "localhost");
    let (head, ()) = request.body(()).unwrap().into_parts();
    let timer = PolledTimer(SystemClock);
    let handed = run(app.answer_from(head, Nothing, timer, None)).unwrap();
    assert_eq!(handed.response.status(), 200);
    assert!(worked(&app).is_some(), "the work waits, and is cut");
    let lines = unfinished(&app);
    let texts: Vec<&str> = lines.iter().map(Line::text).collect();
    assert_eq!(texts, ["the work `stuck` a handler left was not done"]);
    assert_eq!(lines[0].level(), Level::Warning);
    assert!(unfinished(&app).is_empty(), "each is named once");
}

/// Leaves work that waits for what never comes, and whose telling that it
/// was not done waits as well.
async fn deaf(leave: Leave) -> Result<&'static str, Refusal> {
    leave
        .place()?
        .leave("deaf", std::future::pending::<()>(), |_| {
            std::future::pending()
        });
    Ok("left")
}

#[test]
fn telling_the_work_left_undone_that_waits_is_cut_and_said() {
    let app = App::new(()).later(Later::new(NonZeroUsize::MIN));
    let app = app.post("/", deaf).unwrap();
    let request = http::Request::post("/").header("host", "localhost");
    let (head, ()) = request.body(()).unwrap().into_parts();
    let timer = PolledTimer(SystemClock);
    let handed = run(app.answer_from(head, Nothing, timer, None)).unwrap();
    assert_eq!(handed.response.status(), 200);
    assert!(worked(&app).is_some(), "the work waits, and is cut");
    let lines = unfinished(&app);
    let texts: Vec<&str> = lines.iter().map(Line::text).collect();
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert_eq!(texts[0], "the work `deaf` a handler left was not done");
    assert!(
        texts[1].starts_with("telling the work handlers left that it was not done was cut: "),
        "{texts:?}"
    );
    assert_eq!(lines[1].level(), Level::Error);
}
