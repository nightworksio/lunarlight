use std::panic::{catch_unwind, panic_any, take_hook};
use std::sync::{Mutex, PoisonError};

use lunarlight_moth::{App, Feature};
use lunarlight_secret::Secret;
use lunarlight_testkit::answered;

use super::*;
use crate::Fetch;

/// The lines of the panics, which the hook of the whole test process writes:
/// each test that reads them asks for its own words.
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn keep(line: &Line) {
    // A failure of a test is a panic too, which is read there.
    line.write_to(std::io::stderr());
    let mut lines = LINES.lock().unwrap_or_else(PoisonError::into_inner);
    lines.push(line.text().to_owned());
}

/// The one line written of a panic that says `words`, which begins with
/// `mark` whatever is withheld of the rest; none where no line was.
fn told(words: &str) -> Option<String> {
    LINES.lock().unwrap_or_else(PoisonError::into_inner).clear();
    let words = words.to_owned();
    assert!(catch_unwind(move || panic_any(words)).is_err());
    let lines = LINES.lock().unwrap_or_else(PoisonError::into_inner);
    let here = concat!("crates/lunarlight-moth-fetch/src/", "panics/tests.rs:");
    lines.iter().find(|line| line.contains(here)).cloned()
}

/// An application that holds `secret`, started and heeded.
fn serving(secret: &str) -> Rc<Host> {
    let known = vec![Secret::new(secret.to_owned())];
    let redactor = Redactor::builder().known(known).build().unwrap();
    let fetch = Fetch::new(App::new(()).redactor(redactor));
    let host = Rc::new(answered(fetch.start()).unwrap().unwrap());
    heed(&host);
    host
}

/// A part of an application no host over Fetch runs.
struct Other;

impl Feature for Other {
    fn work(&self) -> Option<&'static str> {
        Some("its tapes")
    }
}

const ALPHA: &str = "alpha horse battery staple";
const BETA: &str = "beta zebra lantern orchard";

/// One test, as the hook is the process's: what each application adds to it,
/// in the order they start, fail and go.
#[test]
fn a_panic_is_written_through_the_rules_of_every_application_that_started() {
    note(keep);
    // None started: the rules that ship.
    let said = told("asked with password=hunter2").unwrap();
    assert!(said.contains("asked with password="), "{said}");
    assert!(!said.contains("hunter2"), "{said}");

    let alpha = serving(ALPHA);
    let said = told(&format!("it held {ALPHA} here")).unwrap();
    assert!(
        said.contains("it held ") && said.contains(" here"),
        "{said}"
    );
    assert!(!said.contains(ALPHA), "{said}");

    // A second that fails to start takes none of its rules away.
    note(|_| unreachable_line());
    let failing = Fetch::new(App::new(()).keep(Other));
    assert!(answered(failing.start()).unwrap().is_err());
    let after = told(&format!("it held {ALPHA} here")).unwrap();
    assert!(
        after.contains("it held ") && !after.contains(ALPHA),
        "{after}"
    );

    // Two that started each withhold their own secret, and one that a rule of
    // the other took a part of is withheld as well.
    let beta = serving(BETA);
    for secret in [ALPHA, BETA] {
        for words in [
            format!("it held {secret}"),
            format!("password={secret}"),
            format!("it held {ALPHA} and {BETA}"),
        ] {
            let said = told(&words).unwrap();
            assert!(said.contains(DIFFERING), "{said}");
            for part in secret.split(' ') {
                assert!(!said.contains(part), "{said}");
            }
        }
    }
    // What neither withholds is said, and what both do is withheld alike.
    let said = told("nothing was found, password=hunter2").unwrap();
    assert!(said.contains("nothing was found, password="), "{said}");
    assert!(!said.contains("hunter2"), "{said}");

    // One that is let go of has no say, and the other keeps its own.
    drop(beta);
    let said = told(&format!("it held {BETA}")).unwrap();
    assert!(said.contains(BETA), "{said}");
    assert!(!told(ALPHA).unwrap().contains(ALPHA));
    let again = serving(BETA);
    assert_eq!(KNOWN.with(|known| known.borrow().started.len()), 2);

    // A panic that says nothing says so.
    assert!(catch_unwind(|| panic_any(7_u8)).is_err());
    let lines = LINES.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert!(
        lines.iter().any(|line| line.ends_with(WORDLESS)),
        "{lines:?}"
    );

    // While what it knows is being changed, nothing of a panic is written.
    KNOWN.with(|known| {
        let _held = known.borrow_mut();
        LINES.lock().unwrap_or_else(PoisonError::into_inner).clear();
        assert!(catch_unwind(|| panic_any(ALPHA.to_owned())).is_err());
    });
    let lines = LINES.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let withheld = Line::withheld(None);
    assert!(
        lines.iter().any(|line| line == withheld.text()),
        "{lines:?}"
    );
    assert!(!lines.iter().any(|line| line.contains(ALPHA)), "{lines:?}");

    // An application's own hook is left alone by those that start after it.
    let ours = take_hook();
    set_hook(Box::new(|_| {}));
    note(keep);
    let _third = serving("gamma");
    let heard = told("kept to its own hook");
    set_hook(ours);
    assert_eq!(heard, None);
    drop((alpha, again));
}

/// What a second call of [`note`] would write by, which never sets a hook.
fn unreachable_line() {
    keep(&Line::withheld(None));
}
