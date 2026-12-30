//! A subject's sessions ended at once, by the epoch they are begun under.

use std::sync::atomic::{AtomicUsize, Ordering};

use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::StoppedClock;
use lunarlight_token::{Keys, Mint, Signing};

use super::*;
use crate::Bearers;
use crate::testing::{Failing, key};

/// The key a subject's epoch is kept at, below `auth`.
fn epoch_key(subject: &str) -> Vec<String> {
    Place::new("auth", "session-epoch").of_token(subject)
}

/// What the store keeps as the epoch of `subject`, where it keeps one.
fn epoch_kept(ports: &Ports, subject: &str) -> Option<String> {
    let kept = run(ports.kv.get(&epoch_key(subject))).unwrap()?;
    Some(String::from_utf8(kept.value).unwrap())
}

fn ended_all(ports: &Ports, sessions: &Sessions, subject: &str) -> Result<(), SignInRefusal> {
    run(sessions.end_all(&ports.kv, &ports.clock, subject))
}

#[test]
fn every_session_of_a_subject_is_ended_at_once_and_no_other_s() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let none = HeaderMap::new();
    let laptop = started(&ports, &sessions, &none, "account-7");
    let phone = started(&ports, &sessions, &none, "account-7");
    let other = started(&ports, &sessions, &none, "account-8");
    assert_eq!(epoch_kept(&ports, "account-7"), None);
    assert_eq!(run(sessions.ended(&ports.kv, "account-7")), Ok(None));
    ports.later(5);
    ended_all(&ports, &sessions, "account-7").unwrap();
    for ended in [&laptop, &phone] {
        assert_eq!(
            loaded(&ports, &sessions, &carrying(ended.cookie())),
            Err(SignInRefusal::NoSession)
        );
    }
    let found = loaded(&ports, &sessions, &carrying(other.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(other.session()));
    // One write ended them, kept under the subject's hash and not its
    // name, and each record is left to be swept.
    assert_eq!(
        epoch_kept(&ports, "account-7"),
        Some(format!(r#"{{"epoch":1,"ended":{}}}"#, NOW + 5))
    );
    assert_eq!(epoch_kept(&ports, "account-8"), None);
    assert!(!epoch_key("account-7").contains(&"account-7".to_owned()));
    assert_eq!(run(ports.kv.list(&[])).unwrap().len(), 4);
    assert_eq!(
        run(sessions.ended(&ports.kv, "account-7")),
        Ok(Some(NOW + 5))
    );
    assert_eq!(run(sessions.ended(&ports.kv, "account-8")), Ok(None));
    // Whoever signs in after it is signed in.
    let again = started(&ports, &sessions, &none, "account-7");
    let found = loaded(&ports, &sessions, &carrying(again.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(again.session()));
    // And is ended by the next ending, which is counted on.
    ended_all(&ports, &sessions, "account-7").unwrap();
    assert_eq!(
        loaded(&ports, &sessions, &carrying(again.cookie())),
        Err(SignInRefusal::NoSession)
    );
    assert_eq!(
        epoch_kept(&ports, "account-7"),
        Some(format!(r#"{{"epoch":2,"ended":{}}}"#, NOW + 5))
    );
    assert_eq!(
        ended_all(&ports, &sessions, ""),
        Err(SignInRefusal::Setting {
            what: "session's subject"
        })
    );
}

#[test]
fn a_session_begun_as_its_subject_s_were_ended_is_ended_with_them() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let between = Between::writing(&ports, "session", "account-7");
    let none = HeaderMap::new();
    let ada = proven(&ports, &sessions, "account-7");
    let begun = run(sessions.start(&between, &ports.random, &ports.clock, &none, &ada)).unwrap();
    assert_eq!(
        loaded(&ports, &sessions, &carrying(begun.cookie())),
        Err(SignInRefusal::NoSession)
    );
    // The next is begun under the number they were ended at.
    let next = started(&ports, &sessions, &none, "account-7");
    let found = loaded(&ports, &sessions, &carrying(next.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(next.session()));
}

#[test]
fn a_session_rotated_after_its_subject_s_were_ended_stays_ended() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let begun = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let session = loaded(&ports, &sessions, &carrying(begun.cookie()))
        .unwrap()
        .unwrap();
    ended_all(&ports, &sessions, "account-7").unwrap();
    let rotated = run(sessions.rotate(&ports.kv, &ports.random, &ports.clock, &session)).unwrap();
    assert_eq!(
        loaded(&ports, &sessions, &carrying(rotated.cookie())),
        Err(SignInRefusal::NoSession)
    );
}

/// Somebody signs out in one tab while another request of the session is
/// under way, which began before.
#[test]
fn a_session_signed_out_of_meanwhile_is_not_begun_again() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let none = HeaderMap::new();
    let here = started(&ports, &sessions, &none, "account-7");
    let there = started(&ports, &sessions, &none, "account-7");
    let session = here.session();
    let (kv, random, clock) = (&ports.kv, &ports.random, &ports.clock);
    assert_eq!(run(sessions.stands(kv, session)), Ok(()));
    run(sessions.end(kv, session)).unwrap();
    let refused = [
        run(sessions.stands(kv, session)).err(),
        run(sessions.rotate(kv, random, clock, session)).err(),
        run(sessions.end_others(kv, random, clock, session)).err(),
    ];
    assert_eq!(refused, [const { Some(SignInRefusal::NoSession) }; 3]);
    // The one session left is the other's, and nothing ended it.
    assert_eq!(run(kv.list(&[])).unwrap().len(), 1);
    let found = loaded(&ports, &sessions, &carrying(there.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(there.session()));
}

/// Somebody signs out while the session is begun again, before each thing
/// that is written or removed for it.
#[test]
fn a_session_signed_out_of_as_it_is_begun_again_is_not() {
    for kind in ["session-epoch", "session"] {
        let ports = Ports::seeded(1);
        let sessions = Sessions::new();
        let none = HeaderMap::new();
        let here = started(&ports, &sessions, &none, "account-7");
        let there = started(&ports, &sessions, &none, "account-7");
        let between = Between::signing_out(&ports, kind, here.session());
        let (random, clock) = (&ports.random, &ports.clock);
        let kept = run(sessions.end_others(&between, random, clock, here.session()));
        assert_eq!(kept.unwrap_err(), SignInRefusal::NoSession, "{kind}");
        // The other's record alone is left, and it is ended.
        let session = ["auth", "session"].map(str::to_owned);
        assert_eq!(run(ports.kv.list(&session)).unwrap().len(), 1, "{kind}");
        for browser in [&here, &there] {
            let found = loaded(&ports, &sessions, &carrying(browser.cookie()));
            assert_eq!(found, Err(SignInRefusal::NoSession), "{kind}");
        }
    }
    let ports = Ports::seeded(1);
    let here = started(&ports, &Sessions::new(), &HeaderMap::new(), "account-7");
    let between = Between::signing_out(&ports, "session", here.session());
    let kept = run(Sessions::new().rotate(&between, &ports.random, &ports.clock, here.session()));
    assert_eq!(kept.unwrap_err(), SignInRefusal::NoSession);
}

/// The browser loads another page of the session while the others are ended.
#[test]
fn a_request_of_a_session_as_the_others_are_ended_does_not_sign_it_out() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let here = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    ended_all(&ports, &sessions, "account-7").unwrap();
    let browser = carrying(here.cookie());
    let found = loaded(&ports, &sessions, &browser);
    assert_eq!(found, Err(SignInRefusal::NoSession));
    let kept = run(ports.kv.get(&here.session().key)).unwrap();
    assert!(kept.is_some(), "its record says that nobody signed out");
}

#[test]
fn a_store_that_takes_no_session_away_ends_every_one_or_begins_none() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let here = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let browser = carrying(here.cookie());
    let unavailable = SignInRefusal::Store {
        failed: FailedKind::Unavailable,
    };
    // Another request writes the session each time it is read.
    let racing = Racing(&ports.kv);
    let ada = proven(&ports, &sessions, "account-7");
    let begun = run(sessions.start(&racing, &ports.random, &ports.clock, &browser, &ada));
    assert_eq!(begun.unwrap_err(), unavailable);
    assert!(loaded(&ports, &sessions, &browser).unwrap().is_some());
    let failing = Failing::after(&ports.kv, "session", 0);
    let kept = run(sessions.end_others(&failing, &ports.random, &ports.clock, here.session()));
    assert_eq!(kept.unwrap_err(), unavailable);
    let found = loaded(&ports, &sessions, &browser);
    assert_eq!(found, Err(SignInRefusal::NoSession));
}

#[test]
fn a_session_stands_until_its_subject_s_are_ended_or_it_is_begun_again() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let first = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let next = run(sessions.rotate(&ports.kv, &ports.random, &ports.clock, first.session()));
    let next = next.unwrap();
    let stands = |begun: &Started| run(sessions.stands(&ports.kv, begun.session()));
    assert_eq!(stands(&first), Err(SignInRefusal::NoSession));
    assert_eq!(stands(&next), Ok(()));
    ended_all(&ports, &sessions, "account-8").unwrap();
    assert_eq!(stands(&next), Ok(()));
    ended_all(&ports, &sessions, "account-7").unwrap();
    // Its record is there still, as nobody presented its cookie.
    assert_eq!(stands(&next), Err(SignInRefusal::NoSession));
}

#[test]
fn nobody_is_told_they_signed_out_of_a_session_that_stands() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let begun = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let unavailable = SignInRefusal::Store {
        failed: FailedKind::Unavailable,
    };
    let racing = Racing(&ports.kv);
    let kept = run(sessions.end(&racing, begun.session()));
    assert_eq!(kept.err(), Some(unavailable));
    let found = loaded(&ports, &sessions, &carrying(begun.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(begun.session()));
}

#[test]
fn whoever_ends_the_others_stays_signed_in_under_a_new_id() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let none = HeaderMap::new();
    let laptop = started(&ports, &sessions, &none, "account-7");
    let phone = started(&ports, &sessions, &none, "account-7");
    let other = started(&ports, &sessions, &none, "account-8");
    ports.later(3600);
    let here = loaded(&ports, &sessions, &carrying(laptop.cookie()))
        .unwrap()
        .unwrap();
    let there = loaded(&ports, &sessions, &carrying(phone.cookie()))
        .unwrap()
        .unwrap();
    let kept = run(sessions.end_others(&ports.kv, &ports.random, &ports.clock, &here)).unwrap();
    for ended in [&laptop, &phone] {
        assert_eq!(
            loaded(&ports, &sessions, &carrying(ended.cookie())),
            Err(SignInRefusal::NoSession)
        );
    }
    let found = loaded(&ports, &sessions, &carrying(kept.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(kept.session()));
    assert_eq!(kept.session().subject(), "account-7");
    assert_ne!(kept.session().csrf(), here.csrf());
    assert_ne!(
        kept.cookie().value().expose(),
        laptop.cookie().value().expose()
    );
    // Its sign-in's time is kept, as a rotation keeps it.
    assert_eq!(kept.session().created(), NOW);
    assert_eq!(kept.cookie().max_age_seconds(), Some(86400 - 3600));
    assert_eq!(
        run(sessions.ended(&ports.kv, "account-7")),
        Ok(Some(NOW + 3600))
    );
    // Another account's session stands as it was begun, and is seen now.
    let found = loaded(&ports, &sessions, &carrying(other.cookie()))
        .unwrap()
        .unwrap();
    assert_eq!(
        (found.subject(), found.csrf(), found.created(), found.seen()),
        ("account-8", other.session().csrf(), NOW, NOW + 3600)
    );
    // A session that was ended meanwhile ends nothing and is not kept.
    let stale = run(sessions.end_others(&ports.kv, &ports.random, &ports.clock, &there));
    assert_eq!(stale.unwrap_err(), SignInRefusal::NoSession);
    let found = loaded(&ports, &sessions, &carrying(kept.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(kept.session()));
    assert_eq!(
        epoch_kept(&ports, "account-7"),
        Some(format!(r#"{{"epoch":1,"ended":{}}}"#, NOW + 3600))
    );
}

#[test]
fn where_the_kept_session_cannot_be_begun_every_one_is_ended() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let begun = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let here = loaded(&ports, &sessions, &carrying(begun.cookie()))
        .unwrap()
        .unwrap();
    let dry = FakeRandom::of(Vec::new());
    let unkept = run(sessions.end_others(&ports.kv, &dry, &ports.clock, &here));
    assert_eq!(unkept.unwrap_err(), SignInRefusal::Unrandom);
    assert_eq!(
        loaded(&ports, &sessions, &carrying(begun.cookie())),
        Err(SignInRefusal::NoSession)
    );
    // The epoch, and the session's record as it was, for the sweep.
    assert_eq!(run(ports.kv.list(&[])).unwrap().len(), 2);
}

#[test]
fn the_second_sessions_were_ended_at_never_moves_back() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    ports.later(10);
    ended_all(&ports, &sessions, "account-7").unwrap();
    let slow = StoppedClock::at(Timestamp::from_second(NOW - 100).unwrap());
    run(sessions.end_all(&ports.kv, &slow, "account-7")).unwrap();
    assert_eq!(
        epoch_kept(&ports, "account-7"),
        Some(format!(r#"{{"epoch":2,"ended":{}}}"#, NOW + 10))
    );
    ports.later(1);
    ended_all(&ports, &sessions, "account-7").unwrap();
    assert_eq!(
        run(sessions.ended(&ports.kv, "account-7")),
        Ok(Some(NOW + 11))
    );
}

#[test]
fn an_epoch_that_is_none_admits_nobody_and_is_the_setting_s_fault() {
    let unread = SignInRefusal::Setting {
        what: "epoch of a subject's sessions",
    };
    for garbled in [
        b"{\"epoch\":1}".to_vec(),
        b"{\"ended\":1}".to_vec(),
        b"{\"epoch\":\"1\",\"ended\":1}".to_vec(),
        b"1".to_vec(),
        vec![0xff],
    ] {
        let ports = Ports::seeded(1);
        let sessions = Sessions::new();
        let none = HeaderMap::new();
        let begun = started(&ports, &sessions, &none, "account-7");
        run(ports.kv.set_if(&epoch_key("account-7"), garbled, None)).unwrap();
        assert_eq!(
            loaded(&ports, &sessions, &carrying(begun.cookie())),
            Err(unread.clone())
        );
        let again = run(sessions.proving(&ports.kv, "account-7"));
        assert_eq!(again.unwrap_err(), unread);
        assert_eq!(
            ended_all(&ports, &sessions, "account-7"),
            Err(unread.clone())
        );
        assert_eq!(
            run(sessions.ended(&ports.kv, "account-7")),
            Err(unread.clone())
        );
    }
    // A number that can be moved on no further is none either.
    let ports = Ports::seeded(1);
    let last = format!(r#"{{"epoch":{},"ended":{NOW}}}"#, i64::MAX).into_bytes();
    run(ports.kv.set_if(&epoch_key("account-7"), last.clone(), None)).unwrap();
    assert_eq!(
        ended_all(&ports, &Sessions::new(), "account-7"),
        Err(unread)
    );
    assert_eq!(
        epoch_kept(&ports, "account-7").map(String::into_bytes),
        Some(last)
    );
}

/// A store beside which another request writes whatever is read, the
/// first `left` times it is read.
struct Contended<'k> {
    kv: &'k FakeKv,
    left: AtomicUsize,
}

impl Current for Contended<'_> {}

impl Kv for Contended<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let read = self.kv.get(key).await?;
        let spend = |left: usize| left.checked_sub(1);
        let order = Ordering::SeqCst;
        if let Some(stamped) = &read
            && self.left.try_update(order, order, spend).is_ok()
        {
            let stamp = Some(stamped.versionstamp.clone());
            self.kv.set_if(key, stamped.value.clone(), stamp).await?;
        }
        Ok(read)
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

#[test]
fn an_epoch_another_request_moved_is_read_again_and_moved_on() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    ended_all(&ports, &sessions, "account-7").unwrap();
    let contended = |left| Contended {
        kv: &ports.kv,
        left: AtomicUsize::new(left),
    };
    // Lost seven times, it is written the eighth.
    let won = run(sessions.end_all(&contended(7), &ports.clock, "account-7"));
    assert_eq!(won, Ok(()));
    assert_eq!(
        epoch_kept(&ports, "account-7"),
        Some(format!(r#"{{"epoch":2,"ended":{NOW}}}"#))
    );
    // Lost every time, the store is what did not answer, and nothing moved.
    let lost = run(sessions.end_all(&contended(8), &ports.clock, "account-7"));
    assert_eq!(
        lost,
        Err(SignInRefusal::Store {
            failed: lunarlight_store::FailedKind::Unavailable
        })
    );
    assert_eq!(
        epoch_kept(&ports, "account-7"),
        Some(format!(r#"{{"epoch":2,"ended":{NOW}}}"#))
    );
}

#[test]
fn a_store_that_does_not_answer_ends_no_session() {
    let unavailable = SignInRefusal::Store {
        failed: lunarlight_store::FailedKind::Unavailable,
    };
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let begun = started(&ports, &sessions, &HeaderMap::new(), "account-7");
    let here = loaded(&ports, &sessions, &carrying(begun.cookie()))
        .unwrap()
        .unwrap();
    ports.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(
        ended_all(&ports, &sessions, "account-7"),
        Err(unavailable.clone())
    );
    ports.kv.fail_next(StoreError::unavailable("down"));
    let others = run(sessions.end_others(&ports.kv, &ports.random, &ports.clock, &here));
    assert_eq!(others.unwrap_err(), unavailable.clone());
    ports.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(
        run(sessions.ended(&ports.kv, "account-7")),
        Err(unavailable)
    );
    assert_eq!(epoch_kept(&ports, "account-7"), None);
    let found = loaded(&ports, &sessions, &carrying(begun.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(begun.session()));
}

#[test]
fn the_epochs_are_kept_where_the_sessions_are() {
    let ports = Ports::seeded(1);
    let notes = Sessions::new().prefix("notes");
    let none = HeaderMap::new();
    let begun = started(&ports, &notes, &none, "account-7");
    let elsewhere = started(&ports, &Sessions::new(), &none, "account-7");
    ended_all(&ports, &notes, "account-7").unwrap();
    let kept = run(ports.kv.list(&["notes".to_owned()])).unwrap();
    let kinds: Vec<&str> = kept.iter().map(|pair| pair.key[1].as_str()).collect();
    assert_eq!(kinds.len(), 2);
    assert!(kinds.contains(&"session-epoch") && kinds.contains(&"session"));
    assert_eq!(
        loaded(&ports, &notes, &carrying(begun.cookie())),
        Err(SignInRefusal::NoSession)
    );
    // The same subject of another prefix is another's.
    let found = loaded(&ports, &Sessions::new(), &carrying(elsewhere.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(elsewhere.session()));
}

/// A bearer token made for `subject` at the clock's time, lasting an hour,
/// as a request that carried it was admitted with.
fn bearer(ports: &Ports, subject: Option<&str>) -> Bearer {
    let crypto = RustCrypto::new(FakeRandom::seeded(9));
    let signing = Signing::hmac("api-1", key()).unwrap();
    let mint = Mint::new("api", Duration::from_hours(1));
    let mint = match subject {
        Some(subject) => mint.subject(subject),
        None => mint,
    };
    let minted = run(signing.mint(&crypto, &ports.random, &ports.clock, &mint)).unwrap();
    let authorization = format!("Bearer {}", minted.token().expose());
    let carried = headers(&[("authorization", authorization.as_str())]);
    let bearers = Bearers::new(Keys::new().hmac("api-1", key()).unwrap(), "api");
    run(bearers.check(&crypto, &ports.clock, &carried)).unwrap()
}

#[test]
fn a_bearer_token_of_before_its_subject_s_sessions_were_ended_is_ended() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let still = |bearer: &Bearer| run(sessions.still(&ports.kv, bearer));
    let before = bearer(&ports, Some("account-7"));
    let other = bearer(&ports, Some("account-8"));
    let nobody = bearer(&ports, None);
    assert_eq!(still(&before), Ok(()), "no session was ever ended");
    // Ended in the second it was issued in, it is of before the ending.
    ended_all(&ports, &sessions, "account-7").unwrap();
    assert_eq!(still(&before), Err(SignInRefusal::BearerEnded));
    assert_eq!(still(&other), Ok(()));
    assert_eq!(still(&nobody), Ok(()));
    ports.later(1);
    let after = bearer(&ports, Some("account-7"));
    assert_eq!(still(&after), Ok(()));
    assert_eq!(still(&before), Err(SignInRefusal::BearerEnded));
    ports.later(5);
    ended_all(&ports, &sessions, "account-7").unwrap();
    assert_eq!(still(&after), Err(SignInRefusal::BearerEnded));
}

#[test]
fn a_bearer_token_is_held_to_the_store_where_it_names_a_subject() {
    let ports = Ports::seeded(1);
    let sessions = Sessions::new();
    let named = bearer(&ports, Some("account-7"));
    let nobody = bearer(&ports, None);
    ports.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(
        run(sessions.still(&ports.kv, &named)),
        Err(SignInRefusal::Store {
            failed: lunarlight_store::FailedKind::Unavailable
        })
    );
    // A token of nobody's asks the store nothing: its next answer is
    // still the one that fails.
    ports.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(run(sessions.still(&ports.kv, &nobody)), Ok(()));
    assert!(run(ports.kv.get(&epoch_key("account-7"))).is_err());
}
