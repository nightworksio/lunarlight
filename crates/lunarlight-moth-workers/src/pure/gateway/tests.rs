use lunarlight_gateway::Reason;
use lunarlight_gateway::discord::Handler as _;
use lunarlight_gateway::discord::{GATEWAY, Identify, RESUMING_CLOSE, Session, Settings};
use lunarlight_socket::Received;
use lunarlight_testkit::gateway::discord::greeted;
use lunarlight_testkit::{
    FakeRandom, ScriptedWebSocket, ScriptedWebSockets, StoppedClock, StoppedTimer, answered,
};

use super::*;

const KEPT: &str = "lunarlight-gateway 1\n1\nwss://resume.discord.gg/\nabc";

fn place(id: &str, sequence: u64, url: Option<&str>) -> Resumable {
    Resumable::new(Secret::new(id.to_owned()), sequence, url).unwrap()
}

#[test]
fn a_place_is_kept_a_line_for_each_part_and_read_back_whole() {
    let resumable = place("abc", 1, Some("wss://resume.discord.gg"));
    let kept = written(&resumable);
    assert_eq!(kept.expose(), KEPT);
    assert!(!format!("{kept:?}").contains("abc"));
    assert_eq!(read(kept.expose()), Some(resumable));
    // A place with no address to resume at is read back with none.
    let unaddressed = place("xyz", 9, None);
    let kept = written(&unaddressed);
    assert_eq!(kept.expose(), "lunarlight-gateway 1\n9\n\nxyz");
    assert_eq!(read(kept.expose()), Some(unaddressed));
    assert!(KEY.starts_with("lunarlight-gateway/"));
}

#[test]
fn a_place_the_storage_did_not_keep_is_its_failure_and_not_the_alarms() {
    let said = || Quoted::new("storage is down");
    let unread = Unkept::Unread(said()).to_string();
    let unwritten = Unkept::Unwritten(said()).to_string();
    for (line, done) in [
        (unread, "could not be read from"),
        (unwritten, "was not kept in"),
    ] {
        assert!(line.starts_with("the place of a bot's session "), "{line}");
        assert!(line.contains(done), "{line}");
        assert!(line.contains("the object's storage"), "{line}");
        assert!(!line.contains("alarm"), "{line}");
    }
}

#[test]
fn a_place_this_version_did_not_write_is_none() {
    for kept in [
        "",
        "lunarlight-gateway 2\n1\n\nabc",
        "lunarlight-gateway 1\n",
        "lunarlight-gateway 1\n1",
        "lunarlight-gateway 1\n1\n",
        "lunarlight-gateway 1\none\n\nabc",
        "lunarlight-gateway 1\n-1\n\nabc",
        "lunarlight-gateway 1\n1\nhttps://resume.discord.gg/\nabc",
    ] {
        assert_eq!(read(kept), None, "{kept:?}");
    }
}

#[test]
fn a_serving_lapses_where_none_runs_or_it_has_not_waited_for_long() {
    assert_eq!(STALE, Duration::from_secs(60));
    let clock = StoppedClock::default();
    let live = Arc::new(Live::default());
    assert!(live.lapsed(clock.now(), STALE));
    let first = live.begin(clock.now());
    assert_eq!(first, 1);
    assert!(live.current(first));
    assert!(!live.lapsed(clock.now(), STALE));
    // Each wait the driver asks for moves the end the grace is counted from.
    let timer = Stamped::new(
        clock.clone(),
        StoppedTimer::new(&clock),
        Arc::clone(&live),
        first,
    );
    let _waiting = timer.sleep(Duration::from_secs(40));
    // Forty seconds and the grace of sixty.
    clock.advance(Duration::from_secs(100));
    assert!(!live.lapsed(clock.now(), STALE));
    clock.advance(Duration::from_millis(1));
    assert!(live.lapsed(clock.now(), STALE));
    // A serving begun since takes its place, and the first ends as it may.
    let second = live.begin(clock.now());
    assert_eq!(second, 2);
    assert!(!live.current(first));
    live.ended(first);
    assert!(!live.lapsed(clock.now(), STALE));
    // What the first still waits for says nothing of the second.
    let _outlasting = timer.sleep(Duration::from_hours(1));
    clock.advance(STALE);
    assert!(!live.lapsed(clock.now(), STALE));
    clock.advance(Duration::from_millis(1));
    assert!(live.lapsed(clock.now(), STALE));
    live.ended(second);
    assert!(live.lapsed(clock.now(), STALE));
}

/// Every place the object was told to keep, or none where it was told to
/// forget the one it kept, and what the console was told was dropped.
#[derive(Default)]
struct Noted {
    places: Mutex<Vec<Option<String>>>,
    told: Mutex<Vec<Dropped>>,
}

/// Notes `one` among what was `told`.
pub(super) fn noted<T: Clone>(told: &Mutex<Vec<T>>, one: &T) {
    told.lock().unwrap().push(one.clone());
}

impl Noted {
    fn kept(&self) -> Vec<Option<String>> {
        self.places.lock().unwrap().clone()
    }

    fn told(&self) -> Vec<Dropped> {
        self.told.lock().unwrap().clone()
    }
}

impl Keep for Noted {
    async fn keep(&self, place: Option<Secret<String>>) {
        let place = place.map(|place| place.expose().clone());
        self.places.lock().unwrap().push(place);
    }

    fn dropped(&self, dropped: &Dropped) {
        noted(&self.told, dropped);
    }
}

/// A bot that stops at its first dispatch where `stops` says so.
struct Bot {
    stops: bool,
}

impl discord::Handler for Bot {
    fn dispatched(&self, _: Dispatch) -> impl std::future::Future<Output = Flow> + Send {
        std::future::ready(if self.stops { Flow::Stop } else { Flow::On })
    }
}

type Under<'a> = discord::Driven<
    FakeRandom,
    &'a ScriptedWebSockets,
    &'a StoppedClock,
    Stamped<&'a StoppedClock, &'a StoppedTimer>,
>;

/// The time a bot has for its work, by the time of the test.
fn limit<'a>(
    clock: &'a StoppedClock,
    timer: &'a StoppedTimer,
) -> Limit<&'a StoppedClock, &'a StoppedTimer> {
    Limit::new(clock, timer, WORK_WITHIN)
}

fn carried<'a>(
    sockets: &'a ScriptedWebSockets,
    clock: &'a StoppedClock,
    timer: &'a StoppedTimer,
    live: &Arc<Live>,
    generation: u64,
) -> Under<'a> {
    let identify = Identify::new(1 << 9).properties("linux", "my-bot", "my-bot");
    let token = Secret::new("bot-token".to_owned());
    let session = Session::new(token, identify, Settings::new(), FakeRandom::of([]));
    let stamped = Stamped::new(clock, timer, Arc::clone(live), generation);
    discord::Driven::new(session, sockets, clock, stamped)
}

#[test]
fn a_serving_keeps_each_place_and_the_last_as_the_bot_stops_it() {
    let (clock, keep) = (StoppedClock::default(), Noted::default());
    let live = Arc::<Live>::default();
    let timer = StoppedTimer::new(&clock);
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, greeted());
    let generation = live.begin(clock.now());
    let driven = carried(&sockets, &clock, &timer, &live, generation);
    let bot = Bot { stops: true };
    let served = timer.ran(served(
        driven,
        &bot,
        &keep,
        &live,
        generation,
        &limit(&clock, &timer),
    ));
    assert_eq!(served.unwrap(), Ok(()));
    let kept = Some(KEPT.to_owned());
    assert_eq!(keep.kept(), [kept.clone(), kept]);
    let closed = format!("CLOSE {RESUMING_CLOSE}");
    assert_eq!(sockets.transcript().last(), Some(&closed));
    assert!(live.lapsed(clock.now(), STALE));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_serving_another_took_the_place_of_stops_and_keeps_nothing() {
    let (clock, keep) = (StoppedClock::default(), Noted::default());
    let live = Arc::<Live>::default();
    let timer = StoppedTimer::new(&clock);
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, greeted());
    let outdone = live.begin(clock.now());
    let driven = carried(&sockets, &clock, &timer, &live, outdone);
    live.begin(clock.now());
    let bot = Bot { stops: false };
    let served = timer.ran(served(
        driven,
        &bot,
        &keep,
        &live,
        outdone,
        &limit(&clock, &timer),
    ));
    assert_eq!(served.unwrap(), Ok(()));
    assert_eq!(keep.kept(), Vec::<Option<String>>::new());
    let closed = format!("CLOSE {RESUMING_CLOSE}");
    assert_eq!(sockets.transcript().last(), Some(&closed));
    // The serving that took its place runs on.
    assert!(!live.lapsed(clock.now(), STALE));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_session_that_stops_forgets_its_place() {
    let (clock, keep) = (StoppedClock::default(), Noted::default());
    let live = Arc::<Live>::default();
    let timer = StoppedTimer::new(&clock);
    let socket = greeted().receives(Received::Closed(Some(4004)));
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let generation = live.begin(clock.now());
    let driven = carried(&sockets, &clock, &timer, &live, generation);
    let bot = Bot { stops: false };
    let served = timer.ran(served(
        driven,
        &bot,
        &keep,
        &live,
        generation,
        &limit(&clock, &timer),
    ));
    let stopped = served.unwrap().unwrap_err();
    assert_eq!(
        (stopped.reason(), stopped.code()),
        (Reason::Closed, Some(4004))
    );
    assert_eq!(keep.kept(), [Some(KEPT.to_owned()), None]);
    assert!(live.lapsed(clock.now(), STALE));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_current_serving_hands_its_bot_each_loss_and_unreadable_frame_and_an_outdone_one_stops() {
    let (clock, keep, live) = (
        StoppedClock::default(),
        Noted::default(),
        Arc::<Live>::default(),
    );
    let timer = StoppedTimer::new(&clock);
    // An error of the gateway's own: the one a session closed as 4004 stops with.
    let socket = greeted().receives(Received::Closed(Some(4004)));
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let generation = live.begin(clock.now());
    let driven = carried(&sockets, &clock, &timer, &live, generation);
    let bot = Bot { stops: false };
    let served = timer.ran(served(
        driven,
        &bot,
        &keep,
        &live,
        generation,
        &limit(&clock, &timer),
    ));
    let error = served.unwrap().unwrap_err();
    assert_eq!(sockets.finish(), Ok(()));

    let limit = limit(&clock, &timer);
    let current = Watched {
        handler: &bot,
        keep: &keep,
        live: &live,
        generation: live.begin(clock.now()),
        limit: &limit,
        session: Mutex::default(),
    };
    let wait = Duration::from_secs(1);
    assert_eq!(
        answered(current.lost(&Lost::Silent, wait)).unwrap(),
        Flow::On
    );
    assert_eq!(answered(current.unreadable(&error)).unwrap(), Flow::On);
    live.begin(clock.now());
    let outdone = answered(current.lost(&Lost::Silent, wait)).unwrap();
    assert_eq!(outdone, Flow::Stop);
    assert_eq!(answered(current.unreadable(&error)).unwrap(), Flow::Stop);
}

#[test]
fn a_session_that_stops_after_another_took_its_place_forgets_nothing() {
    let (clock, keep) = (StoppedClock::default(), Noted::default());
    let live = Arc::<Live>::default();
    let timer = StoppedTimer::new(&clock);
    // Discord refuses the token before it greets the socket.
    let socket = ScriptedWebSocket::default().receives(Received::Closed(Some(4004)));
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let outdone = live.begin(clock.now());
    let driven = carried(&sockets, &clock, &timer, &live, outdone);
    live.begin(clock.now());
    let bot = Bot { stops: false };
    let served = timer.ran(served(
        driven,
        &bot,
        &keep,
        &live,
        outdone,
        &limit(&clock, &timer),
    ));
    let refused = served.unwrap().unwrap_err();
    assert_eq!((refused.kind(), refused.code()), ("closed", Some(4004)));
    assert_eq!(keep.kept(), Vec::<Option<String>>::new());
    assert!(
        !live.lapsed(clock.now(), STALE),
        "the serving that took its place runs on"
    );
    assert_eq!(sockets.finish(), Ok(()));
}

mod stuck;
