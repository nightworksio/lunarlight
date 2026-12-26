use std::future::pending;
use std::sync::Mutex;

use http::{HeaderMap, StatusCode};
use lunarlight_moth::{App, Runs, TestHost};
use lunarlight_signin::{Notice, Notices, Unsent};

use super::*;
use crate::AppAuth;
use crate::testing::{get, run};

/// What keeps the kind of each notice it was handed, and answers at once or
/// never.
struct Sent {
    kinds: Mutex<Vec<&'static str>>,
    answers: bool,
}

impl Notices for Sent {
    async fn send(&self, notice: Notice) -> Result<(), Unsent> {
        self.kinds.lock().unwrap().push(notice.kind());
        if !self.answers {
            pending::<()>().await;
        }
        Ok(())
    }
}

/// An application whose one route puts a notice in its outbox, sent through
/// a sender that `answers` or never does, and what that was handed.
fn application(answers: bool) -> (App<()>, Arc<Sent>) {
    let sent = Arc::new(Sent {
        kinds: Mutex::default(),
        answers,
    });
    let outbox = lunarlight_signin::Outbox::new(Arc::clone(&sent), |_| {});
    (asking().outbox(outbox), sent)
}

/// The same with no outbox.
fn asking() -> App<()> {
    let route = |outbox: Outbox| async move {
        outbox.put(Notice::Taken {
            address: "ada@example.test".to_owned(),
        });
        "asked"
    };
    App::new(()).get("/ask", route).unwrap()
}

fn count(sent: &Sent) -> usize {
    sent.kinds.lock().unwrap().len()
}

#[test]
fn a_notice_is_sent_once_the_request_that_asked_for_it_was_answered() {
    let (app, sent) = application(true);
    let answer = get(&app, "/ask", HeaderMap::new());
    assert_eq!(answer.body(), b"asked");
    assert_eq!(count(&sent), 0);
    run(app.afterwards(Then::Runs).unwrap());
    assert_eq!(*sent.kinds.lock().unwrap(), ["taken"]);
    assert!(app.afterwards(Then::Stops).is_none());
    // A host that does its work after each answer sends it then.
    let host = run(TestHost::start(app)).unwrap();
    host.get("/ask").answer().unwrap().status(200).unwrap();
    assert_eq!(count(&sent), 2);
}

#[test]
fn a_host_that_may_stop_sends_what_waits_though_other_work_is_stuck() {
    let (app, sent) = application(false);
    for _ in 0..9 {
        get(&app, "/ask", HeaderMap::new());
    }
    let mut stuck = app.afterwards(Then::Runs).unwrap();
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(stuck.as_mut().poll(&mut context).is_pending());
    assert_eq!(count(&sent), 8);
    assert!(app.afterwards(Then::Runs).is_none());
    let last = app.afterwards(Then::Stops).unwrap();
    assert!(lunarlight_port::poll_once(last).is_pending());
    assert_eq!(count(&sent), 9);
}

#[test]
fn an_application_with_no_outbox_or_no_time_for_one_does_not_start() {
    let bare = asking();
    let refused = get(&bare, "/ask", HeaderMap::new());
    assert_eq!(refused.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let unwired = run(bare.start(Runs::everything())).unwrap_err();
    assert_eq!(
        unwired.to_string(),
        "the application lacks what its routes take: \
         GET /ask takes an outbox, which `AppAuth::outbox` gives"
    );
    let unrun = run(application(true).0.start(Runs::nothing().jobs())).unwrap_err();
    assert_eq!(unrun.kind(), "unrun");
    let runs = Runs::nothing().afterwards();
    assert!(run(application(true).0.start(runs)).is_ok());
}
