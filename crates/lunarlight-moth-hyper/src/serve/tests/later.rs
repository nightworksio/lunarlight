//! The work a handler leaves, started as it is left, and named where the
//! stop leaves it undone.

use lunarlight_moth::{Group, Idempotent, Later, Leave, Refusal, Undone};
use lunarlight_store::Once;
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};

use super::*;

/// A request for `/leave`, after which the connection closes.
const LEAVING: &[u8] =
    b"POST /leave HTTP/1.1\r\nHost: notes.example\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

/// An application whose `/leave` leaves `work`, named `stuck`, its undone
/// call sending why down `undone`.
fn leaving<W>(
    work: impl Fn() -> W + Send + Sync + 'static,
    undone: mpsc::UnboundedSender<Undone>,
) -> App<()>
where
    W: Future<Output = ()> + Send + 'static,
{
    let work = Arc::new(work);
    App::new(())
        .later(Later::new(std::num::NonZeroUsize::MIN))
        .post("/leave", move |leave: Leave| {
            let (work, undone) = (Arc::clone(&work), undone.clone());
            async move {
                leave
                    .place()?
                    .leave("stuck", work(), move |why| async move {
                        undone.send(why).ok();
                    });
                Ok::<_, Refusal>("left")
            }
        })
        .unwrap()
}

#[tokio::test(start_paused = true)]
async fn work_a_handler_left_starts_as_soon_as_it_is_left() {
    let (ran, mut running) = mpsc::unbounded_channel();
    let (undone, mut told) = mpsc::unbounded_channel();
    let began = tokio::time::Instant::now();
    let app = leaving(
        move || {
            let ran = ran.clone();
            async move {
                ran.send(began.elapsed()).ok();
            }
        },
        undone,
    );
    let (client, server) = connected(LEAVING).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let asking = async {
        let answered = answer(client).await;
        let started = running.recv().await.unwrap();
        (answered, started)
    };
    let ((answered, started), said) = asked(app, listener, within(SECOND), asking).await;
    assert!(answered.ends_with("\r\n\r\nleft"), "{answered}");
    assert!(started < AFTERWARDS, "it waits for no round: {started:?}");
    assert!(told.try_recv().is_err(), "work done is not undone");
    assert!(
        !said.iter().any(|line| line.contains("not done")),
        "{said:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_stop_names_the_work_a_handler_left_that_is_not_done_and_tells_it() {
    let (undone, mut told) = mpsc::unbounded_channel();
    let app = leaving(std::future::pending, undone);
    let (client, server) = connected(LEAVING).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let grace = Duration::from_millis(100);
    let (answered, said) = asked(app, listener, within(grace), answer(client)).await;
    assert!(answered.ends_with("\r\n\r\nleft"), "{answered}");
    assert_eq!(told.try_recv().ok(), Some(Undone::Stopped));
    assert!(
        said.iter()
            .any(|line| line.contains("the work `stuck` a handler left was not done")),
        "{said:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn work_a_handler_left_that_panics_is_told_and_logged_and_the_process_goes_on() {
    let (undone, mut told) = mpsc::unbounded_channel();
    let (logged, mut log) = mpsc::unbounded_channel();
    let app = leaving(|| async { panic!("the delivery panicked") }, undone);
    let app = app.log(move |line: &lunarlight_moth::Line| {
        logged.send(line.text().to_owned()).ok();
    });
    let (client, server) = connected(LEAVING).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let asking = async { (answer(client).await, told.recv().await) };
    let ((answered, why), said) = asked(app, listener, within(SECOND), asking).await;
    assert!(answered.ends_with("\r\n\r\nleft"), "{answered}");
    assert_eq!(why, Some(Undone::Panicked));
    let mut lines = Vec::new();
    while let Ok(line) = log.try_recv() {
        lines.push(line);
    }
    let panicked =
        "the work `stuck` a handler left: the application panicked: the delivery panicked";
    assert!(lines.iter().any(|line| line == panicked), "{lines:?}");
    assert!(
        !said.iter().any(|line| line.contains("not done")),
        "it is not named again at the stop: {said:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn telling_the_work_left_undone_that_hangs_is_cut_and_said() {
    let app = App::new(())
        .later(Later::new(std::num::NonZeroUsize::MIN))
        .post("/leave", |leave: Leave| async move {
            leave
                .place()?
                .leave("stuck", std::future::pending::<()>(), |_| {
                    std::future::pending()
                });
            Ok::<_, Refusal>("left")
        })
        .unwrap();
    let (client, server) = connected(LEAVING).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let grace = Duration::from_millis(100);
    let (answered, said) = asked(app, listener, within(grace), answer(client)).await;
    assert!(answered.ends_with("\r\n\r\nleft"), "{answered}");
    let cut = format!(
        "telling the work handlers left that it was not done was cut after {} ms",
        LAST.as_millis()
    );
    assert!(said.iter().any(|line| line.contains(&cut)), "{said:?}");
}

/// A payment with the key `a`, after which the connection closes.
const PAYING: &[u8] = b"POST /pay HTTP/1.1\r\nHost: notes.example\r\nIdempotency-Key: a\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

#[tokio::test(start_paused = true)]
async fn a_payment_whose_client_hangs_up_is_finished_and_answered_when_it_is_sent_again() {
    let keys = vec!["once".to_owned()];
    let once = Once::new(
        FakeKv::default(),
        StoppedClock::default(),
        FakeRandom::seeded(1),
        keys,
    );
    let caller = |_: http::Method| Some("7".to_owned());
    let payments = Group::new("/pay").idempotent(Idempotent::new(once, caller).finishing());
    let (begun, mut beginning) = mpsc::unbounded_channel();
    let work = move || {
        let begun = begun.clone();
        async move {
            begun.send(()).ok();
            tokio::time::sleep(SECOND).await;
            "paid"
        }
    };
    let app = App::new(())
        .later(Later::new(std::num::NonZeroUsize::MIN))
        .group(payments, |app| app.post("", work))
        .unwrap();
    let (first, server) = connected(PAYING).await;
    let (mut again, other) = duplex(65_536);
    let listener = Given(VecDeque::from([Ok(server), Ok(other)]));
    let asking = async {
        beginning.recv().await.unwrap();
        drop(first);
        tokio::time::sleep(SECOND * 2).await;
        again.write_all(PAYING).await.unwrap();
        (answer(again).await, beginning.try_recv().is_err())
    };
    let ((answered, begun_once), said) = asked(app, listener, within(SECOND), asking).await;
    assert!(answered.ends_with("\r\n\r\npaid"), "{answered}");
    assert!(begun_once);
    assert!(
        !said.iter().any(|line| line.contains("not done")),
        "{said:?}"
    );
}
