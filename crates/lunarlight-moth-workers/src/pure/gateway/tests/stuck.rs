//! A bot whose work on a dispatch takes longer than its serving runs for, or
//! does not end.

use std::future::poll_fn;
use std::pin::pin;
use std::sync::atomic::AtomicUsize;
use std::task::{Context, Poll, Wake, Waker};

use lunarlight_gateway::discord::Effect;
use lunarlight_port::poll_once;
use lunarlight_testkit::gateway::discord::{HELLO, IDENTIFY, READY};

use super::*;

/// Where a session of the place kept is taken up again, and how.
const RESUMED: &str = "wss://resume.discord.gg/?v=10&encoding=json";
const RESUME: &str = r#"{"op":6,"d":{"token":"bot-token","session_id":"abc","seq":1}}"#;
/// The message the bot is long over, and the beat after it.
const CREATED: &str = r#"{"op":0,"s":2,"t":"MESSAGE_CREATE","d":{"content":"hi"}}"#;
const BEAT: &str = r#"{"op":1,"d":2}"#;
/// The place after it.
const PAST: &str = "lunarlight-gateway 1\n2\nwss://resume.discord.gg/\nabc";

const SECOND: Duration = Duration::from_secs(1);

fn text(frame: &str) -> Received {
    Received::Text(frame.to_owned())
}

/// The socket a session is taken up over, and is delivered the message again.
fn replayed() -> ScriptedWebSocket {
    ScriptedWebSocket::default()
        .receives(text(HELLO))
        .expects(RESUME)
        .receives(text(CREATED))
}

/// A bot that takes `takes` over each message, and answers it with `flow`.
struct Long {
    timer: StoppedTimer,
    takes: Duration,
    flow: Flow,
    begun: AtomicUsize,
    done: AtomicUsize,
}

impl discord::Handler for Long {
    async fn dispatched(&self, dispatch: Dispatch) -> Flow {
        if dispatch.name() != "MESSAGE_CREATE" {
            return Flow::On;
        }
        self.begun.fetch_add(1, Ordering::SeqCst);
        self.timer.sleep(self.takes).await;
        self.done.fetch_add(1, Ordering::SeqCst);
        self.flow
    }
}

/// An object, the time and the bot its servings serve.
struct Held {
    clock: StoppedClock,
    timer: StoppedTimer,
    live: Arc<Live>,
    keep: Noted,
    within: Duration,
    bot: Long,
}

impl Held {
    fn new(within: Duration, takes: Duration, flow: Flow) -> Self {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let bot = Long {
            timer: timer.clone(),
            takes,
            flow,
            begun: AtomicUsize::new(0),
            done: AtomicUsize::new(0),
        };
        Self {
            clock,
            timer,
            live: Arc::default(),
            keep: Noted::default(),
            within,
            bot,
        }
    }

    /// The first serving, of a session begun afresh.
    async fn first(&self, sockets: &ScriptedWebSockets) -> Result<(), Error> {
        let generation = self.live.begin(self.clock.now());
        let driven = carried(sockets, &self.clock, &self.timer, &self.live, generation);
        self.serves(driven, generation).await
    }

    /// A serving an alarm begins after `after`, where it finds the last one
    /// lapsed, and which is connected `connects` later.
    async fn later(
        &self,
        sockets: &ScriptedWebSockets,
        after: Duration,
        connects: Duration,
    ) -> Result<(), Error> {
        self.timer.sleep(after).await;
        assert!(self.live.lapsed(self.clock.now(), STALE));
        let generation = self.live.begin(self.clock.now());
        self.timer.sleep(connects).await;
        let session = Session::resume_from(
            Secret::new("bot-token".to_owned()),
            Identify::new(1 << 9).properties("linux", "my-bot", "my-bot"),
            Settings::new(),
            FakeRandom::of([]),
            read(KEPT).unwrap(),
        );
        let live = Arc::clone(&self.live);
        let stamped = Stamped::new(&self.clock, &self.timer, live, generation);
        let driven = discord::Driven::new(session, sockets, &self.clock, stamped);
        self.serves(driven, generation).await
    }

    async fn serves(&self, driven: Under<'_>, generation: u64) -> Result<(), Error> {
        let limit = Limit::new(&self.clock, &self.timer, self.within);
        served(
            driven, &self.bot, &self.keep, &self.live, generation, &limit,
        )
        .await
    }

    /// How often the bot began its work on a message, and was done with it.
    fn worked(&self) -> (usize, usize) {
        let counted = |count: &AtomicUsize| count.load(Ordering::SeqCst);
        (counted(&self.bot.begun), counted(&self.bot.done))
    }

    fn kept(&self) -> Vec<String> {
        self.keep.kept().into_iter().flatten().collect()
    }
}

/// What `one` and `other` come to, done beside each other.
async fn both<A: Future, B: Future>(one: A, other: B) -> (A::Output, B::Output) {
    let (mut one, mut other) = (pin!(one), pin!(other));
    let (mut ones, mut others) = (None, None);
    poll_fn(|context| {
        if ones.is_none()
            && let Poll::Ready(answer) = one.as_mut().poll(context)
        {
            ones = Some(answer);
        }
        if others.is_none()
            && let Poll::Ready(answer) = other.as_mut().poll(context)
        {
            others = Some(answer);
        }
        if ones.is_some() && others.is_some() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    (ones.unwrap(), others.unwrap())
}

/// The dispatch `name` of the sequence number `sequence`.
fn dispatch(name: &str, sequence: Option<u64>) -> Dispatch {
    let token = Secret::new("t".to_owned());
    let mut session = Session::new(token, Identify::new(0), Settings::new(), FakeRandom::of([]));
    let now = Timestamp::UNIX_EPOCH;
    session.start(now);
    session.received(now, HELLO).unwrap();
    let sequence = sequence.map_or_else(|| "null".to_owned(), |sequence| sequence.to_string());
    let frame = format!(r#"{{"op":0,"s":{sequence},"t":"{name}","d":{{}}}}"#);
    let effects = session.received(now, &frame).unwrap();
    match effects.into_iter().next() {
        Some(Effect::Dispatch(dispatch)) => dispatch,
        other => panic!("{other:?} is no dispatch"),
    }
}

#[test]
fn a_dispatch_that_hangs_serving_after_serving_is_dropped_in_time_and_counts_as_handled() {
    assert_eq!(WORK_WITHIN, SECOND * 900);
    let held = Held::new(WORK_WITHIN, Duration::from_hours(2), Flow::On);
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, greeted().receives(text(CREATED)))
        .opening(RESUMED, replayed())
        // The one that is current then goes on.
        .opening(RESUMED, replayed().expects(BEAT).pings(false).silent());
    let now = Duration::ZERO;
    let servings = both(
        held.first(&sockets),
        both(
            held.later(&sockets, SECOND * 150, now),
            held.later(&sockets, SECOND * 300, now),
        ),
    );
    // Fifteen minutes from when the first serving was delivered it.
    let ran = first(servings, held.timer.sleep(SECOND * 901));
    assert!(matches!(held.timer.ran(ran).unwrap(), Raced::Other(())));
    assert_eq!(
        held.worked(),
        (2, 0),
        "the third serving hands it over no more"
    );
    assert_eq!(held.kept(), [KEPT, PAST]);
    let dropped = Dropped::of(&dispatch("MESSAGE_CREATE", Some(2)), WORK_WITHIN);
    assert_eq!(held.keep.told(), [dropped], "it is told once");
    assert!(!held.live.lapsed(held.clock.now(), STALE));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_serving_whose_next_frame_is_always_there_runs_though_it_never_waits_for_one() {
    let held = Held::new(WORK_WITHIN, SECOND * 10, Flow::On);
    // Two minutes of messages, ten seconds each, and no beat due in them.
    let mut socket = ScriptedWebSocket::default()
        .receives(text(r#"{"op":10,"d":{"heartbeat_interval":3600000}}"#))
        .expects(IDENTIFY)
        .receives(text(READY));
    for sequence in 2..14 {
        let message = format!(r#"{{"op":0,"s":{sequence},"t":"MESSAGE_CREATE","d":{{}}}}"#);
        socket = socket.receives(text(&message));
    }
    let socket = socket.receives(Received::Closed(Some(4004)));
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let lapsed = Mutex::new(Vec::new());
    let beside = async {
        for wait in [61, 30, 28] {
            held.timer.sleep(Duration::from_secs(wait)).await;
            let looked = held.live.lapsed(held.clock.now(), STALE);
            lapsed.lock().unwrap().push(looked);
        }
        pending::<()>().await;
    };
    let served = held.timer.ran(first(held.first(&sockets), beside)).unwrap();
    assert!(matches!(served, Raced::One(Err(_))), "{served:?}");
    assert_eq!(held.worked(), (12, 12));
    assert_eq!(*lapsed.lock().unwrap(), [false; 3]);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_dispatch_read_in_a_wait_takes_nothing_off_it() {
    let held = Held::new(WORK_WITHIN, Duration::from_hours(2), Flow::On);
    // Read after twenty seconds of a wait of thirty, which the bot is long over.
    let socket = greeted().receives_at(text(CREATED), SECOND * 20, &held.timer);
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let ran = first(held.first(&sockets), held.timer.sleep(SECOND * 90));
    assert_eq!(held.timer.ran(ran).unwrap(), Raced::Other(()));
    assert_eq!(held.worked(), (1, 0));
    let lapsed = || held.live.lapsed(held.clock.now(), STALE);
    assert!(!lapsed(), "the wait's end, and a minute's grace");
    held.clock.advance(Duration::from_millis(1));
    assert!(lapsed());
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_dispatch_one_serving_is_done_with_is_done_with_for_the_next() {
    let held = Held::new(WORK_WITHIN, SECOND * 400, Flow::On);
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, greeted().receives(text(CREATED)))
        .opening(RESUMED, replayed().expects(BEAT).pings(false).silent());
    let servings = both(
        held.first(&sockets),
        held.later(&sockets, SECOND * 150, Duration::ZERO),
    );
    let ran = first(servings, held.timer.sleep(SECOND * 401));
    assert!(matches!(held.timer.ran(ran).unwrap(), Raced::Other(())));
    assert_eq!(held.worked(), (2, 1));
    assert_eq!(held.kept(), [KEPT, PAST]);
    assert_eq!(held.keep.told(), []);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_bot_done_as_the_next_serving_connects_is_handed_the_dispatch_no_more() {
    let held = Held::new(WORK_WITHIN, SECOND * 200, Flow::On);
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, greeted().receives(text(CREATED)))
        .opening(RESUMED, replayed().silent());
    let servings = both(
        held.first(&sockets),
        held.later(&sockets, SECOND * 150, SECOND * 100),
    );
    let ran = first(servings, held.timer.sleep(SECOND * 251));
    assert!(matches!(held.timer.ran(ran).unwrap(), Raced::Other(())));
    assert_eq!(held.worked(), (1, 1));
    assert_eq!(held.kept(), [KEPT, PAST]);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_dispatch_of_another_session_is_handed_over_though_its_number_and_name_are_known() {
    let held = Held::new(WORK_WITHIN, Duration::ZERO, Flow::Stop);
    // The bot is done with the second of `xyz`, whose place the storage did not
    // keep, so the next serving takes `abc` up, and is delivered its second.
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .expects(IDENTIFY)
        .receives(text(&READY.replace("abc", "xyz")))
        .receives(text(CREATED));
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, socket)
        .opening(RESUMED, replayed());
    assert_eq!(held.timer.ran(held.first(&sockets)).unwrap(), Ok(()));
    assert_eq!(held.worked(), (1, 1));
    let next = held.later(&sockets, Duration::ZERO, Duration::ZERO);
    assert_eq!(held.timer.ran(next).unwrap(), Ok(()));
    assert_eq!(held.worked(), (2, 2));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_serving_knows_the_session_discord_took_up_and_none_before() {
    let (clock, keep) = (StoppedClock::default(), Noted::default());
    let (timer, live) = (StoppedTimer::new(&clock), Live::default());
    let limit = limit(&clock, &timer);
    let watched = Watched {
        handler: &Bot { stops: false },
        keep: &keep,
        live: &live,
        generation: live.begin(clock.now()),
        limit: &limit,
        session: Mutex::default(),
    };
    assert_eq!(watched.known(), None);
    timer.ran(watched.resumable(&read(KEPT).unwrap())).unwrap();
    assert_eq!(watched.known(), Some(Secret::new("abc".to_owned())));
}

#[test]
fn a_bot_that_stops_its_session_so_late_stops_the_serving_that_is_current() {
    let held = Held::new(WORK_WITHIN, SECOND * 400, Flow::Stop);
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, greeted().receives(text(CREATED)))
        .opening(RESUMED, replayed());
    let servings = both(
        held.first(&sockets),
        held.later(&sockets, SECOND * 150, Duration::ZERO),
    );
    assert_eq!(held.timer.ran(servings).unwrap(), (Ok(()), Ok(())));
    assert_eq!(held.clock.now().as_second(), 400);
    assert_eq!(held.kept(), [KEPT, PAST, PAST]);
    assert!(held.live.lapsed(held.clock.now(), STALE), "none runs");
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_bot_has_as_long_for_a_dispatch_as_it_was_told() {
    let past = Duration::from_millis(1);
    for (takes, done) in [(SECOND * 5, 1), (SECOND * 5 + past, 0)] {
        let held = Held::new(SECOND * 5, takes, Flow::On);
        let socket = greeted().receives(text(CREATED)).silent();
        let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
        let ran = first(held.first(&sockets), held.timer.sleep(SECOND * 6));
        assert_eq!(held.timer.ran(ran).unwrap(), Raced::Other(()));
        assert_eq!(held.worked(), (1, done), "{takes:?}");
        assert_eq!(held.keep.told().len(), 1 - done);
        assert_eq!(held.kept(), [KEPT, PAST]);
        assert_eq!(sockets.finish(), Ok(()));
    }
}

/// A bot that hangs as it is told of anything but a dispatch.
struct Deaf;

impl discord::Handler for Deaf {
    fn dispatched(&self, _: Dispatch) -> impl Future<Output = Flow> + Send {
        std::future::ready(Flow::Stop)
    }

    async fn lost(&self, _: &Lost, _: Duration) -> Flow {
        pending().await
    }

    async fn unreadable(&self, _: &Error) -> Flow {
        pending().await
    }

    async fn resumable(&self, _: &Resumable) {
        pending::<()>().await;
    }
}

#[test]
fn a_bot_that_hangs_as_it_is_told_of_its_session_is_given_up_in_time() {
    let (clock, keep) = (StoppedClock::default(), Noted::default());
    let (timer, live) = (StoppedTimer::new(&clock), Live::default());
    let limit = limit(&clock, &timer);
    let watched = Watched {
        handler: &Deaf,
        keep: &keep,
        live: &live,
        generation: live.begin(clock.now()),
        limit: &limit,
        session: Mutex::default(),
    };
    let unread = Resumable::new(Secret::new("abc".to_owned()), 1, Some("http://x")).unwrap_err();
    let lost = timer.ran(watched.lost(&Lost::Silent, SECOND)).unwrap();
    assert_eq!((lost, clock.now().as_second()), (Flow::On, 900));
    let unreadable = timer.ran(watched.unreadable(&unread)).unwrap();
    assert_eq!((unreadable, clock.now().as_second()), (Flow::On, 1_800));
    timer.ran(watched.resumable(&read(KEPT).unwrap())).unwrap();
    assert_eq!(clock.now().as_second(), 2_700);
    assert_eq!(
        keep.kept(),
        [Some(KEPT.to_owned())],
        "the place is kept first"
    );
    assert_eq!(keep.told(), [Dropped::Told, Dropped::Told, Dropped::Told]);
}

#[test]
fn a_dispatch_is_known_again_by_its_session_its_number_and_its_name() {
    let now = Timestamp::UNIX_EPOCH;
    let id = |id: &str| Some(Secret::new(id.to_owned()));
    // Whether the second is taken as the first delivered again, once the first
    // is over where `over`.
    let again = |one: (Option<_>, Dispatch), other: (Option<_>, Dispatch), over: bool| {
        let live = Live::default();
        let first = live.hands(one.0, &one.1, now, SECOND);
        if over {
            assert!(first.ends(Flow::On));
        }
        Arc::ptr_eq(&first, &live.hands(other.0, &other.1, now, SECOND))
    };
    let made = |sequence| dispatch("MESSAGE_CREATE", sequence);
    for over in [false, true] {
        assert!(again(
            (id("a"), made(Some(2))),
            (id("a"), made(Some(2))),
            over
        ));
        for (one, other) in [
            ((id("a"), made(Some(2))), (id("b"), made(Some(2)))),
            ((id("a"), made(Some(2))), (id("a"), made(Some(3)))),
            (
                (id("a"), made(Some(2))),
                (id("a"), dispatch("RESUMED", Some(2))),
            ),
            ((id("a"), made(None)), (id("a"), made(None))),
        ] {
            assert!(!again(one, other, over), "{over}");
        }
        // A `READY` is of no session yet: it shares the time of the one the
        // bot still works on, and is another once that is over.
        let ready = || dispatch("READY", Some(1));
        assert_eq!(again((None, ready()), (id("old"), ready()), over), !over);
    }
}

/// Counts how often it is woken.
#[derive(Default)]
struct Woken(AtomicUsize);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn whoever_waits_for_a_dispatch_is_woken_once_as_it_is_over() {
    let now = Timestamp::UNIX_EPOCH;
    let handing = Live::default().hands(None, &dispatch("READY", Some(1)), now, SECOND);
    let woken = Arc::new(Woken::default());
    let waker = Waker::from(Arc::clone(&woken));
    let mut over = pin!(handing.over());
    for _ in 0..2 {
        let polled = over.as_mut().poll(&mut Context::from_waker(&waker));
        assert_eq!(polled, Poll::Pending);
    }
    assert!(handing.ends(Flow::Stop));
    assert!(!handing.ends(Flow::On), "it was over");
    assert_eq!(woken.0.load(Ordering::SeqCst), 1);
    assert_eq!(poll_once(handing.over()), Poll::Ready(Flow::Stop));
    // Its time, to the last of it and past it.
    let at = |millis| handing.left(Timestamp::from_millisecond(millis).unwrap());
    assert_eq!(at(0), SECOND);
    assert_eq!(at(999), Duration::from_millis(1));
    assert_eq!(at(1_001), Duration::ZERO);
}

#[test]
fn what_was_dropped_is_said_on_a_line_of_its_own() {
    let said = |name: &str, sequence| {
        Dropped::Dispatch(Quoted::new(name), sequence, WORK_WITHIN).to_string()
    };
    assert_eq!(
        said("MESSAGE_CREATE", Some(2)),
        "the bot's work on the dispatch \"MESSAGE_CREATE\" of the sequence number 2 was dropped, as it was not done within 900s, and it counts as handled"
    );
    let unnumbered = said("A\nB", None);
    assert!(!unnumbered.contains('\n') && !unnumbered.contains("number"));
    assert_eq!(
        Dropped::Told.to_string(),
        "what the bot does as its session tells it of a loss, a frame or its place was dropped, as it did not end"
    );
}
