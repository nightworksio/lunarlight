use std::future::{Future, ready};
use std::sync::Arc;

use jiff::Timestamp;
use lunarlight_crypto::{Algorithm, CryptoError, PrivateKey, PublicKey, SigningKey, VerifyingKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_store::{FailedKind, StoreError};
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered as polled};
use lunarlight_token::Hash;

use super::*;
use crate::account::Unkept;
use crate::testing::{Counting, Failing, NOW, Ports, Recorded, carrying, key, keys, loaded, run};

mod opening;

/// The address that signs somebody in.
const ADA: &str = "ada@example.test";

/// An address nobody signs in by.
const EVE: &str = "eve@example.test";

/// The subject [`ADA`] signs in as.
const ACCOUNT: &str = "account-7";

/// The application's route that opens a link.
const ROUTE: &str = "https://notes.example/sign-in/link";

/// Clients as a host names them, each by its place.
const CLIENTS: [&str; 6] = [
    "192.0.2.0",
    "192.0.2.1",
    "192.0.2.2",
    "192.0.2.3",
    "192.0.2.4",
    "192.0.2.5",
];

/// Who signs in by an address, as the application says: each address of
/// the list as the subject beside it, unless it does not answer.
struct Listed {
    known: Vec<(&'static str, String)>,
    down: bool,
}

impl Addresses for Listed {
    fn subject(
        &self,
        address: &str,
    ) -> impl Future<Output = Result<Option<String>, Unkept>> + Send {
        let known = self.known.iter().find(|(known, _)| *known == address);
        let found = known.map(|(_, subject)| subject.clone());
        ready(if self.down { Err(Unkept) } else { Ok(found) })
    }
}

/// [`ADA`] signing in as `subject`, and nobody else.
fn listing(subject: &str) -> Listed {
    Listed {
        known: vec![(ADA, subject.to_owned())],
        down: false,
    }
}

/// [`ADA`] signing in as [`ACCOUNT`], and nobody else.
fn listed() -> Listed {
    listing(ACCOUNT)
}

/// What signs and checks nothing, as a host whose key is refused.
struct Broken;

impl Signer for Broken {
    fn sign(
        &self,
        algorithm: Algorithm,
        _: SigningKey<'_>,
        _: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(Err(CryptoError::Unsupported { algorithm }))
    }

    fn public(
        &self,
        _: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(Err(CryptoError::Refused { name: None }))
    }
}

impl Verifier for Broken {
    fn verify(
        &self,
        algorithm: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        _: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Err(CryptoError::Unsupported { algorithm }))
    }
}

fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(9))
}

/// The key the application signs its links with, under `id`.
fn signing(id: &str) -> Signing {
    Signing::hmac(id, key()).unwrap()
}

/// The keys the application reads its links under.
fn verifying() -> Keys {
    Keys::new().hmac("link-1", key()).unwrap()
}

/// The mail the application words.
fn mail() -> LinkMail {
    LinkMail::new("Sign in to Notes", "Follow {link}")
        .unwrap()
        .html("<a href=\"{link}\">Sign in</a>")
        .unwrap()
}

/// Links addressed at `callback`.
fn addressed_at(callback: &str) -> Result<MagicLinks, SignInRefusal> {
    MagicLinks::new(signing("link-1"), verifying(), callback, mail())
}

/// Links as an application sets them up.
fn links() -> MagicLinks {
    addressed_at(ROUTE).unwrap()
}

/// The ports of a link's work over `who`, the store `kv`, `crypto` and
/// what else `held` holds.
fn over<'p, K: ?Sized, S>(
    who: &'p Listed,
    kv: &'p K,
    crypto: &'p S,
    held: &'p Ports,
) -> LinkPorts<'p, Listed, K, S, FakeRandom, StoppedClock> {
    LinkPorts {
        addresses: who,
        kv,
        crypto,
        random: &held.random,
        clock: &held.clock,
    }
}

/// The ports that hold nothing, at the second every test starts at.
fn fresh() -> Ports {
    Ports::seeded(1)
}

/// What asking for a link by `address` from `client` answers, and what
/// was sent.
fn asked(
    links: &MagicLinks,
    who: &Listed,
    held: &Ports,
    address: &str,
    client: Option<&str>,
) -> (Result<(), SignInRefusal>, Vec<Notice>) {
    let (crypto, sender) = (crypto(), Recorded::new());
    let kv: &FakeKv = &held.kv;
    let answer = run(links.ask(&over(who, kv, &crypto, held), &sender, address, client));
    (answer, sender.sent())
}

/// What asking for a link by `address` answers, from no client the host
/// names.
fn answer(links: &MagicLinks, held: &Ports, address: &str) -> Result<(), SignInRefusal> {
    asked(links, &listed(), held, address, None).0
}

/// The token of the link `notice` carries.
fn token_of(notice: &Notice) -> String {
    let link = notice.letter().unwrap().link().expose();
    link.split_once("token=").unwrap().1.to_owned()
}

/// The token of the link [`ADA`] is sent as she asks.
fn sent(links: &MagicLinks, held: &Ports) -> String {
    let (answer, notices) = asked(links, &listed(), held, ADA, None);
    assert_eq!(answer, Ok(()));
    token_of(notices.first().unwrap())
}

/// A token of `purpose` signed with `signing` at the clock's time, for
/// `subject` where there is one.
fn minted(held: &Ports, signing: &Signing, purpose: &str, subject: Option<&str>) -> String {
    let mint = Mint::new(purpose, MAGIC_LASTS);
    let mint = subject.map_or(mint, |subject| mint.subject(subject));
    let minted = run(signing.mint(&crypto(), &held.random, &held.clock, &mint)).unwrap();
    minted.token().expose().to_owned()
}

/// What a browser that carries nothing followed with `token`.
fn following(token: &str) -> Followed {
    Followed::carrying(Secret::new(token.to_owned()), &HeaderMap::new())
}

/// The session that opening what was `followed` begins.
fn begun(links: &MagicLinks, held: &Ports, followed: &Followed) -> Result<Started, SignInRefusal> {
    begun_by(links, &listed(), held, followed)
}

/// The same, where `who` say whose an address is as it is opened.
fn begun_by(
    links: &MagicLinks,
    who: &Listed,
    held: &Ports,
    followed: &Followed,
) -> Result<Started, SignInRefusal> {
    let (crypto, sessions) = (crypto(), Sessions::new());
    let kv: &FakeKv = &held.kv;
    run(links.open(&over(who, kv, &crypto, held), &sessions, followed))
}

/// Whom opening the link of `token` signs in.
fn opened(links: &MagicLinks, held: &Ports, token: &str) -> Result<String, SignInRefusal> {
    let started = begun(links, held, &following(token))?;
    Ok(started.session().subject().to_owned())
}

/// Whom the link of `token` would sign in, with nothing spent.
fn checked(links: &MagicLinks, held: &Ports, token: &str) -> Result<String, SignInRefusal> {
    checked_by(links, &listed(), held, token)
}

/// The same, where `who` say whose an address is as it is looked at.
fn checked_by(
    links: &MagicLinks,
    who: &Listed,
    held: &Ports,
    token: &str,
) -> Result<String, SignInRefusal> {
    let (crypto, sessions) = (crypto(), Sessions::new());
    let kv: &FakeKv = &held.kv;
    let followed = following(token);
    run(links.check(&over(who, kv, &crypto, held), &sessions, &followed))
}

/// The refusal of a link that can no longer be used because of `reason`.
fn unusable<T>(reason: Unusable) -> Result<T, SignInRefusal> {
    Err(SignInRefusal::Link { reason })
}

/// The refusal of a link whose token is refused as `kind`.
fn refused<T>(kind: Kind) -> Result<T, SignInRefusal> {
    unusable(Unusable::Refused(kind))
}

/// The next bytes `random` gives.
fn next(random: &FakeRandom) -> [u8; 8] {
    let mut drawn = [0; 8];
    random.fill(&mut drawn).unwrap();
    drawn
}

#[test]
fn a_link_asked_for_is_sent_and_signs_its_holder_in_once() {
    let held = fresh();
    // However the address is written, it is the one address.
    let (answer, notices) = asked(&links(), &listed(), &held, " Ada@Example.test ", None);
    assert_eq!(answer, Ok(()));
    let [Notice::SignIn { to, letter, lasts }] = notices.as_slice() else {
        panic!("{notices:?}");
    };
    assert_eq!((to.address(), *lasts), (ADA, MAGIC_LASTS));
    let token = token_of(&notices[0]);
    let written = lunarlight_crypto::jws::Compact::read(&token).unwrap();
    assert_eq!(written.key_id(), Some("link-1"));
    assert_eq!(written.member("typ"), Some("magic-link+jwt"));
    let link = format!("{ROUTE}?token={token}");
    assert_eq!(letter.link().expose(), &link);
    assert_eq!(letter.subject(), "Sign in to Notes");
    assert_eq!(letter.text().expose(), &format!("Follow {link}"));
    assert_eq!(
        letter.html().unwrap().expose(),
        &format!("<a href=\"{link}\">Sign in</a>")
    );
    // Looking at it spends nothing, however often.
    assert_eq!(checked(&links(), &held, &token), Ok(ACCOUNT.to_owned()));
    assert_eq!(checked(&links(), &held, &token), Ok(ACCOUNT.to_owned()));
    assert_eq!(keys(&held, &["auth", "magic-link"]).len(), 1);
    let started = begun(&links(), &held, &following(&token)).unwrap();
    assert_eq!(started.session().subject(), ACCOUNT);
    assert_eq!(started.cookie().name(), "__Host-session");
    let session = loaded(&held, &carrying(started.cookie())).unwrap().unwrap();
    assert_eq!(session.subject(), ACCOUNT);
    // Followed again, it opens nothing, and says so before it is tried.
    assert_eq!(opened(&links(), &held, &token), refused(Kind::AlreadyUsed));
    assert_eq!(checked(&links(), &held, &token), refused(Kind::AlreadyUsed));
    assert_eq!(keys(&held, &["auth", "session"]).len(), 1);
}

#[test]
fn a_link_is_kept_by_its_hash_with_its_address_until_it_is_spent() {
    let held = fresh();
    let token = sent(&links(), &held);
    let key = vec![
        "auth".to_owned(),
        "magic-link".to_owned(),
        Hash::of(&token).hex(),
    ];
    let kept = run(held.kv.get(&key)).unwrap().unwrap();
    assert_eq!(keys(&held, &["auth", "magic-link"]), [key]);
    let until = NOW.saturating_add(900);
    let record = String::from_utf8(kept.value).unwrap();
    assert_eq!(
        record,
        format!(r#"{{"address":"{ADA}","expires":{until}}}"#)
    );
    assert_eq!(opened(&links(), &held, &token), Ok(ACCOUNT.to_owned()));
    let none = Vec::<Vec<String>>::new();
    assert_eq!(keys(&held, &["auth", "magic-link"]), none);
    // What is kept for an address nobody signs in by names nobody.
    assert_eq!(answer(&links(), &held, EVE), Ok(()));
    let kept = run(held.kv.list(&["auth".to_owned(), "magic-link".to_owned()])).unwrap();
    let nobodys = format!(r#"{{"address":"","expires":{until}}}"#);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].value, nobodys.as_bytes());
}

#[test]
fn an_address_nobody_signs_in_by_is_answered_the_same_after_the_same_work() {
    let (known, unknown) = (fresh(), fresh());
    let (answered_known, sent_known) = asked(&links(), &listed(), &known, ADA, Some(CLIENTS[1]));
    let (answered_unknown, sent_unknown) =
        asked(&links(), &listed(), &unknown, EVE, Some(CLIENTS[1]));
    assert_eq!(answered_known, Ok(()));
    assert_eq!(answered_unknown, answered_known);
    // Only the address that signs somebody in is sent anything.
    assert_eq!(sent_known.len(), 1);
    assert_eq!(sent_unknown, Vec::<Notice>::new());
    // A nonce was drawn for both, and the same two limits counted.
    let (after_known, after_unknown) = (next(&known.random), next(&unknown.random));
    assert_eq!(after_known, after_unknown);
    assert_ne!(after_known, next(&fresh().random));
    assert_eq!(keys(&known, &["auth"]).len(), 3);
    assert_eq!(keys(&unknown, &["auth"]).len(), 3);
    assert_eq!(keys(&unknown, &["auth", "limit"]).len(), 2);
}

#[test]
fn a_store_that_counts_does_what_the_store_it_counts_for_does() {
    let kv = FakeKv::default();
    let counted = Counting::over(&kv);
    let key = ["auth".to_owned(), "sign-in".to_owned()];
    let kept = run(counted.set_if(&key, b"held".to_vec(), None)).unwrap();
    assert_eq!(run(counted.list(&key[..1])).unwrap().len(), 1);
    assert!(run(counted.get(&key)).unwrap().is_some());
    assert!(run(counted.delete_if(&key, kept.unwrap())).unwrap());
    assert!(run(kv.get(&key)).unwrap().is_none());
    let calls = counted.calls();
    let calls: Vec<(&str, &str)> = calls
        .iter()
        .map(|(call, of)| (*call, of.as_str()))
        .collect();
    assert_eq!(
        calls,
        [
            ("set_if", "sign-in"),
            ("list", ""),
            ("get", "sign-in"),
            ("delete_if", "sign-in")
        ]
    );
}

#[test]
fn a_link_asks_the_store_the_same_whether_its_address_signs_somebody_in_or_not() {
    let (who, crypto) = (listed(), crypto());
    let asked = |address: &str| {
        let (held, sender) = (fresh(), Recorded::new());
        let counted = Counting::over(&held.kv);
        let ports = over(&who, &counted, &crypto, &held);
        let answer = run(links().ask(&ports, &sender, address, Some(CLIENTS[1])));
        assert_eq!(answer, Ok(()), "{address}");
        (counted.calls(), sender.sent().len())
    };
    let (known, unknown) = (asked(ADA), asked(EVE));
    assert_eq!(known.0, unknown.0);
    // Its two limits are counted, and then what is kept of the link.
    let (kept, limits) = known.0.split_last().unwrap();
    assert_eq!(kept, &("set_if", "magic-link".to_owned()));
    assert!(limits.iter().all(|(_, kind)| kind == "limit"), "{known:?}");
    assert_eq!((known.1, unknown.1), (1, 0));
}

#[test]
fn a_sender_that_fails_changes_no_answer_and_was_handed_the_link() {
    let held = fresh();
    let (who, crypto, sender) = (listed(), crypto(), Recorded::failing());
    let kv: &FakeKv = &held.kv;
    let ports = over(&who, kv, &crypto, &held);
    assert_eq!(run(links().ask(&ports, &sender, ADA, None)), Ok(()));
    let token = token_of(&sender.last().unwrap());
    assert_eq!(opened(&links(), &held, &token), Ok(ACCOUNT.to_owned()));
}

#[test]
fn a_link_s_mail_is_in_the_language_of_the_request_that_asked() {
    let held = fresh();
    let dutch = LinkMail::new("Inloggen", "Open {link}.").unwrap();
    let links = links().also(&"nl".parse().unwrap(), dutch);
    let (who, crypto) = (listed(), crypto());
    let kv: &FakeKv = &held.kv;
    let sender = Recorded::new();
    let outboxes = [
        Outbox::clone(&sender),
        sender.read_in(&"nl-BE".parse().unwrap()),
        sender.read_in(&"fr".parse().unwrap()),
    ];
    for outbox in &outboxes {
        let ports = over(&who, kv, &crypto, &held);
        assert_eq!(run(links.ask(&ports, outbox, ADA, None)), Ok(()));
    }
    let sent = sender.sent();
    let subject = |notice: &Notice| notice.letter().unwrap().subject().to_owned();
    let subjects: Vec<String> = sent.iter().map(subject).collect();
    let first = mail()
        .written(Secret::new(String::new()))
        .subject()
        .to_owned();
    assert_eq!(subjects, [first.clone(), "Inloggen".to_owned(), first]);
    let languages: Vec<_> = sent.iter().map(Notice::language).collect();
    let tags = languages.iter().map(|tag| tag.map(ToString::to_string));
    let tags: Vec<Option<String>> = tags.collect();
    assert_eq!(
        tags,
        [None, Some("nl-BE".to_owned()), Some("fr".to_owned())]
    );
}

#[test]
fn an_outbox_that_is_full_answers_a_known_address_as_an_unknown_one() {
    let held = fresh();
    let (who, crypto) = (listed(), crypto());
    let kv: &FakeKv = &held.kv;
    let ports = over(&who, kv, &crypto, &held);
    let sender = Arc::new(Recorded::new());
    let outbox = Outbox::bounded(std::num::NonZeroUsize::MIN, Arc::clone(&sender), |_| {});
    outbox.put(Notice::Taken {
        to: "bo@example.test".into(),
    });
    assert_eq!(run(links().ask(&ports, &outbox, ADA, None)), Ok(()));
    assert_eq!(run(links().ask(&ports, &outbox, EVE, None)), Ok(()));
    // Nothing was sent while either waited, and the one there was no place
    // for never is.
    assert_eq!(sender.sent(), Vec::<Notice>::new());
    run(outbox.finish().unwrap());
    let kinds: Vec<&str> = sender.sent().iter().map(Notice::kind).collect();
    assert_eq!(kinds, ["taken"]);
}

#[test]
fn an_address_that_is_none_is_refused_before_anything_is_counted() {
    let held = fresh();
    let long = format!("{}@example.test", "a".repeat(242));
    assert_eq!(long.len(), 255);
    for address in ["", "   ", long.as_str()] {
        assert_eq!(
            answer(&links(), &held, address),
            Err(SignInRefusal::Address),
            "{address}"
        );
    }
    assert_eq!(keys(&held, &[]), Vec::<Vec<String>>::new());
    // The longest address there is, is one.
    let longest = long.get(1..).unwrap();
    assert_eq!(answer(&links(), &held, longest), Ok(()));
    assert_eq!(keys(&held, &["auth", "limit"]).len(), 1);
}

#[test]
fn an_address_is_let_three_links_at_once_and_one_more_every_ten_minutes() {
    let throttled = Err(SignInRefusal::Throttled {
        wait: Some(Duration::from_mins(10)),
    });
    // Whether the address signs anybody in or not, it is counted alike.
    for address in [ADA, EVE] {
        let held = fresh();
        let shouted = address.to_uppercase();
        for written in [address, shouted.as_str(), address] {
            assert_eq!(answer(&links(), &held, written), Ok(()), "{written}");
        }
        assert_eq!(answer(&links(), &held, address), throttled, "{address}");
        // Another address is counted apart.
        assert_eq!(answer(&links(), &held, "bo@example.test"), Ok(()));
        held.later(600);
        assert_eq!(answer(&links(), &held, address), Ok(()), "{address}");
    }
    // The application names another rate.
    let one = links().mails(Rate::every(Duration::from_secs(5)).burst(1));
    let held = fresh();
    assert_eq!(answer(&one, &held, ADA), Ok(()));
    assert_eq!(
        answer(&one, &held, ADA),
        Err(SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(5))
        })
    );
    // A link that was refused its mail was never sent.
    let (refused, notices) = asked(&one, &listed(), &held, ADA, None);
    assert!(refused.is_err());
    assert_eq!(notices, Vec::<Notice>::new());
}

#[test]
fn a_client_is_let_ten_links_at_once_and_one_more_a_minute() {
    let held = fresh();
    let from = |client: Option<&str>, number: usize| {
        let address = format!("p{number}@example.test");
        asked(&links(), &listed(), &held, &address, client).0
    };
    for number in 0..10 {
        assert_eq!(from(Some(CLIENTS[1]), number), Ok(()), "{number}");
    }
    assert_eq!(
        from(Some(CLIENTS[1]), 10),
        Err(SignInRefusal::Throttled {
            wait: Some(Duration::from_mins(1))
        })
    );
    // Another client is counted apart, and so is a request of no client.
    assert_eq!(from(Some(CLIENTS[2]), 10), Ok(()));
    assert_eq!(from(None, 11), Ok(()));
    held.later(60);
    assert_eq!(from(Some(CLIENTS[1]), 12), Ok(()));
}

#[test]
fn a_client_past_its_limit_uses_up_no_address_s_links() {
    let held = fresh();
    let two = links().clients(Rate::every(Duration::from_secs(30)).burst(2));
    let from =
        |client: Option<&str>, address: &str| asked(&two, &listed(), &held, address, client).0;
    assert_eq!(from(Some(CLIENTS[1]), "a@example.test"), Ok(()));
    assert_eq!(from(Some(CLIENTS[1]), "b@example.test"), Ok(()));
    let throttled = Err(SignInRefusal::Throttled {
        wait: Some(Duration::from_secs(30)),
    });
    // Refused for its client, the address is not counted: its three are
    // there still, for three other clients, and no fourth.
    for _ in 0..3 {
        assert_eq!(from(Some(CLIENTS[1]), ADA), throttled);
    }
    for client in [CLIENTS[2], CLIENTS[3], CLIENTS[4]] {
        assert_eq!(from(Some(client), ADA), Ok(()), "{client}");
    }
    assert_eq!(
        from(Some(CLIENTS[5]), ADA),
        Err(SignInRefusal::Throttled {
            wait: Some(Duration::from_mins(10))
        })
    );
    // A request whose host names no client is held to its address alone.
    for address in ["c@example.test", "d@example.test", "e@example.test"] {
        assert_eq!(from(None, address), Ok(()), "{address}");
    }
}

#[test]
fn a_limit_is_kept_below_the_prefix_by_the_hash_of_who_it_counts() {
    let held = fresh();
    assert_eq!(
        asked(&links(), &listed(), &held, ADA, Some(CLIENTS[1])).0,
        Ok(())
    );
    let key = |limit: &str, counted: &str| {
        vec![
            "auth".to_owned(),
            "limit".to_owned(),
            limit.to_owned(),
            Hash::of(counted).hex(),
        ]
    };
    let mut limits = keys(&held, &["auth", "limit"]);
    limits.sort();
    assert_eq!(
        limits,
        [
            key("magic-link-client", "client 192.0.2.1"),
            key("magic-link-mail", "address ada@example.test"),
        ]
    );
    // Below another prefix, nothing is kept below this one.
    let held = fresh();
    let mine = links().prefix("mine");
    let token = {
        let (answer, notices) = asked(&mine, &listed(), &held, ADA, Some(CLIENTS[1]));
        assert_eq!(answer, Ok(()));
        token_of(&notices[0])
    };
    assert_eq!(keys(&held, &["mine", "magic-link"]).len(), 1);
    assert_eq!(opened(&mine, &held, &token), Ok(ACCOUNT.to_owned()));
    assert_eq!(opened(&mine, &held, &token), refused(Kind::AlreadyUsed));
    assert_eq!(keys(&held, &["mine", "limit"]).len(), 2);
    // The session is the application's `Sessions`' to place.
    assert_eq!(keys(&held, &["auth"]).len(), 1);
    assert_eq!(keys(&held, &["auth", "session"]).len(), 1);
}

#[test]
fn a_store_or_accounts_that_do_not_answer_send_nothing() {
    let held = fresh();
    held.kv.fail_next(StoreError::unavailable("down"));
    let (answer, notices) = asked(&links(), &listed(), &held, ADA, None);
    assert_eq!(
        answer,
        Err(SignInRefusal::Store {
            failed: FailedKind::Unavailable
        })
    );
    assert_eq!(notices, Vec::<Notice>::new());
    // Nor is a link sent that could not be kept, whoever it was asked for.
    let (who, crypto, sender) = (listed(), crypto(), Recorded::new());
    for address in [ADA, EVE] {
        let failing = Failing::after(&held.kv, "magic-link", 0);
        let ports = over(&who, &failing, &crypto, &held);
        let unkept = run(links().ask(&ports, &sender, address, None));
        assert_eq!(unkept, answer, "{address}");
    }
    assert_eq!(sender.sent(), Vec::<Notice>::new());
    // Accounts that are down are so for every address alike.
    let down = Listed {
        down: true,
        ..listed()
    };
    for address in [ADA, EVE] {
        let (answer, notices) = asked(&links(), &down, &held, address, None);
        assert_eq!(answer, Err(SignInRefusal::Accounts), "{address}");
        assert_eq!(notices, Vec::<Notice>::new());
    }
}

#[test]
fn a_token_that_cannot_be_signed_is_refused_as_what_was_missing() {
    // No random bytes: nothing guessable is made in their place.
    let dry = Ports {
        kv: Arc::default(),
        clock: StoppedClock::at(Timestamp::from_second(NOW).unwrap()),
        random: FakeRandom::of(Vec::new()),
    };
    for address in [ADA, EVE] {
        assert_eq!(
            answer(&links(), &dry, address),
            Err(SignInRefusal::Unrandom),
            "{address}"
        );
    }
    // A signer that refuses the key is the application's to mend.
    let held = fresh();
    let (who, sender) = (listed(), Recorded::new());
    let kv: &FakeKv = &held.kv;
    let ports = over(&who, kv, &Broken, &held);
    assert_eq!(
        run(links().ask(&ports, &sender, ADA, None)),
        Err(SignInRefusal::Setting {
            what: "link's signing"
        })
    );
    assert_eq!(sender.sent(), Vec::<Notice>::new());
    // It gives no public half of a key either.
    let seed = PrivateKey::from_ed25519(&Secret::new(vec![7; 32])).unwrap();
    assert_eq!(
        polled(Broken.public(&seed)).unwrap(),
        Err(CryptoError::Refused { name: None })
    );
}

#[test]
fn a_subject_is_one_to_128_bytes_as_a_token_carries_it() {
    for (length, expected) in [
        (
            0,
            Err(SignInRefusal::Setting {
                what: "link's subject",
            }),
        ),
        (1, Ok(())),
        (128, Ok(())),
        (
            129,
            Err(SignInRefusal::Setting {
                what: "link's subject",
            }),
        ),
    ] {
        let held = fresh();
        let subject = "s".repeat(length);
        let (answer, notices) = asked(&links(), &listing(&subject), &held, ADA, None);
        assert_eq!(answer, expected, "{length}");
        assert_eq!(notices.len(), usize::from(expected.is_ok()), "{length}");
        if let Some(notice) = notices.first() {
            let followed = following(&token_of(notice));
            let begun = begun_by(&links(), &listing(&subject), &held, &followed);
            assert_eq!(begun.unwrap().session().subject(), subject);
        }
    }
}

#[test]
fn links_no_key_reads_or_no_callback_carries_are_the_applications_fault() {
    let unread = Err(SignInRefusal::Setting {
        what: "link's keys",
    });
    let made = |signing: Signing, keys: Keys| MagicLinks::new(signing, keys, ROUTE, mail());
    assert_eq!(made(signing("link-2"), verifying()).map(|_| ()), unread);
    assert_eq!(made(signing("link-1"), Keys::new()).map(|_| ()), unread);
    let both = verifying().hmac("link-2", key()).unwrap();
    assert_eq!(made(signing("link-2"), both).map(|_| ()), Ok(()));
    let unaddressed = Err(SignInRefusal::Setting {
        what: "link's callback",
    });
    for callback in [
        "",
        "/sign-in/link",
        "notes.example/sign-in/link",
        "http://notes.example/sign-in/link",
        "ftp://localhost/sign-in/link",
        "https://notes.example/sign-in/link#top",
        "https://notes.example/sign in",
    ] {
        assert_eq!(
            addressed_at(callback).map(|_| ()),
            unaddressed,
            "{callback}"
        );
    }
    for callback in [
        ROUTE,
        "https://notes.example/",
        "http://localhost:8080/sign-in/link",
        "http://127.0.0.1/sign-in/link",
    ] {
        assert_eq!(addressed_at(callback).map(|_| ()), Ok(()), "{callback}");
    }
}

#[test]
fn nothing_shows_a_link_or_its_token() {
    let held = fresh();
    let (answer, notices) = asked(&links(), &listed(), &held, ADA, None);
    assert_eq!(answer, Ok(()));
    let notice = &notices[0];
    let token = token_of(notice);
    assert_eq!(notice.kind(), "sign_in");
    assert_eq!(notice.address(), ADA);
    assert_eq!(notice.token(), None);
    let shown = format!("{notice:?}");
    let opening = "Notice { kind: \"sign_in\", address: \"ada@example.test\", \
                   letter: Letter { subject: \"Sign in to Notes\", ";
    assert!(shown.starts_with(opening), "{shown}");
    assert!(shown.ends_with(", lasts: 900s }"), "{shown}");
    assert!(!shown.contains(&token), "{shown}");
    assert!(!shown.contains("notes.example"), "{shown}");
    // A notice with no mail written for it holds no letter.
    let plain = Notice::Taken { to: ADA.into() };
    assert_eq!(plain.letter(), None);
    let followed = following(&token);
    assert_eq!(format!("{followed:?}"), "Followed { .. }");
    let (who, crypto) = (listed(), crypto());
    let kv: &FakeKv = &held.kv;
    let ports = over(&who, kv, &crypto, &held);
    assert_eq!(format!("{ports:?}"), "LinkPorts { .. }");
    let shown = format!("{:?}", links());
    assert!(shown.starts_with("MagicLinks { signing: "), "{shown}");
    assert!(shown.contains(ROUTE), "{shown}");
}

#[test]
fn who_signs_in_handed_over_as_a_trait_object_or_owned_is_the_port() {
    /// Whom `who` says signs in by `address`, as a component generic
    /// over the port asks it.
    fn asked_of(who: &impl Addresses, address: &str) -> Result<Option<String>, Unkept> {
        polled(who.subject(address)).unwrap()
    }
    let who = Arc::new(listed());
    let erased: &dyn DynAddresses = &*who;
    let found = Ok(Some(ACCOUNT.to_owned()));
    assert_eq!(polled(erased.subject_boxed(ADA)).unwrap(), found);
    let boxed: Box<dyn DynAddresses> = Box::new(Arc::clone(&who));
    let shared: &Listed = &who;
    assert_eq!(asked_of(&erased, ADA), found);
    assert_eq!(asked_of(&boxed, ADA), found);
    assert_eq!(asked_of(&who, ADA), found);
    assert_eq!(asked_of(&shared, EVE), Ok(None));
    let down = Listed {
        down: true,
        ..listed()
    };
    assert_eq!(asked_of(&down, ADA), Err(Unkept));
}
