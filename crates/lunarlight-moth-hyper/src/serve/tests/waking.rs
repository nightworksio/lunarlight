//! The jobs an answer wakes, run by the process's tasks, and named where the
//! stop leaves them.

use std::time::{SystemTime, UNIX_EPOCH};

use lunarlight_moth::{Fired, Response, Wake};
use lunarlight_testkit::schedule::utc;

use super::*;
use crate::jobs::{self, Jobs};
use crate::testing::said;

/// A request whose answer wakes the job `tidy`, after which the connection
/// closes.
const WAKING: &[u8] = b"GET /wake HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n";

/// An application whose `/wake` wakes `tidy` at `at`, which sends the instant
/// each run of it is due at down `ran`.
fn waking(at: SystemTime, ran: mpsc::UnboundedSender<SystemTime>) -> App<()> {
    App::new(())
        .get("/wake", move || async move {
            let mut answer = Response::new(b"woken".to_vec());
            Wake::at("tidy", at).on(&mut answer);
            answer
        })
        .unwrap()
        .schedule("tidy", utc("@yearly").unwrap(), move |_, fired: Fired| {
            ran.send(fired.due()).ok();
            async { Ok::<(), io::Error>(()) }
        })
        .unwrap()
}

/// Serves `app` behind `through` to a client that asks for `/wake`, until
/// `then` is done: what it was answered, and what the host said.
async fn woken(app: App<()>, through: Through, then: impl Future<Output = ()>) -> Vec<String> {
    let app = Arc::new(app);
    let (notes, kept) = crate::testing::redacted();
    let (stopping, told) = watch::channel(false);
    let Jobs { tasks, wakes } = jobs::spawned(&app, &told, &notes);
    let background = Background {
        tasks,
        stopping,
        wakes,
    };
    let (client, server) = connected(WAKING).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let doors = vec![Door { listener, through }];
    let (stop, stopped) = oneshot::channel::<()>();
    let stop_told = async {
        stopped.await.ok();
    };
    let terms = within(SECOND);
    let serving = super::super::serve(app, doors, stop_told, background, terms, &notes);
    let asking = async {
        let answered = answer(client).await;
        assert!(answered.ends_with("\r\n\r\nwoken"), "{answered}");
        then.await;
        stop.send(()).ok();
    };
    tokio::join!(serving, asking);
    said(&kept)
}

#[tokio::test]
async fn a_job_an_answer_wakes_is_run_and_the_answer_says_nothing_of_it() {
    let (ran, mut running) = mpsc::unbounded_channel();
    let before = jobs::read(&lunarlight_clock::SystemClock);
    let app = waking(UNIX_EPOCH, ran);
    let then = async {
        let due = running.recv().await.unwrap();
        assert!(due >= before, "its instant has passed, so it runs at once");
    };
    let said = woken(app, Through::App, then).await;
    assert_eq!(said, ["info stopped"]);
}

#[tokio::test]
async fn a_stop_names_the_job_an_answer_woke_whose_instant_has_not_come() {
    let (ran, mut running) = mpsc::unbounded_channel();
    // The first of January 2100.
    let far = UNIX_EPOCH + Duration::from_secs(4_102_444_800);
    let said = woken(waking(far, ran), Through::App, async {}).await;
    assert_eq!(
        said,
        [
            "info stopped",
            "warning the job `tidy` was to be woken at 2100-01-01T00:00:00Z, and is not: the process ends, and its wakes with it"
        ]
    );
    assert!(running.try_recv().is_err());
}

#[tokio::test]
async fn an_application_beside_the_process_s_own_wakes_none_of_its_jobs() {
    let (ran, mut running) = mpsc::unbounded_channel();
    let aside = Through::Aside(Arc::new(waking(UNIX_EPOCH, ran.clone())));
    let said = woken(waking(UNIX_EPOCH, ran), aside, async {}).await;
    assert_eq!(
        said,
        [
            "warning the job `tidy` was to be woken, and the application has none",
            "info stopped"
        ]
    );
    assert!(running.try_recv().is_err());
}
