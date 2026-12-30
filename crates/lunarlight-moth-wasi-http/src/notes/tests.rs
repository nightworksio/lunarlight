use std::convert::Infallible;
use std::fmt;
use std::sync::Mutex;

use lunarlight_moth::{After, Feature, Then};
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

#[test]
fn an_application_that_started_is_answered_and_notes_nothing() {
    let mut notes = Vec::new();
    // Its own hook, so that the test's panics are written as they are.
    let app = App::new(()).keeping_panic_hook();
    let built = Ok::<_, Infallible>(app);
    let begun = started(built, Runs::nothing(), &mut notes, |_: &Line| {});
    assert!(begun.is_ok());
    assert_eq!(notes, Vec::<Line>::new());
}

/// The lines a panic was written as, by the hook of an application that
/// started.
static PANICS: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[test]
fn a_panic_of_an_application_that_started_is_handed_over_as_a_line() {
    let mut notes = Vec::new();
    let built = Ok::<_, Infallible>(App::new(()));
    let hooked = |line: &Line| PANICS.lock().unwrap().push(line.to_string());
    assert!(started(built, Runs::nothing(), &mut notes, hooked).is_ok());
    let unwound =
        std::panic::catch_unwind(|| panic!("postgres://app:hunter2@db.example/app refused"));
    // The standard library's own hook again, for every other test.
    drop(std::panic::take_hook());
    assert!(unwound.is_err());
    let written = PANICS.lock().unwrap().clone();
    let [line] = written.try_into().unwrap();
    assert!(line.starts_with("error a panic at "), "{line}");
    assert!(!line.contains("hunter2"), "{line}");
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
