//! `lunarlight_chat::Inbox::read` reads any bytes as a delivery of each
//! service an inbox takes, and never stops the process.
//!
//! What vouches for each delivery is real: the fuzzer's body verified
//! under Slack's scheme, signed with a secret of the target's own; under
//! Discord's, signed with RFC 8032's first key; and under a Matrix
//! homeserver's token presented; and, made once, the token of webhook's
//! vector `bot-framework/accepted`, which the Bot Framework's rules take
//! with the key of RFC 7515 A.2 endorsed for Teams. An inbox believes a
//! body once its delivery is vouched for, so the body is the fuzzer's: this
//! is where a body nobody checked meets the reader. What a delivery asks is
//! read, or refused for a reason; the answer it is given at once is written
//! for what was read, and each is shown, with no stop. A delivery vouched
//! for as another service's is refused as `unvouched`, whatever it says,
//! and so is one vouched for over another body; a
//! Gateway's dispatch, read by a session from a frame that carries the body
//! as its data, is read as a post is by Discord's inbox alone, and refused
//! as `unsupported` by every other. So is the envelope a Slack session
//! reads from a frame that carries the body as its payload: Slack's inbox
//! alone reads it, as a command, as a press or as neither.
//!
//! A Matrix inbox reads the body as a sync's answer too, as the first
//! sync's and as a later one's: the first gives no command, and both name
//! the same next sync.
//!
//! Each signature is checked through the pure implementation of the ports,
//! which answers at once, so each answer is ready the first time it is
//! polled.

#![no_main]

use std::future::Future;
use std::sync::OnceLock;

use jiff::Timestamp;
use libfuzzer_sys::fuzz_target;
use lunarlight_chat::{Cloud, Cursor, Inbox, Kind, Seen, Syncing, TEAMS_CHANNEL, Vendor, Vouched};
use lunarlight_crypto::PrivateKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_gateway::discord::{Dispatch, Effect, Identify, Session, Settings};
use lunarlight_gateway::slack::{self, Envelope, Link};
use lunarlight_http::{Headers, Response};
use lunarlight_openid::IdToken;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, StoppedClock, answered};
use lunarlight_webhook::openid::{BotFramework, FEWEST_RSA_BITS};
use lunarlight_webhook::{
    Key, Keys, Outgoing, Scheme, SendingKey, Verified, sign, vendors, verify,
};
use serde_json::Value;

/// The Discord application the inbox takes interactions of.
const APPLICATION: &str = "1234567890";
/// The secret Slack's deliveries are signed with here.
const SLACK_SECRET: &str = "a signing secret of this target's own";
/// The token a Matrix homeserver presents here. A bearer token is a
/// token68, which holds no space, so its words are joined by hyphens.
const HS_TOKEN: &str = "a-homeserver-token-of-this-targets-own";
/// RFC 8032's first key's seed.
const ED25519_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];
/// Its public key, as Discord's application page writes it.
const ED25519_PUBLIC: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
/// The delivery of the Bot Framework that webhook's vectors take.
const BOT_FRAMEWORK: &str = include_str!("../../vectors/webhook/bot-framework/accepted.json");

/// What vouches for a Teams bot's delivery, made once.
struct Vouchers {
    teams: IdToken,
    /// The bot the Teams token is issued for.
    app: String,
}

/// What `future` answers when it is polled once. One that waits is a
/// finding: nothing here waits for anything.
fn at_once<T>(future: impl Future<Output = T>) -> T {
    answered(future).expect("a port waited, and the pure one never does")
}

/// The time each delivery is signed and verified at.
const NOW: i64 = 1_800_000_000;

/// The delivery `body`, signed under `scheme` with `key` at `now`, and
/// verified under it with `verifying`.
fn signed(
    scheme: &Scheme<'_>,
    key: SendingKey<'_>,
    verifying: &Key,
    now: Timestamp,
    body: &[u8],
) -> Verified {
    let signer = RustCrypto::new(FakeRandom::seeded(7));
    let headers = at_once(sign(&signer, scheme, key, &Outgoing::new(body, now)))
        .expect("the target signs as the scheme signs");
    let headers = Headers::received(headers.headers().iter().cloned());
    let keys: Keys = [verifying.clone()].into_iter().collect();
    let verifier = RustCrypto::verifying();
    at_once(verify(
        &verifier,
        scheme,
        &headers,
        body,
        &keys,
        &StoppedClock::at(now),
    ))
    .expect("a delivery the target signed is verified")
}

/// `body` vouched for as Slack's, Discord's and a homeserver's delivery.
fn vouched_for(body: &[u8]) -> [Verified; 3] {
    let now = Timestamp::from_second(NOW).expect("a time");
    let slack = Key::new(Secret::new(SLACK_SECRET));
    let private = PrivateKey::from_ed25519(&Secret::new(ED25519_SEED.to_vec()))
        .expect("RFC 8032's first key");
    let matrix = Key::new(Secret::new(HS_TOKEN));
    let presented = Headers::received([("Authorization", format!("Bearer {HS_TOKEN}"))]);
    let keys: Keys = [matrix].into_iter().collect();
    let matrix = at_once(verify(
        &RustCrypto::verifying(),
        &vendors::MATRIX_APPSERVICE,
        &presented,
        body,
        &keys,
        &StoppedClock::at(now),
    ))
    .expect("the homeserver's token is presented");
    [
        signed(
            &vendors::SLACK,
            SendingKey::Shared(&slack),
            &slack,
            now,
            body,
        ),
        signed(
            &vendors::DISCORD,
            SendingKey::Private(&private, None),
            &Key::new(Secret::new(ED25519_PUBLIC)),
            now,
            body,
        ),
        matrix,
    ]
}

fn vouchers() -> &'static Vouchers {
    static MADE: OnceLock<Vouchers> = OnceLock::new();
    MADE.get_or_init(|| {
        let vector: Value =
            serde_json::from_str(&BOT_FRAMEWORK.replace("<>", "")).expect("the vector is JSON");
        let input = &vector["input"];
        let given = &input["bot_framework"];
        let headers = Headers::received(input["headers"].as_array().into_iter().flatten().map(
            |header| {
                let text = |at: usize| header[at].as_str().unwrap_or_default().to_owned();
                (text(0), text(1))
            },
        ));
        let set = BotFramework::endorsed(given["jwks"].to_string().as_bytes(), TEAMS_CHANNEL)
            .expect("the vector's keys are a set");
        let at: Timestamp = input["now"]
            .as_str()
            .unwrap_or_default()
            .parse()
            .expect("its time");
        let verifier = RustCrypto::verifying().taking_rsa_from(FEWEST_RSA_BITS);
        let app = given["app_id"].as_str().unwrap_or_default();
        let teams = at_once(BotFramework::Public.verify(
            &verifier,
            &headers,
            app,
            &set,
            &StoppedClock::at(at),
        ))
        .expect("the vector's token is the Bot Framework's");
        Vouchers {
            teams,
            app: app.to_owned(),
        }
    })
}

/// The room a Matrix inbox syncs.
const ROOM: &str = "!room:example.org";

/// The sync's answer `body` read as the first sync's and as a later
/// one's.
fn synced(inbox: &Inbox, body: &[u8]) {
    let since = Syncing::new().since(Cursor::new("s1"));
    let later = inbox.read_sync(ROOM, &since, body);
    let first = inbox.read_sync(ROOM, &Syncing::new(), body);
    if let Ok(first) = &first {
        assert!(first.interactions().is_empty(), "a first sync gives none");
    }
    if let Ok(later) = &later {
        for interaction in later.interactions() {
            drop(format!("{interaction:?}"));
        }
    }
    let next = |synced: Result<lunarlight_chat::Synced, _>| {
        synced
            .map(|synced| synced.next().clone())
            .map_err(|error: lunarlight_chat::Error| error.reason())
    };
    assert_eq!(next(first), next(later), "both name one next sync");
}

/// The inbox of each service, Teams' for the bot `app`.
fn inboxes(app: &str) -> [Inbox; 4] {
    [
        Inbox::slack(),
        Inbox::discord(APPLICATION).expect("an application's id"),
        Inbox::matrix("!deploy", "@bot:example.org").expect("a prefix and a user"),
        Inbox::teams(app, Cloud::Public).expect("an app's id"),
    ]
}

fuzz_target!(|body: &[u8]| {
    let made = vouchers();
    let [slack, discord, matrix] = vouched_for(body);
    let vouched = [
        Vouched::Delivery(&slack),
        Vouched::Delivery(&discord),
        Vouched::Delivery(&matrix),
        Vouched::Bot(&made.teams),
    ];
    // What vouches for this body vouches for no other: one byte more is a
    // body nobody checked.
    let longer = [body, b" "].concat();
    let dispatch = dispatched(body);
    let envelopes =
        ["slash_commands", "interactive", "events_api"].map(|kind| enveloped(kind, body));
    for (at, inbox) in inboxes(&made.app).iter().enumerate() {
        let own = vouched[at];
        match inbox.read(own, body) {
            Ok(read) => {
                for seen in [Seen::Asker, Seen::Everyone] {
                    drop(inbox.acknowledgement(&read, seen, "On it"));
                }
                drop(inbox.refusal(&read, "BadRequest", "Not now"));
                for interaction in &read {
                    drop(format!("{interaction:?}"));
                }
            }
            Err(error) => drop(error.to_string()),
        }
        let other = vouched[(at + 1) % vouched.len()];
        let refused = inbox
            .read(other, body)
            .map(|_| ())
            .map_err(|error| error.reason());
        assert_eq!(refused, Err(Kind::Unvouched), "{inbox:?}");
        if inbox.vendor() != Vendor::Teams {
            let unchecked = inbox.read(own, &longer).map(|_| ());
            assert_eq!(
                unchecked.map_err(|error| error.reason()),
                Err(Kind::Unvouched),
                "{inbox:?}"
            );
        }
        if let Some(dispatch) = &dispatch {
            let gateway = inbox.read_dispatch(dispatch);
            if inbox.vendor() == Vendor::Discord {
                let posted = inbox.read(own, body).map_err(|error| error.reason());
                assert_eq!(
                    gateway
                        .map(|read| read.len())
                        .map_err(|error| error.reason()),
                    posted.map(|read| read.len()),
                    "a Gateway's interaction is read as one posted is"
                );
            } else {
                let refused = gateway.map(|_| ()).map_err(|error| error.reason());
                assert_eq!(refused, Err(Kind::Unsupported), "{inbox:?}");
            }
        }
        for envelope in envelopes.iter().flatten() {
            let read = inbox.read_envelope(envelope);
            drop(format!("{read:?}"));
            let unsupported = read.is_err_and(|error| error.reason() == Kind::Unsupported);
            assert_eq!(unsupported, inbox.vendor() != Vendor::Slack, "{inbox:?}");
        }
        if inbox.vendor() == Vendor::Matrix {
            synced(inbox, body);
        }
    }
});

/// The `INTERACTION_CREATE` a Gateway session hands over for a frame that
/// carries `body` as its data, where the session reads it as one and its
/// data is the whole of `body`: a [`Dispatch`] is made by a session alone,
/// and a body that closes the data early says more of the frame than its
/// data.
fn dispatched(body: &[u8]) -> Option<Dispatch> {
    let data = std::str::from_utf8(body).ok()?;
    let mut session = Session::new(
        Secret::new(String::from("bot-token")),
        Identify::new(0),
        Settings::new(),
        FakeRandom::of([]),
    );
    drop(session.start(Timestamp::UNIX_EPOCH));
    let frame = format!(r#"{{"op":0,"s":1,"t":"INTERACTION_CREATE","d":{data}}}"#);
    match session
        .received(Timestamp::UNIX_EPOCH, &frame)
        .ok()?
        .as_slice()
    {
        [Effect::Dispatch(dispatch)] if dispatch.data() == data => Some(dispatch.clone()),
        _ => None,
    }
}

/// The envelope of `kind` a Socket Mode session hands over for a frame
/// that carries `body` as its payload, where the session reads it as one:
/// an [`Envelope`] is made by a session alone.
fn enveloped(kind: &str, body: &[u8]) -> Option<Envelope> {
    let payload = std::str::from_utf8(body).ok()?;
    let now = Timestamp::UNIX_EPOCH;
    let token = Secret::new(String::from("app-token"));
    let mut session =
        slack::Session::new(token, slack::Settings::new(), FakeRandom::of([])).ok()?;
    drop(session.start());
    let opened = r#"{"ok":true,"url":"wss://wss.slack.com/link/?ticket=1"}"#;
    let opened = Ok(Response::new(200, Headers::new(), opened));
    drop(session.answered(now, &opened));
    let frame = format!(r#"{{"envelope_id":"e-1","type":"{kind}","payload":{payload}}}"#);
    match session.received(now, Link::new(1), &frame).ok()?.as_slice() {
        [slack::Effect::Envelope(envelope)] => Some(envelope.clone()),
        _ => None,
    }
}
