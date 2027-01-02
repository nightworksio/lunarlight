//! A session begun again while somebody signs out of it, in every order.

use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::SeqCst;

use lunarlight_store::PageSize;

use super::super::renewed::{FOLLOWED, MOST_RENEWALS};
use super::*;
use crate::testing::{failing_kv, keys};

/// What another request does, whatever it answers.
type Work<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

/// A store that keeps what the store of `held` keeps, in which another
/// request runs from its beginning to its end just before the call `at`,
/// the first being 0.
struct Amid<'a> {
    held: &'a Ports,
    at: usize,
    asked: AtomicUsize,
    other: &'a (dyn Fn() -> Work<'a> + Sync),
}

impl Amid<'_> {
    async fn reached(&self) {
        if self.asked.fetch_add(1, SeqCst) == self.at {
            (self.other)().await;
        }
    }
}

impl Current for Amid<'_> {}

impl Kv for Amid<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.reached().await;
        self.held.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.reached().await;
        self.held.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.reached().await;
        self.held.kv.delete_if(key, expected).await
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.held.kv.list(prefix)
    }
}

/// How a session is begun again.
#[derive(Debug, Clone, Copy)]
enum Renews {
    Rotate,
    EndOthers,
}

const RENEWS: [Renews; 2] = [Renews::Rotate, Renews::EndOthers];

impl Renews {
    async fn run<K: Kv + Current>(
        self,
        kv: &K,
        held: &Ports,
        session: &Session,
    ) -> Result<Started, SignInRefusal> {
        let (sessions, random, clock) = (Sessions::new(), &held.random, &held.clock);
        match self {
            Self::Rotate => sessions.rotate(kv, random, clock, session).await,
            Self::EndOthers => sessions.end_others(kv, random, clock, session).await,
        }
    }
}

/// How the browser that holds a session leaves it.
#[derive(Debug, Clone, Copy)]
enum Leaves {
    /// By a request that found the session before.
    End,
    /// By signing out, with the cookie alone.
    SignOut,
    /// By signing in as somebody else, with the cookie alone.
    SignIn,
}

const LEAVES: [Leaves; 3] = [Leaves::End, Leaves::SignOut, Leaves::SignIn];

impl Leaves {
    async fn run<K: Kv + Current>(
        self,
        kv: &K,
        held: &Ports,
        browser: &Started,
    ) -> Result<(), SignInRefusal> {
        let sessions = Sessions::new();
        match self {
            Self::End => sessions.end(kv, browser.session()).await.map(|_| ()),
            Self::SignOut => {
                let cookies = carrying(browser.cookie());
                let left = sessions.sign_out(kv, &held.clock, &cookies).await;
                left.map(|_| ())
            }
            Self::SignIn => {
                let cookies = carrying(browser.cookie());
                let other = sessions.proving(kv, "account-8").await?.held();
                let started = sessions.start(kv, &held.random, &held.clock, &cookies, &other);
                started.await.map(|_| ())
            }
        }
    }
}

/// A browser signed in, and the ports it was signed in by.
fn signed_in() -> (Ports, Started) {
    let ports = Ports::seeded(1);
    let begun = started(&ports, &Sessions::new(), &HeaderMap::new(), "account-7");
    (ports, begun)
}

/// Whether the cookie of `begun` opens a session.
fn opens(ports: &Ports, begun: &Started) -> bool {
    match loaded(ports, &Sessions::new(), &carrying(begun.cookie())) {
        Ok(found) => found.is_some(),
        Err(refused) => {
            assert_eq!(refused, SignInRefusal::NoSession);
            false
        }
    }
}

/// The records of sessions `ports` holds, each as its text.
fn records(ports: &Ports) -> Vec<String> {
    let prefix = ["auth", "session"].map(str::to_owned);
    let pairs = run(ports.kv.list(&prefix)).unwrap().into_iter();
    pairs
        .map(|pair| String::from_utf8(pair.value).unwrap())
        .collect()
}

/// How many sessions of account-7 `ports` holds.
fn kept(ports: &Ports) -> usize {
    let all = records(ports).into_iter();
    all.filter(|record| record.contains("account-7")).count()
}

/// Somebody leaves the session before each step of its renewal, and after
/// the last.
#[test]
fn whoever_signs_out_while_the_session_is_begun_again_is_signed_out() {
    for renews in RENEWS {
        for leaves in LEAVES {
            let mut at = 0;
            loop {
                let (ports, here) = signed_in();
                let other = || -> Work<'_> {
                    Box::pin(async { leaves.run(&ports.kv, &ports, &here).await.unwrap() })
                };
                let amid = Amid {
                    held: &ports,
                    at,
                    asked: AtomicUsize::new(0),
                    other: &other,
                };
                let renewed = run(renews.run(&amid, &ports, here.session()));
                let last = amid.asked.load(SeqCst) <= at;
                if last {
                    run(other());
                }
                let told = format!("{renews:?}, {leaves:?}, before call {at}");
                assert!(!opens(&ports, &here), "{told}");
                match renewed {
                    Ok(renewed) => assert!(!opens(&ports, &renewed), "{told}"),
                    Err(refused) => assert_eq!(refused, SignInRefusal::NoSession, "{told}"),
                }
                assert_eq!(kept(&ports), 0, "{told}");
                if last {
                    break;
                }
                at += 1;
            }
            assert!(at >= 3, "{renews:?} asks the store for no less");
        }
    }
}

/// The session is begun again before each step of the sign-out.
#[test]
fn whoever_signs_out_is_signed_out_of_the_session_it_is_begun_again_as() {
    for renews in RENEWS {
        for leaves in LEAVES {
            let mut at = 0;
            loop {
                let (ports, here) = signed_in();
                let handed = Mutex::new(None);
                let other = || -> Work<'_> {
                    Box::pin(async {
                        let renewed = renews.run(&ports.kv, &ports, here.session()).await;
                        *handed.lock().unwrap() = Some(renewed);
                    })
                };
                let amid = Amid {
                    held: &ports,
                    at,
                    asked: AtomicUsize::new(0),
                    other: &other,
                };
                assert_eq!(run(leaves.run(&amid, &ports, &here)), Ok(()));
                let last = amid.asked.load(SeqCst) <= at;
                if last {
                    run(other());
                }
                let told = format!("{renews:?}, {leaves:?}, before call {at}");
                assert!(!opens(&ports, &here), "{told}");
                match handed.lock().unwrap().take().unwrap() {
                    Ok(renewed) => assert!(!opens(&ports, &renewed), "{told}"),
                    Err(refused) => assert_eq!(refused, SignInRefusal::NoSession, "{told}"),
                }
                assert_eq!(kept(&ports), 0, "{told}");
                if last {
                    break;
                }
                at += 1;
            }
            assert!(at >= 2, "{leaves:?} asks the store for no less");
        }
    }
}

/// Two requests of one session each begin it again: one of them does.
#[test]
fn a_session_begun_again_twice_at_once_is_one_session() {
    let mut at = 0;
    loop {
        let (ports, here) = signed_in();
        let handed = Mutex::new(None);
        let other = || -> Work<'_> {
            Box::pin(async {
                let renewed = Renews::Rotate.run(&ports.kv, &ports, here.session()).await;
                *handed.lock().unwrap() = Some(renewed);
            })
        };
        let amid = Amid {
            held: &ports,
            at,
            asked: AtomicUsize::new(0),
            other: &other,
        };
        let first = run(Renews::Rotate.run(&amid, &ports, here.session()));
        let last = amid.asked.load(SeqCst) <= at;
        if last {
            run(other());
        }
        let second = handed.lock().unwrap().take().unwrap();
        let (won, refused) = match (first, second) {
            (Ok(won), Err(refused)) | (Err(refused), Ok(won)) => (won, refused),
            (first, second) => panic!("before call {at}: {first:?} and {second:?}"),
        };
        assert_eq!(refused, SignInRefusal::NoSession, "before call {at}");
        assert!(opens(&ports, &won), "before call {at}");
        assert!(!opens(&ports, &here), "before call {at}");
        assert_eq!(kept(&ports), 1, "before call {at}");
        if last {
            break;
        }
        at += 1;
    }
    assert_eq!(at, 3, "the new record, the old one read, and the mark");
}

/// Another tab loads a page, which writes the session as used.
#[test]
fn a_session_used_as_it_is_begun_again_is_begun_again() {
    for at in 0..3 {
        let (ports, here) = signed_in();
        ports.later(60);
        let other = || -> Work<'_> {
            Box::pin(async {
                let (sessions, cookies) = (Sessions::new(), carrying(here.cookie()));
                let found = sessions.load(&ports.kv, &ports.clock, &cookies).await;
                assert!(found.unwrap().is_some());
            })
        };
        let amid = Amid {
            held: &ports,
            at,
            asked: AtomicUsize::new(0),
            other: &other,
        };
        let renewed = run(Renews::Rotate.run(&amid, &ports, here.session())).unwrap();
        assert!(opens(&ports, &renewed), "before call {at}");
        assert!(!opens(&ports, &here), "before call {at}");
    }
    // Written each time it is read, it stands.
    let (ports, here) = signed_in();
    let refused = run(Renews::Rotate.run(&Racing(&ports.kv), &ports, here.session()));
    let failed = FailedKind::Unavailable;
    assert_eq!(refused.unwrap_err(), SignInRefusal::Store { failed });
    assert!(opens(&ports, &here));
}

#[test]
fn what_marks_a_session_begun_again_names_no_id_and_is_no_session() {
    let (ports, here) = signed_in();
    let next = run(Renews::Rotate.run(&ports.kv, &ports, here.session())).unwrap();
    let named = SessionKey::of(next.cookie().value().expose()).hex();
    let mark = format!(r#"{{"next":"{named}","expires":{}}}"#, NOW + 300);
    let held = || run(ports.kv.get(&here.session().key)).unwrap().unwrap();
    assert_eq!(String::from_utf8(held().value).unwrap(), mark);
    // Neither the old id nor what the mark names opens anything, and no
    // request that presents either takes the mark away.
    let guessed = format!("__Host-session={named}");
    let guessed = headers(&[("cookie", guessed.as_str())]);
    let refused = loaded(&ports, &Sessions::new(), &guessed);
    assert_eq!(refused, Err(SignInRefusal::NoSession));
    assert!(!opens(&ports, &here));
    let sessions = Sessions::new();
    let stands = run(sessions.stands(&ports.kv, here.session()));
    assert_eq!(stands, Err(SignInRefusal::NoSession));
    for renews in RENEWS {
        let again = run(renews.run(&ports.kv, &ports, here.session()));
        assert_eq!(again.unwrap_err(), SignInRefusal::NoSession, "{renews:?}");
    }
    assert_eq!(String::from_utf8(held().value).unwrap(), mark);
    assert!(opens(&ports, &next));
}

/// A copy of the old cookie is of no use once the browser has the new one.
#[test]
fn the_old_id_ends_the_new_session_for_five_minutes_alone() {
    let lasts = FOLLOWED.as_secs();
    for (later, stands) in [(lasts - 1, false), (lasts, true)] {
        for leaves in [Leaves::SignOut, Leaves::SignIn] {
            let (ports, here) = signed_in();
            let next = run(Renews::Rotate.run(&ports.kv, &ports, here.session())).unwrap();
            ports.later(later);
            run(leaves.run(&ports.kv, &ports, &here)).unwrap();
            assert_eq!(opens(&ports, &next), stands, "{leaves:?}, {later}");
            // A request that found the session as it was ends it at any time.
            run(Leaves::End.run(&ports.kv, &ports, &here)).unwrap();
            assert!(!opens(&ports, &next), "{leaves:?}, {later}");
        }
    }
}

#[test]
fn a_sign_out_follows_as_many_renewals_as_there_were_up_to_a_bound() {
    for (renewals, ends) in [(MOST_RENEWALS, true), (MOST_RENEWALS + 1, false)] {
        let (ports, here) = signed_in();
        let mut last = here.clone();
        for _ in 0..renewals {
            last = run(Renews::Rotate.run(&ports.kv, &ports, last.session())).unwrap();
        }
        let ended = run(Leaves::End.run(&ports.kv, &ports, &here));
        let failed = FailedKind::Unavailable;
        let refused = (!ends).then_some(SignInRefusal::Store { failed });
        assert_eq!(ended.err(), refused, "{renewals}");
        assert_eq!(opens(&ports, &last), !ends, "{renewals}");
    }
}

/// Nobody is told that they are signed out of a session that stands, and
/// whoever asks again is.
#[test]
fn a_sign_out_the_store_did_not_answer_is_asked_again() {
    let (ports, here) = signed_in();
    let next = run(Renews::Rotate.run(&ports.kv, &ports, here.session())).unwrap();
    let failing = failing_kv(&ports.kv, "session", 0);
    let failed = FailedKind::Unavailable;
    for leaves in LEAVES {
        let refused = run(leaves.run(&failing, &ports, &here));
        assert_eq!(refused, Err(SignInRefusal::Store { failed }), "{leaves:?}");
        assert!(opens(&ports, &next), "{leaves:?}");
    }
    run(Leaves::End.run(&ports.kv, &ports, &here)).unwrap();
    assert!(!opens(&ports, &next));
    // What the mark leads to is gone, and there is nothing more to end.
    assert_eq!(run(Leaves::End.run(&ports.kv, &ports, &here)), Ok(()));
}

/// A store that keeps a write over a session and does not say so, as one
/// whose connection closed before its answer came.
struct Unheard<'k>(&'k FakeKv);

impl Current for Unheard<'_> {}

impl Kv for Unheard<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let over = key[1] == "session" && expected.is_some();
        let written = self.0.set_if(key, value, expected).await?;
        if over {
            return Err(StoreError::unavailable("no answer"));
        }
        Ok(written)
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.0.list(prefix)
    }
}

#[test]
fn a_mark_that_was_kept_unheard_leaves_its_person_signed_in() {
    for renews in RENEWS {
        let (ports, here) = signed_in();
        let next = run(renews.run(&Unheard(&ports.kv), &ports, here.session())).unwrap();
        assert!(opens(&ports, &next), "{renews:?}");
        assert!(!opens(&ports, &here), "{renews:?}");
        assert_eq!(kept(&ports), 1, "{renews:?}");
    }
}

/// A store that answers one key as it was, and writes as the store it wraps.
struct Behind<'k> {
    kv: &'k FakeKv,
    key: Vec<String>,
    was: Option<Stamped>,
}

impl Current for Behind<'_> {}

impl Kv for Behind<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        if key == self.key {
            return Ok(self.was.clone());
        }
        self.kv.get(key).await
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        self.kv.set_if(key, value, expected)
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.kv.delete_if(key, expected)
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.kv.list(prefix)
    }
}

/// The session read as it was before the other request came: nobody is told
/// that they are signed out, and nobody who signed out is signed in.
#[test]
fn a_session_read_as_it_was_is_neither_ended_nor_begun_again() {
    let failed = FailedKind::Unavailable;
    let read_before = |ports: &Ports, here: &Started| {
        let key = here.session().key.clone();
        let was = run(ports.kv.get(&key)).unwrap();
        (key, was)
    };
    for leaves in LEAVES {
        let (ports, here) = signed_in();
        let (key, was) = read_before(&ports, &here);
        let next = run(Renews::Rotate.run(&ports.kv, &ports, here.session())).unwrap();
        let kv = &ports.kv;
        let refused = run(leaves.run(&Behind { kv, key, was }, &ports, &here));
        assert_eq!(refused, Err(SignInRefusal::Store { failed }), "{leaves:?}");
        assert!(opens(&ports, &next), "{leaves:?}");
    }
    for renews in RENEWS {
        let (ports, here) = signed_in();
        let (key, was) = read_before(&ports, &here);
        run(Leaves::SignOut.run(&ports.kv, &ports, &here)).unwrap();
        let kv = &ports.kv;
        let refused = run(renews.run(&Behind { kv, key, was }, &ports, here.session()));
        let refused = refused.unwrap_err();
        assert_eq!(refused, SignInRefusal::Store { failed }, "{renews:?}");
        assert_eq!(kept(&ports), 0, "{renews:?}");
    }
}

/// The process stops, or the store does, after the new record is written.
#[test]
fn a_renewal_cut_short_leaves_the_session_and_a_record_that_ends_by_itself() {
    let (ports, here) = signed_in();
    let failing = failing_kv(&ports.kv, "session", 1);
    let cut = run(Renews::Rotate.run(&failing, &ports, here.session()));
    let failed = FailedKind::Unavailable;
    assert_eq!(cut.unwrap_err(), SignInRefusal::Store { failed });
    assert!(opens(&ports, &here));
    assert_eq!(kept(&ports), 2);
    run(Leaves::End.run(&ports.kv, &ports, &here)).unwrap();
    assert_eq!(swept(&ports, 10_799), 0);
    assert_eq!(swept(&ports, 1), 1);
    assert_eq!(kept(&ports), 0);
}

/// How many records a sweep removes `seconds` later.
fn swept(ports: &Ports, seconds: u64) -> usize {
    ports.later(seconds);
    let size = PageSize::new(100).unwrap();
    let page = run(Sessions::new().sweep(&ports.kv, &ports.clock, None, size));
    page.unwrap().removed
}

#[test]
fn a_mark_is_swept_an_hour_after_it_ends_and_never_the_session_it_names() {
    let (ports, here) = signed_in();
    let next = run(Renews::Rotate.run(&ports.kv, &ports, here.session())).unwrap();
    assert_eq!(swept(&ports, 3899), 0);
    assert_eq!(swept(&ports, 1), 1);
    assert_eq!(
        keys(&ports, &["auth", "session"]),
        [next.session().key.clone()]
    );
    assert!(opens(&ports, &next));
    // With the mark gone, there is nothing left to end by the old id.
    run(Leaves::End.run(&ports.kv, &ports, &here)).unwrap();
    assert!(opens(&ports, &next));
}

/// A request finds the session unused for too long, and between its read
/// and its removal another, which found it in time, begins it again.
#[test]
fn a_mark_is_not_taken_for_the_session_whose_time_was_up() {
    let (ports, here) = signed_in();
    ports.later(7200);
    let handed = Mutex::new(None);
    let other = || -> Work<'_> {
        Box::pin(async {
            let renewed = Renews::Rotate.run(&ports.kv, &ports, here.session()).await;
            *handed.lock().unwrap() = Some(renewed);
        })
    };
    // The session's read, the epoch's, and the removal.
    let amid = Amid {
        held: &ports,
        at: 2,
        asked: AtomicUsize::new(0),
        other: &other,
    };
    let found = run(Sessions::new().load(&amid, &ports.clock, &carrying(here.cookie())));
    assert_eq!(found, Err(SignInRefusal::SessionIdle));
    let next = handed.lock().unwrap().take().unwrap().unwrap();
    assert!(opens(&ports, &next));
    run(Leaves::End.run(&ports.kv, &ports, &here)).unwrap();
    assert!(!opens(&ports, &next));
}
