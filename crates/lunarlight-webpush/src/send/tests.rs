use std::task::Poll;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use lunarlight_crypto::jws::Compact;
use lunarlight_crypto::{Algorithm, CryptoError};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_secret::Secret;
use lunarlight_testkit::exchange::header;
use lunarlight_testkit::{FakeClock, FakeCrypto, FakeRandom};

use super::*;
use crate::message::{MOST_TTL, Topic, Urgency};

const ENDPOINT: &str = "https://push.example.net/push/JzLQ3raZJfFBR0aqvOMsLrt54w4rJUsV";
/// RFC 8291's section 5: the receiver's key and secret, the message, the
/// sender's private key and salt as they are drawn, and the body.
const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
const PLAIN: &[u8] = b"When I grow up, I want to be a watermelon";
const DRAWN: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRwMa_qtrWeViAMJLUVGdvOX";
const BODY: &str = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";
/// RFC 7515 A.3's key, as the pair of base64url texts.
const POINT: &str =
    "BH_Nzidw9sRdQYPL7m_bS3tYBzM1e-nvE7rPbjx70VRFx_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0";
const SCALAR: &str = "jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI";

/// One second past 1453480568, RFC 8292's time less 12 hours.
const NOW: i64 = 1_453_480_568;

fn key() -> VapidKey {
    VapidKey::from_base64url(POINT, &Secret::named("vapid", SCALAR.to_owned())).unwrap()
}

fn subscription(endpoint: &str) -> Subscription {
    Subscription::from_base64url(endpoint, P256DH, &Secret::new(AUTH.to_owned())).unwrap()
}

fn sender<S: Signer, P: PushSealer>(signer: S, sealer: P) -> Sender<S, P, FakeClock> {
    Sender::new(
        signer,
        sealer,
        FakeClock::at(Timestamp::from_second(NOW).unwrap()),
        key(),
        Subject::new("mailto:push@example.com").unwrap(),
    )
}

/// The ports that seal as RFC 8291 drew, and sign as the crate does.
fn rfc8291() -> Sender<RustCrypto<FakeRandom>, RustCrypto<FakeRandom>, FakeClock> {
    sender(
        RustCrypto::new(FakeRandom::seeded(7)),
        RustCrypto::new(FakeRandom::of(URL_SAFE_NO_PAD.decode(DRAWN).unwrap())),
    )
}

fn written<S: Signer, P: PushSealer>(
    sender: &Sender<S, P, FakeClock>,
    to: &Subscription,
    message: &Message<'_>,
) -> Result<Request, Error> {
    match lunarlight_testkit::poll_once(sender.request(to, message)) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("the ports answer at once"),
    }
}

#[test]
fn the_message_of_rfc_8291_is_pushed_whole() {
    let message = Message::new(PLAIN, Duration::from_secs(10));
    let request = written(&rfc8291(), &subscription(ENDPOINT), &message).unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url.expose().as_str(), ENDPOINT);
    let names: Vec<&str> = request
        .headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "TTL",
            "Urgency",
            "Content-Encoding",
            "Content-Type",
            "Authorization"
        ]
    );
    assert_eq!(header(&request, "TTL").as_deref(), Some("10"));
    assert_eq!(header(&request, "Urgency").as_deref(), Some("normal"));
    assert_eq!(
        header(&request, "Content-Encoding").as_deref(),
        Some("aes128gcm")
    );
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("application/octet-stream")
    );
    assert_eq!(request.body, URL_SAFE_NO_PAD.decode(BODY).unwrap());
    assert!(!request.sealed);
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(!request.repeats());
}

#[test]
fn the_authorization_names_the_push_service_and_holds_by_the_key() {
    let message = Message::new(PLAIN, Duration::from_secs(10));
    let request = written(&rfc8291(), &subscription(ENDPOINT), &message).unwrap();
    let authorization = header(&request, "Authorization").unwrap();
    let (token, named) = authorization
        .strip_prefix("vapid t=")
        .and_then(|rest| rest.split_once(", k="))
        .unwrap();
    assert_eq!(named, POINT);
    let read = Compact::read(token).unwrap();
    assert_eq!(
        read.payload(),
        br#"{"aud":"https://push.example.net","exp":1453523768,"sub":"mailto:push@example.com"}"#
    );
    let holds = RustCrypto::verifying().verified(
        Algorithm::EcdsaP256Sha256,
        key().public().into(),
        read.signing_input().as_bytes(),
        read.signature(),
    );
    assert_eq!(holds, Ok(true));
    assert!(!format!("{request:?}").contains(token));
}

#[test]
fn a_topic_and_an_urgency_are_named() {
    let message = Message::new(PLAIN, Duration::from_secs(600))
        .with_urgency(Urgency::High)
        .with_topic(Topic::new("upd").unwrap());
    let request = written(&rfc8291(), &subscription(ENDPOINT), &message).unwrap();
    let names: Vec<&str> = request
        .headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "TTL",
            "Urgency",
            "Topic",
            "Content-Encoding",
            "Content-Type",
            "Authorization"
        ]
    );
    assert_eq!(header(&request, "TTL").as_deref(), Some("600"));
    assert_eq!(header(&request, "Urgency").as_deref(), Some("high"));
    assert_eq!(header(&request, "Topic").as_deref(), Some("upd"));
}

#[test]
fn a_wake_carries_no_body_and_says_no_coding() {
    let message = Message::wake(Duration::from_hours(12)).padded(usize::MAX);
    let sender = sender(FakeCrypto::new(), FakeCrypto::new());
    let request = written(&sender, &subscription(ENDPOINT), &message).unwrap();
    let names: Vec<&str> = request
        .headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["TTL", "Urgency", "Authorization"]);
    assert_eq!(request.body, Vec::<u8>::new());
}

#[test]
fn what_the_caller_asks_is_checked_before_anything_is_sealed_or_signed() {
    let fails = FakeCrypto::new();
    fails.fail_next(CryptoError::Unsealable { name: None });
    let sender = sender(FakeCrypto::new(), fails);
    let to = subscription(ENDPOINT);
    let refused = |message: &Message<'_>| written(&sender, &to, message).unwrap_err().reason();
    let day = Duration::from_hours(24);
    assert_eq!(
        refused(&Message::wake(Duration::from_secs(MOST_TTL + 1))),
        Kind::Ttl
    );
    let longest = vec![0; MOST_PUSH_BYTES];
    assert_eq!(
        refused(&Message::new(&[0; MOST_PUSH_BYTES + 1], day)),
        Kind::TooLong
    );
    assert_eq!(
        refused(&Message::new(&longest[1..], day).padded(2)),
        Kind::TooLong
    );
    assert_eq!(
        refused(&Message::new(b"a", day).padded(usize::MAX)),
        Kind::TooLong
    );
    // The failure the sealer was asked for is still to come.
    assert_eq!(refused(&Message::new(&longest, day)), Kind::Sealing);
}

#[test]
fn a_token_lasts_from_a_second_to_a_day() {
    let to = subscription(ENDPOINT);
    let message = Message::wake(Duration::from_secs(60));
    let lasting = |lifetime: Duration| {
        let sender = sender(FakeCrypto::new(), FakeCrypto::new()).lasting(lifetime);
        written(&sender, &to, &message)
            .map(drop)
            .map_err(|error| error.reason())
    };
    assert_eq!(lasting(Duration::from_secs(1)), Ok(()));
    assert_eq!(lasting(vapid::MOST_LIFETIME), Ok(()));
    assert_eq!(lasting(Duration::ZERO), Err(Kind::Lifetime));
    assert_eq!(
        lasting(vapid::MOST_LIFETIME + Duration::from_secs(1)),
        Err(Kind::Lifetime)
    );
}

#[test]
fn an_origin_longer_than_a_token_names_is_no_endpoint() {
    let host = format!("{}.example", "a".repeat(600));
    let to = subscription(&format!("https://{host}/push"));
    let sender = sender(FakeCrypto::new(), FakeCrypto::new());
    let refused = written(&sender, &to, &Message::wake(Duration::from_secs(1))).unwrap_err();
    assert_eq!(refused.reason(), Kind::Endpoint);
}

#[test]
fn a_port_that_refuses_is_named_with_its_reason() {
    let to = subscription(ENDPOINT);
    let refusal = CryptoError::Refused { name: None };
    let sealer = FakeCrypto::new();
    sealer.fail_next(refusal.clone());
    let sealing = sender(FakeCrypto::new(), sealer);
    let error = written(&sealing, &to, &Message::new(PLAIN, Duration::from_secs(1))).unwrap_err();
    assert_eq!(
        (error.reason(), error.crypto()),
        (Kind::Sealing, Some(&refusal))
    );
    let signer = FakeCrypto::new();
    signer.fail_next(refusal.clone());
    let signing = sender(signer, FakeCrypto::new());
    let error = written(&signing, &to, &Message::new(PLAIN, Duration::from_secs(1))).unwrap_err();
    assert_eq!(
        (error.reason(), error.crypto()),
        (Kind::Signing, Some(&refusal))
    );
}

#[test]
fn a_sender_shows_its_key_s_public_half_and_never_its_private_one() {
    let sender = rfc8291();
    assert_eq!(sender.key().application_server_key(), POINT);
    let shown = format!("{sender:?}");
    assert!(shown.contains(POINT), "{shown}");
    assert!(!shown.contains(SCALAR), "{shown}");
}
