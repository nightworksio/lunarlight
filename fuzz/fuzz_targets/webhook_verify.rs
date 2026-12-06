//! `lunarlight_webhook::verify` refuses a delivery nobody signed, for every
//! vendor of the catalogue, and never stops the process.
//!
//! The headers, the body, the key and the time are all the fuzzer's, and so
//! is the address the delivery was sent to, where it gives one. It holds a
//! key and never the means to sign with it, so a delivery it writes that is
//! taken as signed is a forgery, and a finding. One that is taken as a token
//! presented is not: a token is sent as it is, and the fuzzer wrote both the
//! key and the header it came in.

#![no_main]

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_http::Headers;
use lunarlight_secret::Secret;
use lunarlight_webhook::{Key, Keys, ProofKind, Sent, vendors, verify, verify_sent};

/// More headers than a delivery of any vendor carries.
const MOST_HEADERS: usize = 16;

#[derive(Debug, Arbitrary)]
struct Delivery {
    headers: Vec<(String, String)>,
    key: String,
    key_id: Option<String>,
    sent: Option<(String, String)>,
    now: i64,
    body: Vec<u8>,
}

fuzz_target!(|delivery: Delivery| {
    let headers = Headers::received(
        delivery
            .headers
            .iter()
            .take(MOST_HEADERS)
            .map(|(name, value)| (name.as_str(), value.as_str())),
    );
    let key = Key::new(Secret::new(delivery.key.as_str()));
    let key = match &delivery.key_id {
        Some(id) => key.with_id(id.as_str()),
        None => key,
    };
    let keys: Keys = [key].into_iter().collect();
    let now = Timestamp::from_second(delivery.now).unwrap_or(Timestamp::UNIX_EPOCH);
    for scheme in vendors::ALL {
        let answer = match &delivery.sent {
            Some((method, url)) => verify_sent(
                scheme,
                Sent::new(method, url),
                &headers,
                &delivery.body,
                &keys,
                now,
            ),
            None => verify(scheme, &headers, &delivery.body, &keys, now),
        };
        match answer {
            Ok(verified) => assert_eq!(
                verified.proof(),
                ProofKind::Presented,
                "{} took a signature nobody made",
                scheme.name()
            ),
            Err(refused) => drop((refused.kind(), refused.to_string())),
        }
    }
});
