//! `lunarlight_webpush` reads any endpoint, any subscription's JSON and any
//! push service's answer, and writes the request of any message to a
//! subscription, without ever stopping the process.
//!
//! An endpoint is a URL from a stranger that the server posts to on its
//! own, so one that reads and is not `https`, or is longer than is read, is
//! a finding, as is a host that is not the endpoint's own. A subscription
//! read from more JSON than is read is a finding. An answer that names a
//! wait where it is not one that waits is a finding. A request written for
//! the fuzzer's message is held to what a push service takes: the `TTL`
//! and the `Urgency` first and the `Authorization` last, a body only with
//! its coding, and the URL the endpoint as it was given.
//!
//! The ports are the fakes, which answer at once, so each answer is ready
//! the first time it is polled.

#![no_main]

use std::task::Poll;
use std::time::Duration;

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::vapid::{Subject, VapidKey};
use lunarlight_http::{Headers, Response};
use lunarlight_port::poll_once;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::{FakeClock, FakeCrypto};
use lunarlight_webpush::{
    Answer, Endpoint, MOST_ENDPOINT_BYTES, MOST_SUBSCRIPTION_BYTES, MOST_TOPIC_CHARS, MOST_TTL,
    Message, Sender, Subscription, Topic, Urgency,
};

/// RFC 8291's subscription of section 5, which is no credential.
const ENDPOINT: &str = "https://push.example.net/push/JzLQ3raZJfFBR0aqvOMsLrt54w4rJUsV";
const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";

/// RFC 7515 A.3's key, which is no credential.
const POINT: &str =
    "BH_Nzidw9sRdQYPL7m_bS3tYBzM1e-nvE7rPbjx70VRFx_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0";
const SCALAR: &str = "jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI";

#[derive(Debug, Arbitrary)]
struct Case {
    endpoint: String,
    json: Vec<u8>,
    status: u16,
    retry_after: Option<String>,
    payload: Option<Vec<u8>>,
    ttl: u64,
    urgency: u8,
    topic: Option<String>,
    padding: usize,
    lifetime: u64,
    now: i64,
}

fuzz_target!(|case: Case| {
    let endpoint = Endpoint::new(&case.endpoint);
    if let Ok(read) = &endpoint {
        assert!(case.endpoint.len() <= MOST_ENDPOINT_BYTES);
        assert!(
            case.endpoint
                .get(..8)
                .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
        );
        assert!(read.origin().starts_with("https://"), "{}", read.origin());
        assert!(read.origin().contains(&read.host()), "{read:?}");
        assert!(!read.host().is_empty());
        assert_eq!(read.expose(), case.endpoint);
        assert!(!format!("{read:?}").contains(&case.endpoint) || read.expose() == read.origin());
    }

    let json = Subscription::from_json(&case.json);
    if json.is_ok() {
        assert!(case.json.len() <= MOST_SUBSCRIPTION_BYTES);
    }
    if let Err(error) = &json {
        let kind = error.kind();
        assert!(
            kind.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
            "{kind}"
        );
    }

    let mut headers = Headers::new();
    if let Some(after) = &case.retry_after {
        headers.add("Retry-After", SecretText::plain(after.clone()));
    }
    let answer = Answer::read(&Response::new(case.status, headers, Vec::new()));
    match answer {
        Answer::RateLimited { .. } | Answer::Other { .. } => {}
        _ => assert_eq!(answer.retry_after(), None, "{answer:?}"),
    }
    assert_eq!(answer.is_gone(), matches!(case.status, 404 | 410));
    assert!(!answer.name().is_empty());

    // The request is written to what was read where it was read, and to RFC
    // 8291's subscription where it was not.
    let to = match (json, endpoint) {
        (Ok(read), _) => read,
        (Err(_), read) => Subscription::from_base64url(
            read.as_ref().map_or(ENDPOINT, Endpoint::expose),
            P256DH,
            &Secret::new(AUTH.to_owned()),
        )
        .unwrap(),
    };
    let Ok(now) = Timestamp::from_second(case.now.rem_euclid(253_402_207_200)) else {
        return;
    };
    let key = VapidKey::from_base64url(POINT, &Secret::named("vapid", SCALAR.to_owned())).unwrap();
    let sender = Sender::new(
        FakeCrypto::new(),
        FakeCrypto::new(),
        FakeClock::at(now),
        key,
        Subject::new("mailto:push@example.com").unwrap(),
    )
    .lasting(Duration::from_secs(case.lifetime % 100_000));
    let ttl = Duration::from_secs(case.ttl % (MOST_TTL * 2));
    let mut message = match &case.payload {
        Some(payload) => Message::new(payload, ttl),
        None => Message::wake(ttl),
    }
    .with_urgency(Urgency::ALL[usize::from(case.urgency) % Urgency::ALL.len()])
    .padded(case.padding);
    if let Some(topic) = case.topic.as_deref().map(Topic::new) {
        match topic {
            Ok(topic) => {
                assert!(topic.as_str().len() <= MOST_TOPIC_CHARS);
                message = message.with_topic(topic);
            }
            Err(error) => assert_eq!(error.kind(), "topic"),
        }
    }
    let written = match poll_once(sender.request(&to, &message)) {
        Poll::Ready(written) => written,
        Poll::Pending => panic!("the fakes waited, and they never do"),
    };
    let Ok(request) = written else {
        return;
    };
    let names: Vec<&str> = request
        .headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names.first(), Some(&"TTL"));
    assert_eq!(names.get(1), Some(&"Urgency"));
    assert_eq!(names.last(), Some(&"Authorization"));
    assert_eq!(
        names.contains(&"Content-Encoding"),
        case.payload.is_some(),
        "{names:?}"
    );
    assert_eq!(names.contains(&"Topic"), message.topic().is_some());
    assert!(ttl.as_secs() <= MOST_TTL);
    assert_eq!(request.url.expose().as_str(), to.endpoint().expose());
    // The token is a bearer's credential, and the request shows it as one.
    assert!(!format!("{request:?}").contains("eyJ"));
});
