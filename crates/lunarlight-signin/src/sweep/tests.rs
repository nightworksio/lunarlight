use std::collections::BTreeSet;

use http::HeaderMap;
use lunarlight_store::{Current, FailedKind, Pair, StoreError, Versionstamp};

use super::*;
use crate::testing::{
    Between, Crowded, Failing, NOW, Ports, begun, carrying, keys, loaded, proven, run,
};

/// The day a key is shown for after its time, thirty times.
const MONTH: u64 = 30 * 86_400;

fn size(keys: usize) -> PageSize {
    PageSize::new(keys).unwrap()
}

/// How many records a sweep of all of `held` removes.
fn swept(held: &Ports) -> usize {
    let all = run(Sessions::new().sweep(&*held.kv, &held.clock, None, size(1000))).unwrap();
    assert_eq!(all.next, None);
    all.removed
}

/// `value` kept as the record `parts` names below `auth`.
fn planted(held: &Ports, parts: &[&str], value: &str) {
    let below = std::iter::once("auth").chain(parts.iter().copied());
    let key: Vec<String> = below.map(str::to_owned).collect();
    let kept = run(held.kv.set_if(&key, value.as_bytes().to_vec(), None));
    assert!(kept.unwrap().is_some());
}

/// The kinds of record `held` keeps.
fn kinds(held: &Ports) -> BTreeSet<String> {
    let all = keys(held, &["auth"]).into_iter();
    all.filter_map(|key| key.get(1).cloned()).collect()
}

#[test]
fn a_record_is_removed_an_hour_past_its_time_and_a_key_a_month() {
    let held = Ports::seeded(1);
    let ends = format!(r#"{{"expires":{NOW}}}"#);
    let flows = [
        kind::ENROLMENT,
        kind::HALF,
        kind::RESET,
        kind::VERIFY,
        kind::LINK,
        kind::PROVIDER,
        kind::DEVICE,
        kind::PASSKEY,
    ];
    for kind in flows {
        planted(&held, &[kind, "a"], &ends);
        planted(&held, &[kind, "b"], "no record");
    }
    planted(&held, &[kind::KEY, "a"], &ends);
    held.later(3599);
    assert_eq!(swept(&held), 0);
    held.later(1);
    assert_eq!(swept(&held), flows.len());
    // What is no record of its kind is let be.
    assert_eq!(keys(&held, &["auth"]).len(), flows.len() + 1);
    held.later(MONTH - 3601);
    assert_eq!(swept(&held), 0);
    held.later(1);
    assert_eq!(swept(&held), 1);
    assert_eq!(keys(&held, &["auth", kind::KEY]), Vec::<Vec<String>>::new());
}

/// Each of these opens an account where it is gone.
#[test]
fn a_second_factor_and_the_number_sessions_are_ended_by_are_never_removed() {
    let held = Ports::seeded(1);
    let begun = begun(&held, "account-7");
    let sessions = Sessions::new();
    run(sessions.end_all(&*held.kv, &held.clock, begun.subject())).unwrap();
    planted(&held, &[kind::FACTOR, "a"], r#"{"expires":1}"#);
    planted(&held, &["notes", "a"], r#"{"expires":1}"#);
    planted(&held, &["alone"], r#"{"expires":1}"#);
    held.later(10 * 366 * 86_400);
    assert_eq!(swept(&held), 1, "the session");
    // What no kind of this crate's names is foreign; the rest is kept.
    let all = run(Sessions::new().sweep(&*held.kv, &held.clock, None, size(1000))).unwrap();
    assert_eq!((all.removed, all.foreign), (0, 2));
    let left = ["alone", "notes", kind::FACTOR, kind::EPOCH];
    assert_eq!(kinds(&held), BTreeSet::from(left.map(str::to_owned)));
}

#[test]
fn a_session_is_removed_an_hour_after_it_admits_nobody() {
    let held = Ports::seeded(1);
    begun(&held, "account-7");
    held.later(10_799);
    assert_eq!(swept(&held), 0);
    held.later(1);
    assert_eq!(swept(&held), 1);
    // By the lifetimes the application's sessions have.
    let short = Sessions::new().absolute(Duration::from_secs(100));
    let proven = proven(&held, &short, "account-7");
    let (kv, none) = (&*held.kv, HeaderMap::new());
    let started = run(short.start(kv, &held.random, &held.clock, &none, &proven)).unwrap();
    held.later(3700);
    assert_eq!(swept(&held), 0);
    assert!(loaded(&held, &carrying(started.cookie())).is_ok());
    let page = run(short.sweep(kv, &held.clock, None, size(9))).unwrap();
    assert_eq!(page.removed, 1);
}

#[test]
fn a_key_s_place_in_a_list_goes_once_the_key_is_gone() {
    let held = Ports::seeded(1);
    let lasts = format!(r#"{{"expires":{}}}"#, NOW + 9);
    planted(&held, &[kind::KEY, "kept"], &lasts);
    planted(&held, &[kind::KEY_OF, "ada", "kept"], "");
    planted(&held, &[kind::KEY_OF, "ada", "gone"], "");
    planted(&held, &[kind::KEY_OF, "odd"], "");
    assert_eq!(swept(&held), 1);
    let mut left = keys(&held, &["auth", kind::KEY_OF]);
    left.sort();
    assert_eq!(left.len(), 2);
    assert_eq!(left[0].last().map(String::as_str), Some("kept"));
}

/// A guess at Ada's password counted, one a minute allowed.
async fn guessed(held: &Ports) -> Result<(), SignInRefusal> {
    let limit = Limit::new("password-guess", Rate::every(Duration::from_mins(1)));
    let (below, counted) = (limited::below("auth"), [(&limit, "ada")]);
    limited::held(&*held.kv, &held.clock, &below, &counted).await
}

/// The store of `Ports`, in which Ada's password is guessed at just before a
/// record is removed.
struct Guessing<'p>(&'p Ports);

impl Current for Guessing<'_> {}

impl Kv for Guessing<'_> {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        self.0.kv.get(key)
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        self.0.kv.set_if(key, value, expected)
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let counted = guessed(self.0).await;
        counted.map_err(|_| StoreError::unavailable("no guess was counted"))?;
        self.0.kv.delete_if(key, expected).await
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.0.kv.list(prefix)
    }
}

/// Without the guess, whoever made it would have all of theirs again.
#[test]
fn a_count_written_as_it_is_swept_stays() {
    let held = Ports::seeded(1);
    run(guessed(&held)).unwrap();
    held.later(60);
    let sweep = Sessions::new();
    let page = run(sweep.sweep(&Guessing(&held), &held.clock, None, size(9))).unwrap();
    assert_eq!(page.removed, 0);
    let wait = Some(Duration::from_mins(1));
    assert_eq!(run(guessed(&held)), Err(SignInRefusal::Throttled { wait }));
    // One that others write each time it is read is left to the next sweep.
    held.later(60);
    let crowded = Crowded::of(&held.kv, kind::LIMIT, usize::MAX);
    let page = run(sweep.sweep(&crowded, &held.clock, None, size(9))).unwrap();
    assert_eq!(page.removed, 0);
    assert_eq!(swept(&held), 1);
}

#[test]
fn a_count_the_store_does_not_remove_is_said() {
    let held = Ports::seeded(1);
    run(guessed(&held)).unwrap();
    held.later(60);
    let failing = Failing::after(&held.kv, kind::LIMIT, 0);
    let refused = run(Sessions::new().sweep(&failing, &held.clock, None, size(9)));
    let failed = FailedKind::Unavailable;
    assert_eq!(refused, Err(SignInRefusal::Store { failed }));
    assert_eq!(swept(&held), 1);
}

#[test]
fn a_count_is_removed_once_it_holds_nothing() {
    let held = Ports::seeded(1);
    run(guessed(&held)).unwrap();
    planted(&held, &[kind::LIMIT, "password-guess", "odd"], "no count");
    planted(&held, &[kind::LIMIT, "alone"], r#"{"full_at_ms":1}"#);
    held.later(59);
    assert_eq!(swept(&held), 0);
    held.later(1);
    assert_eq!(swept(&held), 1);
    assert_eq!(keys(&held, &["auth", kind::LIMIT]).len(), 2);
}

#[test]
fn a_sweep_goes_on_where_its_last_page_ended_and_below_its_own_prefix_alone() {
    let held = Ports::seeded(1);
    for named in ["a", "b", "c"] {
        planted(&held, &[kind::RESET, named], r#"{"expires":1}"#);
    }
    let sweep = |sessions: Sessions, after| {
        run(sessions.sweep(&*held.kv, &held.clock, after, size(2))).unwrap()
    };
    let elsewhere = sweep(Sessions::new().prefix("notes"), None);
    let nothing = Swept {
        removed: 0,
        foreign: 0,
        next: None,
    };
    assert_eq!(elsewhere, nothing);
    let first = sweep(Sessions::new(), None);
    assert_eq!(first.removed, 2);
    assert!(first.next.is_some());
    let last = sweep(Sessions::new(), first.next);
    assert_eq!((last.removed, last.next), (1, None));
}

/// The person signs out as the record listed before their session is removed.
#[test]
fn a_record_that_is_gone_by_its_turn_is_not_counted() {
    let held = Ports::seeded(1);
    planted(&held, &[kind::RESET, "a"], r#"{"expires":1}"#);
    let session = begun(&held, "account-7");
    let between = Between::signing_out(&held, kind::RESET, &session);
    let page = run(Sessions::new().sweep(&between, &held.clock, None, size(9))).unwrap();
    assert_eq!(page.removed, 1, "the reset");
    let left = keys(&held, &["auth", kind::SESSION]);
    assert_eq!(left, Vec::<Vec<String>>::new());
}

#[test]
fn a_record_written_meanwhile_stays_and_a_store_that_fails_is_said() {
    let held = Ports::seeded(1);
    planted(&held, &[kind::RESET, "a"], r#"{"expires":1}"#);
    let crowded = Crowded::of(&held.kv, kind::RESET, 1);
    let page = run(Sessions::new().sweep(&crowded, &held.clock, None, size(9))).unwrap();
    assert_eq!(page.removed, 0);
    assert_eq!(keys(&held, &["auth", kind::RESET]).len(), 1);
    held.kv.fail_next(StoreError::unavailable("down"));
    let refused = run(Sessions::new().sweep(&*held.kv, &held.clock, None, size(9)));
    let failed = FailedKind::Unavailable;
    assert_eq!(refused, Err(SignInRefusal::Store { failed }));
    assert_eq!(swept(&held), 1);
}
