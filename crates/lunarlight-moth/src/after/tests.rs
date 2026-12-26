use std::sync::{Arc, Mutex};

use lunarlight_testkit::answered;

use super::*;
use crate::App;

/// An after that keeps, in `done`, its name and what each host said it
/// does then, as its work is done; it has work where `then` is the one it
/// waits for, or every time where it waits for none.
struct Noted {
    name: &'static str,
    waits_for: Option<Then>,
    done: Arc<Mutex<Vec<(&'static str, Then)>>>,
}

impl After for Noted {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        if self.waits_for.is_some_and(|waited| waited != then) {
            return None;
        }
        let (name, done) = (self.name, Arc::clone(&self.done));
        Some(Box::pin(async move {
            done.lock().unwrap().push((name, then));
        }))
    }
}

#[test]
fn an_application_s_work_after_its_answer_is_each_after_s_in_turn() {
    let done = Arc::new(Mutex::new(Vec::new()));
    let noted = |name, waits_for| Noted {
        name,
        waits_for,
        done: Arc::clone(&done),
    };
    let app = App::new(())
        .after(noted("spans", Some(Then::Stops)))
        .after(noted("metrics", None));
    answered(app.afterwards(Then::Runs).unwrap()).unwrap();
    answered(app.afterwards(Then::Stops).unwrap()).unwrap();
    assert_eq!(
        *done.lock().unwrap(),
        [
            ("metrics", Then::Runs),
            ("spans", Then::Stops),
            ("metrics", Then::Stops),
        ]
    );
}

/// Work that waits for what never comes.
struct Stuck;

impl After for Stuck {
    fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
        Some(Box::pin(std::future::pending()))
    }
}

#[test]
fn work_that_is_stuck_holds_up_no_other() {
    let done = Arc::new(Mutex::new(Vec::new()));
    let app = App::new(()).after(Stuck).after(Noted {
        name: "spans",
        waits_for: None,
        done: Arc::clone(&done),
    });
    let work = app.afterwards(Then::Stops).unwrap();
    assert!(lunarlight_port::poll_once(work).is_pending());
    assert_eq!(*done.lock().unwrap(), [("spans", Then::Stops)]);
}

#[test]
fn an_application_with_no_work_after_its_answer_has_none_to_do() {
    let done = Arc::new(Mutex::new(Vec::new()));
    let waiting = Noted {
        name: "spans",
        waits_for: Some(Then::Stops),
        done: Arc::clone(&done),
    };
    assert!(App::new(()).afterwards(Then::Stops).is_none());
    assert!(App::new(()).after(waiting).afterwards(Then::Runs).is_none());
    assert!(done.lock().unwrap().is_empty());
}
