use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_store::{FailedKind, StoreError};
use lunarlight_testkit::{FakeRandom, KvCall};

use super::*;
use crate::account::Unkept;
use crate::sealed::CookieKeys;
use crate::session::IrrevocableSessions;
use crate::testing::{
    NOW, Ports, Reached, Recorded, begun, counted_kv, crowded_kv, headers, keys, kinds, run,
    session, shared,
};

/// The account most tests make keys for.
const ADA: &str = "account-7";

/// A day, which most keys here last.
const DAY: Duration = Duration::from_hours(24);

/// An application's access keys.
fn access_keys() -> AccessKeys {
    AccessKeys::new("acme", Sessions::new()).unwrap()
}

/// Ada, who may read and write notes.
fn ada() -> Maker {
    Maker::signed_in(&session(ADA), ["notes:read", "notes:write"])
}

/// Bo, who may read notes.
fn bo() -> Maker {
    Maker::signed_in(&session("account-8"), ["notes:read"])
}

/// A key that reads notes for a day.
fn reading() -> NewKey {
    NewKey::new("the nightly build", DAY).scope("notes:read")
}

fn made(
    keys: &AccessKeys,
    held: &Ports,
    maker: &Maker,
    asked: &NewKey,
) -> Result<MadeKey, SignInRefusal> {
    telling(
        keys,
        held,
        &Reached(Ok(None)),
        &Recorded::new(),
        (maker, asked),
    )
}

/// What asking for a key as `asked` says is answered, its maker reached by
/// `contacts` and told through `told`.
fn telling(
    keys: &AccessKeys,
    held: &Ports,
    contacts: &Reached,
    told: &Recorded,
    (maker, asked): (&Maker, &NewKey),
) -> Result<MadeKey, SignInRefusal> {
    let ports = KeyPorts {
        contacts,
        outbox: told,
        kv: &*held.kv,
        random: &held.random,
        clock: &held.clock,
    };
    assert_eq!(format!("{ports:?}"), "KeyPorts { .. }");
    run(keys.make(&ports, maker, asked))
}

/// What a request that carries `authorization` is answered.
fn carried(
    keys: &AccessKeys,
    held: &Ports,
    authorization: &str,
) -> Result<AccessKey, SignInRefusal> {
    let headers = headers(&[("authorization", authorization)]);
    run(keys.check(&*held.kv, &held.clock, &headers))
}

/// What a request that carries the key `text` is answered.
fn checked(keys: &AccessKeys, held: &Ports, text: &str) -> Result<AccessKey, SignInRefusal> {
    carried(keys, held, &format!("Bearer {text}"))
}

fn listed(keys: &AccessKeys, held: &Ports, subject: &str) -> Vec<AccessKey> {
    let listed = run(keys.list(&*held.kv, &held.clock, subject)).unwrap();
    listed.into_iter().map(|listed| listed.key).collect()
}

/// Why each key of [`ADA`]'s is not taken, the oldest first.
fn faults(keys: &AccessKeys, held: &Ports) -> Vec<Option<KeyFault>> {
    let listed = run(keys.list(&*held.kv, &held.clock, ADA)).unwrap();
    let agree = listed
        .iter()
        .all(|key| key.stands() == key.fault().is_none());
    assert!(agree, "{listed:?}");
    listed.iter().map(ListedKey::fault).collect()
}

/// The refusal of a key for `reason`.
fn fault(reason: KeyFault) -> SignInRefusal {
    SignInRefusal::AccessKey { reason }
}

#[test]
fn a_key_is_shown_once_and_kept_as_its_hash() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let made = made(&access, &held, &ada(), &reading()).unwrap();
    let text = made.secret().expose();
    let digits = text.strip_prefix("acme_").unwrap();
    assert_eq!(digits.len(), KEY_DIGITS + KEY_CHECK_DIGITS);
    // Its check is anybody's to work out, as a scanner of secrets does.
    let (checked_text, check) = text.split_at(text.len() - KEY_CHECK_DIGITS);
    assert!(Hash::of(checked_text).hex().starts_with(check));
    let entry = made.entry();
    assert_eq!(entry.id(), Hash::of(text).hex());
    assert_eq!((entry.subject(), entry.name()), (ADA, "the nightly build"));
    assert_eq!(entry.scopes(), ["notes:read"]);
    assert_eq!((entry.created(), entry.expires()), (NOW, NOW + 86_400));
    assert_eq!(entry.used(), None);
    let mut places: Vec<String> = Vec::new();
    for pair in run(held.kv.list(&[])).unwrap() {
        let kept = String::from_utf8(pair.value).unwrap();
        assert!(!kept.contains(digits), "{:?}", pair.key);
        assert!(!pair.key.iter().any(|part| part.contains(digits)));
        places.push(pair.key[1].clone());
    }
    places.sort();
    assert_eq!(places, ["access-key", "access-key-of"]);
    assert!(!format!("{made:?}").contains(digits));
    // And it is what the scanner's expression says it is.
    assert_eq!(access.pattern(), r"\bacme_[0-9a-f]{48}\b");
    assert!(digits.bytes().all(|byte| byte.is_ascii_hexdigit()));
}

#[test]
fn a_request_that_carries_a_key_is_from_whoever_made_it() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let made = made(&access, &held, &ada(), &reading()).unwrap();
    let key = checked(&access, &held, made.secret().expose()).unwrap();
    assert_eq!((key.id(), key.subject()), (made.entry().id(), ADA));
    assert_eq!(key.granted(&["notes:read"]), Ok(()));
    let needs: &'static [&'static str] = &["notes:read", "notes:write"];
    assert_eq!(key.granted(needs), Err(SignInRefusal::Scope { needs }));
}

#[test]
fn a_request_with_no_key_is_asked_for_one() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let none = run(access.check(&*held.kv, &held.clock, &HeaderMap::new()));
    assert_eq!(none, Err(SignInRefusal::NoBearer { needs: &[] }));
    let basic = carried(&access, &held, "Basic YWxhZGRpbjpvcGVuc2VzYW1l");
    assert_eq!(basic, Err(SignInRefusal::NoBearer { needs: &[] }));
    let empty = carried(&access, &held, "Bearer");
    assert_eq!(empty, Err(SignInRefusal::Unread));
}

#[test]
fn a_key_mistyped_is_told_without_the_store() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let made = made(&access, &held, &ada(), &reading()).unwrap();
    let text = made.secret().expose().clone();
    let swapped = |at: usize| {
        let other = if &text[at..=at] == "0" { "1" } else { "0" };
        [&text[..at], other, &text[at + 1..]].concat()
    };
    let counted = counted_kv(&held.kv);
    for wrong in [
        swapped(5),
        swapped(44),
        swapped(45),
        swapped(52),
        text[..52].to_owned(),
        format!("{text}0"),
        text.replacen("acme", "acmf", 1),
        text.replacen("acme_", "acme", 1),
        text.replacen("acme_", "", 1),
        text.to_uppercase(),
        "acme_".to_owned(),
        "a-token-of-another-kind".to_owned(),
    ] {
        let headers = headers(&[("authorization", format!("Bearer {wrong}").as_str())]);
        let refused = run(access.check(&counted, &held.clock, &headers));
        assert_eq!(refused, Err(fault(KeyFault::Mistyped)));
    }
    assert!(counted.calls().is_empty());
}

#[test]
fn a_key_never_made_here_is_unknown() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let elsewhere = Ports::seeded(2);
    let theirs = made(&access, &elsewhere, &ada(), &reading()).unwrap();
    let text = theirs.secret().expose();
    let unknown = Err(fault(KeyFault::Unknown));
    assert_eq!(checked(&access, &held, text), unknown);
    // A record that is none of a key is none.
    let place = access.keys.of_hash(&Hash::of(text));
    run(kept::put_over(&*held.kv, &place, r#"{"subject":"a"}"#)).unwrap();
    assert_eq!(checked(&access, &held, text), unknown);
}

#[test]
fn a_key_ends_as_its_time_is_up() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let made = made(&access, &held, &ada(), &reading()).unwrap();
    held.later(86_399);
    assert!(checked(&access, &held, made.secret().expose()).is_ok());
    held.later(1);
    let ended = checked(&access, &held, made.secret().expose());
    assert_eq!(ended, Err(fault(KeyFault::Expired)));
    // Its holder sees it still, and that its time is up.
    assert_eq!(faults(&access, &held), [Some(KeyFault::Expired)]);
}

#[test]
fn a_key_ends_with_its_holder_s_sessions_unless_the_application_says() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let old = made(&access, &held, &ada(), &reading()).unwrap();
    run(Sessions::new().end_all(&*held.kv, &held.clock, ADA)).unwrap();
    // One of a session begun since stands, though the second is the same.
    let again = Maker::signed_in(&begun(&held, ADA), ["notes:read"]);
    let new = made(&access, &held, &again, &reading()).unwrap();
    // One made late, in a session found before they were ended or by a key
    // that was, is ended as what made it is.
    held.later(1);
    let late = made(&access, &held, &ada(), &reading()).unwrap();
    let shorter = NewKey::new("a step", Duration::from_hours(1));
    let by_key = made(&access, &held, &Maker::from(old.entry()), &shorter).unwrap();
    for ended in [&old, &late, &by_key] {
        let refused = checked(&access, &held, ended.secret().expose());
        assert_eq!(refused, Err(fault(KeyFault::Ended)));
    }
    assert!(checked(&access, &held, new.secret().expose()).is_ok());
    let outliving = access.outliving_resets();
    assert!(checked(&outliving, &held, old.secret().expose()).is_ok());
}

#[test]
fn a_use_is_written_at_most_once_an_hour() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let made = made(&access, &held, &ada(), &reading()).unwrap();
    let used = || listed(&access, &held, ADA)[0].used();
    let ask = || {
        let counted = counted_kv(&held.kv);
        let bearer = format!("Bearer {}", made.secret().expose());
        let headers = headers(&[("authorization", bearer.as_str())]);
        let key = run(access.check(&counted, &held.clock, &headers)).unwrap();
        let wrote = counted
            .calls()
            .iter()
            .any(|(call, _)| *call == KvCall::SetIf);
        (key.used(), wrote)
    };
    assert_eq!(ask(), (Some(NOW), true));
    assert_eq!(used(), Some(NOW));
    held.later(3599);
    assert_eq!(ask(), (Some(NOW), false));
    held.later(1);
    assert_eq!(ask(), (Some(NOW + 3600), true));
    assert_eq!(used(), Some(NOW + 3600));
    // The rest of it is as it was.
    let entry = listed(&access, &held, ADA).remove(0);
    assert_eq!(entry.scopes(), made.entry().scopes());
    assert_eq!(entry.expires(), made.entry().expires());
}

#[test]
fn a_use_another_request_wrote_first_is_let_be() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let made = made(&access, &held, &ada(), &reading()).unwrap();
    let crowded = crowded_kv(&held.kv, "access-key", 1);
    let bearer = format!("Bearer {}", made.secret().expose());
    let headers = headers(&[("authorization", bearer.as_str())]);
    assert!(run(access.check(&crowded, &held.clock, &headers)).is_ok());
    let all = run(access.list(&crowded, &held.clock, ADA)).unwrap();
    assert_eq!(all[0].key.used(), None);
}

#[test]
fn a_person_lists_their_keys_and_revokes_one() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let first = made(&access, &held, &ada(), &reading()).unwrap();
    held.later(1);
    let second = made(&access, &held, &ada(), &NewKey::new("no scope", DAY)).unwrap();
    let bos = made(&access, &held, &bo(), &reading()).unwrap();
    let both = [first.entry().clone(), second.entry().clone()];
    assert_eq!(listed(&access, &held, ADA), both);
    assert_eq!(listed(&access, &held, "account-9"), Vec::<AccessKey>::new());
    run(access.revoke(&*held.kv, ADA, first.entry().id())).unwrap();
    assert_eq!(listed(&access, &held, ADA), both[1..]);
    let revoked = checked(&access, &held, first.secret().expose());
    assert_eq!(revoked, Err(fault(KeyFault::Unknown)));
    assert!(checked(&access, &held, second.secret().expose()).is_ok());
    assert!(checked(&access, &held, bos.secret().expose()).is_ok());
    assert_eq!(keys(&held, &["auth", "access-key-of"]).len(), 2);
}

#[test]
fn keys_are_listed_as_they_were_made_and_those_of_one_second_by_their_ids() {
    let held = Ports::seeded(1);
    let access = access_keys();
    for _ in 0..5 {
        made(&access, &held, &ada(), &reading()).unwrap();
    }
    for _ in 0..5 {
        held.later(1);
        made(&access, &held, &ada(), &reading()).unwrap();
    }
    let order: Vec<(i64, String)> = listed(&access, &held, ADA)
        .iter()
        .map(|key| (key.created(), key.id().to_owned()))
        .collect();
    assert_eq!(order.len(), 10);
    assert!(order.is_sorted(), "{order:?}");
}

#[test]
fn a_key_of_somebody_else_s_is_refused_as_one_that_is_not_there() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let adas = made(&access, &held, &ada(), &reading()).unwrap();
    let revoking = |id: &str| {
        let counted = counted_kv(&held.kv);
        let answered = run(access.revoke(&counted, "account-8", id));
        (answered, kinds(&counted))
    };
    let missing = Err(SignInRefusal::NotFound { hidden: None });
    let theirs = revoking(adas.entry().id());
    assert_eq!(
        theirs,
        (
            missing.clone(),
            vec![(KvCall::Get, "access-key".to_owned())]
        )
    );
    assert_eq!(theirs, revoking(&"0".repeat(64)));
    for id in ["", "no-id", &adas.entry().id().to_uppercase()] {
        assert_eq!(revoking(id).0, missing, "{id}");
    }
    assert!(checked(&access, &held, adas.secret().expose()).is_ok());
}

#[test]
fn a_key_that_could_not_be_revoked_is_not_said_to_be() {
    for (busy, holds) in [(2, true), (3, false)] {
        let held = Ports::seeded(1);
        let access = access_keys();
        let made = made(&access, &held, &ada(), &reading()).unwrap();
        // The first read says whose it is, and those after it take it away.
        let crowded = crowded_kv(&held.kv, "access-key", busy + 1);
        let answered = run(access.revoke(&crowded, ADA, made.entry().id()));
        let refused = (!holds).then_some(SignInRefusal::Store {
            failed: FailedKind::Unavailable,
        });
        assert_eq!(answered.err(), refused, "{busy}");
        let taken = checked(&access, &held, made.secret().expose());
        assert_eq!(taken.is_err(), holds, "{busy}");
    }
}

#[test]
fn what_is_listed_and_kept_no_more_is_cleared_from_the_list() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let made = made(&access, &held, &ada(), &reading()).unwrap();
    let hash = Hash::of(made.secret().expose());
    run(kept::remove(&*held.kv, &access.keys.of_hash(&hash))).unwrap();
    // Something else kept there is no key, and is let be.
    let mut odd = access.owned.of_token(ADA);
    odd.push("odd".to_owned());
    run(kept::put_over(&*held.kv, &odd, "")).unwrap();
    assert_eq!(listed(&access, &held, ADA), Vec::<AccessKey>::new());
    assert_eq!(keys(&held, &["auth", "access-key-of"]), [odd]);
}

#[test]
fn a_key_has_no_scope_its_maker_does_not_have() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let refused = |maker: &Maker, scope: &str| {
        let asked = reading().scope(scope);
        made(&access, &held, maker, &asked).unwrap_err()
    };
    let unmade = |reason| SignInRefusal::Unmade { reason };
    assert_eq!(refused(&ada(), "notes:delete"), unmade(Unmade::Beyond));
    assert_eq!(refused(&ada(), "notes write"), unmade(Unmade::Scope));
    assert_eq!(refused(&ada(), ""), unmade(Unmade::Scope));
    // A key makes one of its own scopes and no more, whatever its holder
    // has.
    let first = made(&access, &held, &ada(), &reading()).unwrap();
    let by_key = Maker::from(first.entry());
    assert_eq!(refused(&by_key, "notes:write"), unmade(Unmade::Beyond));
    let second = made(&access, &held, &by_key, &reading()).unwrap();
    assert_eq!(second.entry().subject(), ADA);
    // Nor does it outlive itself by the keys it makes.
    held.later(1);
    let longer = made(&access, &held, &by_key, &reading()).unwrap_err();
    assert_eq!(longer, unmade(Unmade::Lasts));
    // A scope asked for twice is one.
    let twice = reading().scope("notes:write").scope("notes:read");
    let third = made(&access, &held, &ada(), &twice).unwrap();
    assert_eq!(third.entry().scopes(), ["notes:read", "notes:write"]);
    assert_eq!(listed(&access, &held, ADA).len(), 3);
}

#[test]
fn a_key_is_made_within_its_bounds() {
    let held = Ports::seeded(1);
    let access = access_keys();
    let name = |text: &str| NewKey::new(text, DAY);
    let lasting = |lasts| NewKey::new("a key", lasts);
    let second = Duration::from_secs(1);
    let answers = [
        (name(""), Some(Unmade::Name)),
        (name("a\nb"), Some(Unmade::Name)),
        (name(&"é".repeat(50)), None),
        (name(&"a".repeat(101)), Some(Unmade::Name)),
        (lasting(second), None),
        (lasting(Duration::from_millis(999)), Some(Unmade::Lasts)),
        // A year and a day.
        (lasting(DAY * 366), None),
        (lasting(DAY * 366 + second), Some(Unmade::Lasts)),
    ];
    for (asked, reason) in answers {
        let refused = reason.map(|reason| SignInRefusal::Unmade { reason });
        assert_eq!(made(&access, &held, &ada(), &asked).err(), refused);
    }
    let short = access_keys().longest(DAY);
    assert!(made(&short, &held, &ada(), &lasting(DAY)).is_ok());
    let refused = made(&short, &held, &ada(), &lasting(DAY + second));
    let reason = Unmade::Lasts;
    assert_eq!(refused.unwrap_err(), SignInRefusal::Unmade { reason });
}

#[test]
fn a_key_is_made_in_no_session_its_cookie_alone_holds() {
    let held = Ports::seeded(1);
    let sealer = RustCrypto::new(FakeRandom::seeded(2));
    let sessions = IrrevocableSessions::new(CookieKeys::new(shared(1)).unwrap());
    let started = run(sessions.start(&sealer, &held.random, &held.clock, ADA, None)).unwrap();
    let maker = Maker::signed_in(started.session(), ["notes:read"]);
    // It would stand under a number the session was never begun under.
    let refused = made(&access_keys(), &held, &maker, &reading()).unwrap_err();
    assert_eq!(refused.kind(), "setting");
    assert_eq!(keys(&held, &["auth"]), Vec::<Vec<String>>::new());
}

#[test]
fn a_person_holds_so_many_keys_and_no_more() {
    let held = Ports::seeded(1);
    let access = access_keys().most(2);
    let first = made(&access, &held, &ada(), &reading()).unwrap();
    made(&access, &held, &ada(), &reading()).unwrap();
    let reason = Unmade::TooMany;
    let refused = made(&access, &held, &ada(), &reading()).unwrap_err();
    assert_eq!(refused, SignInRefusal::Unmade { reason });
    assert!(made(&access, &held, &bo(), &reading()).is_ok());
    run(access.revoke(&*held.kv, ADA, first.entry().id())).unwrap();
    assert!(made(&access, &held, &ada(), &reading()).is_ok());
}

#[test]
fn a_key_that_opens_nothing_is_listed_as_such_and_does_not_count() {
    let held = Ports::seeded(1);
    let access = access_keys().most(2);
    let short = NewKey::new("a step", Duration::from_secs(1));
    let expired = made(&access, &held, &ada(), &short).unwrap();
    held.later(1);
    let ended = made(&access, &held, &ada(), &reading()).unwrap();
    assert_eq!(faults(&access, &held), [Some(KeyFault::Expired), None]);
    // One stands, so one more is made, and the list keeps to its length: the
    // oldest that opens nothing goes.
    held.later(1);
    let kept = made(&access, &held, &ada(), &reading()).unwrap();
    let both = [ended.entry().clone(), kept.entry().clone()];
    assert_eq!(listed(&access, &held, ADA), both);
    let gone = checked(&access, &held, expired.secret().expose());
    assert_eq!(gone, Err(fault(KeyFault::Unknown)));
    let reason = Unmade::TooMany;
    let refused = made(&access, &held, &ada(), &reading()).unwrap_err();
    assert_eq!(refused, SignInRefusal::Unmade { reason });
    // A reset ends both, and says so.
    run(Sessions::new().end_all(&*held.kv, &held.clock, ADA)).unwrap();
    assert_eq!(faults(&access, &held), [Some(KeyFault::Ended); 2]);
    let outliving = access.clone().outliving_resets();
    assert_eq!(faults(&outliving, &held), [None, None]);
    let again = Maker::signed_in(&begun(&held, ADA), ["notes:read"]);
    held.later(1);
    made(&access, &held, &again, &reading()).unwrap();
    assert_eq!(faults(&access, &held), [Some(KeyFault::Ended), None]);
    assert_eq!(listed(&access, &held, ADA)[0], both[1]);
}

#[test]
fn a_mark_is_one_a_scanner_can_look_for() {
    for mark in ["ab", "a1", "abcdefghijklmnop"] {
        assert!(AccessKeys::new(mark, Sessions::new()).is_ok(), "{mark}");
    }
    for mark in ["", "a", "abcdefghijklmnopq", "1a", "Ab", "aB", "a_b", "a.b"] {
        let refused = AccessKeys::new(mark, Sessions::new()).unwrap_err();
        let what = "access keys' mark";
        assert_eq!(refused, SignInRefusal::Setting { what }, "{mark}");
    }
}

#[test]
fn no_key_is_made_from_nothing() {
    let access = access_keys();
    let dry = Ports {
        random: FakeRandom::of(vec![1; 19]),
        ..Ports::seeded(1)
    };
    let refused = made(&access, &dry, &ada(), &reading()).unwrap_err();
    assert_eq!(refused, SignInRefusal::Unrandom);
    assert_eq!(keys(&dry, &[]), Vec::<Vec<String>>::new());
}

#[test]
fn a_store_that_does_not_answer_admits_no_key() {
    let held = Ports::seeded(1);
    let access = access_keys().prefix("notes");
    let made = made(&access, &held, &ada(), &reading()).unwrap();
    assert_eq!(keys(&held, &["notes"]).len(), 2);
    let down = SignInRefusal::Store {
        failed: FailedKind::Unavailable,
    };
    held.kv.fail_next(StoreError::unavailable("down"));
    let refused = checked(&access, &held, made.secret().expose());
    assert_eq!(refused, Err(down.clone()));
    held.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(run(access.list(&*held.kv, &held.clock, ADA)), Err(down));
}

#[test]
fn each_reason_has_a_name_of_its_own() {
    let faults = [
        KeyFault::Mistyped,
        KeyFault::Unknown,
        KeyFault::Expired,
        KeyFault::Ended,
    ];
    assert_eq!(
        faults.map(KeyFault::name),
        ["mistyped", "unknown", "expired", "ended"]
    );
    let reasons = [
        Unmade::Name,
        Unmade::Lasts,
        Unmade::Scope,
        Unmade::Beyond,
        Unmade::TooMany,
    ];
    assert_eq!(
        reasons.map(Unmade::name),
        ["name", "lasts", "scope", "beyond", "too_many"]
    );
}

#[test]
fn a_person_is_told_of_a_key_made_for_them_by_the_name_it_has() {
    let held = Ports::seeded(1);
    let (access, told) = (access_keys(), Recorded::new());
    let asked = (&ada(), &reading());
    let ada_at = Reached(Ok(Some("ada@example.test")));
    telling(&access, &held, &ada_at, &told, asked).unwrap();
    let notice = Notice::AccessKey {
        to: "ada@example.test".into(),
        name: "the nightly build".to_owned(),
    };
    assert_eq!(told.sent(), [notice]);
    // Where the person cannot be looked up no key is made, and one that is
    // refused is no news.
    let before = keys(&held, &[]);
    let unanswered = telling(&access, &held, &Reached(Err(Unkept)), &told, asked);
    assert_eq!(unanswered.unwrap_err(), SignInRefusal::Accounts);
    let beyond = reading().scope("notes:delete");
    assert!(telling(&access, &held, &ada_at, &told, (&ada(), &beyond)).is_err());
    assert_eq!(keys(&held, &[]), before);
    assert_eq!(told.sent().len(), 1);
}

#[test]
fn a_person_makes_a_key_soon_after_they_signed_in_and_a_key_whenever() {
    let held = Ports::seeded(1);
    let access = access_keys();
    held.later(599);
    let first = made(&access, &held, &ada(), &reading()).unwrap();
    held.later(1);
    let before = keys(&held, &[]);
    let late = made(&access, &held, &ada(), &reading()).unwrap_err();
    assert_eq!(late, SignInRefusal::NotFresh);
    assert_eq!(keys(&held, &[]), before);
    let longer = access_keys().fresh(Duration::from_secs(601));
    assert!(made(&longer, &held, &ada(), &reading()).is_ok());
    // A key was made by somebody who had just signed in.
    let shorter = NewKey::new("a step", Duration::from_hours(1));
    let by_key = Maker::from(first.entry());
    assert!(made(&access, &held, &by_key, &shorter).is_ok());
}
