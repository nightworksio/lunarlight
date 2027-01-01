//! A panic of the process is a line of the host's. The hook that writes it is
//! the process's, so this file holds one test.

use std::sync::{Arc, Mutex};

use lunarlight_moth::App;
use lunarlight_moth_hyper::Notes;

#[test]
fn a_panic_is_written_where_the_host_writes_through_the_rules_that_ship() {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&lines);
    let notes = Notes {
        sink: Arc::new(move |line| kept.lock().unwrap().push(line.text().to_owned())),
        ..Notes::new()
    };
    notes.panics(&App::new(()));
    let broke = std::panic::catch_unwind(|| panic!("it broke, password=hunter2"));
    assert!(broke.is_err());
    let lines = lines.lock().unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("it broke, password="), "{lines:?}");
    assert!(!lines[0].contains("hunter2"), "{lines:?}");
}
