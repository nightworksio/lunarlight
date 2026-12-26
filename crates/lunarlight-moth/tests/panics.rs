//! The panic hook a host sets, which is the process's, so its tests are a
//! binary of their own, and one test.

use std::panic::{catch_unwind, panic_any, set_hook};
use std::sync::{Arc, Mutex};

use lunarlight_moth::{App, Level, Line, note_panics};
use lunarlight_redact::Redactor;
use lunarlight_secret::Secret;

#[test]
fn a_host_writes_each_panic_through_a_redactor_unless_the_application_keeps_its_own_hook() {
    let lines: Arc<Mutex<Vec<Line>>> = Arc::default();
    let write = || {
        let lines = Arc::clone(&lines);
        move |line: &Line| lines.lock().unwrap().push(line.clone())
    };
    let written = || std::mem::take(&mut *lines.lock().unwrap());

    // It says a password by its name, and a secret only the application's
    // own redactor knows.
    let broken = || {
        drop(catch_unwind(|| {
            panic_any("ada-lovelace sent password=hunter2");
        }));
    };

    note_panics(write());
    broken();
    let shipped = written();
    assert_eq!(shipped.len(), 1, "{shipped:?}");
    assert_eq!(shipped[0].level(), Level::Error);
    let text = shipped[0].text();
    assert!(text.starts_with("a panic at "), "{text}");
    assert!(text.contains("panics.rs:"), "{text}");
    assert!(!text.contains("hunter2"), "{text}");
    assert!(text.contains("ada-lovelace"), "{text}");

    let known = vec![Secret::new("ada-lovelace".to_owned())];
    let redactor = Redactor::builder().known(known).build().unwrap();
    let app = App::new(()).redactor(redactor);
    app.note_panics(write());
    broken();
    let redacted = written();
    assert_eq!(redacted.len(), 1, "{redacted:?}");
    let text = redacted[0].text();
    assert!(text.starts_with("a panic at "), "{text}");
    assert!(!text.contains("hunter2"), "{text}");
    assert!(!text.contains("ada-lovelace"), "{text}");

    let own: Arc<Mutex<usize>> = Arc::default();
    let counted = Arc::clone(&own);
    set_hook(Box::new(move |_| *counted.lock().unwrap() += 1));
    app.keeping_panic_hook().note_panics(write());
    broken();
    assert_eq!(*own.lock().unwrap(), 1, "the application's own hook stays");
    assert_eq!(written().len(), 0);
}
