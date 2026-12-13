//! `lunarlight_webhook::verify` refuses a delivery nobody signed, for every
//! vendor of the catalogue, and never stops the process.
//!
//! The headers, the body, the key and the time are all the fuzzer's, and so
//! is the address the delivery was sent to, where it gives one. It holds a
//! key and never the means to sign with it, so a delivery it writes that is
//! taken as signed is a forgery, and a finding. One that is taken as a token
//! presented is not: a token is sent as it is, and the fuzzer wrote both the
//! key and the header it came in.
//!
//! The token it writes is held to ID token rules too, and to a bearer
//! token's, screened with no key and then checked with the keys it wrote:
//! an ID token is signed with a private key alone, so one the check takes
//! is a forgery, and a finding. The screen and the check refuse it, each
//! for a reason it can say.
//!
//! Each signature is checked through the pure implementation of the ports,
//! which answers at once, so each answer is ready the first time it is
//! polled.

#![no_main]

use std::future::Future;
use std::task::Poll;

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_port::poll_once;
use lunarlight_secret::Secret;
use lunarlight_crypto::JwkSet;
use lunarlight_testkit::FakeClock;
use lunarlight_webhook::openid::Rules;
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
    compact: String,
    jwks: Vec<u8>,
    jwt: bool,
    fewest_rsa_bits: u16,
}

/// What `future` answers when it is polled once. One that waits is a
/// finding: nothing here waits for anything.
fn at_once<T>(future: impl Future<Output = T>) -> T {
    match poll_once(future) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("the verifier waited, and the pure one never does"),
    }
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
    let clock = FakeClock::at(now);
    let verifier = RustCrypto::verifying();
    for scheme in vendors::ALL {
        let answer = match &delivery.sent {
            Some((method, url)) => at_once(verify_sent(
                &verifier,
                scheme,
                Sent::new(method, url),
                &headers,
                &delivery.body,
                &keys,
                &clock,
            )),
            None => at_once(verify(
                &verifier,
                scheme,
                &headers,
                &delivery.body,
                &keys,
                &clock,
            )),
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
    token(&delivery, &clock);
});

/// The token the fuzzer wrote, screened and checked with the keys it wrote.
fn token(delivery: &Delivery, clock: &FakeClock) {
    let (issuer, audience) = ("https://token.actions.example", "https://hooks.example");
    let rules = if delivery.jwt {
        Rules::jwt(issuer, audience)
    } else {
        Rules::new(issuer, audience)
    };
    let rules = rules.fewest_rsa_bits(usize::from(delivery.fewest_rsa_bits));
    match rules.screen(&delivery.compact, clock) {
        Ok(screened) => drop((screened.issuer().len(), format!("{screened:?}"))),
        Err(refused) => drop((refused.kind(), refused.to_string())),
    }
    let Ok(keys) = JwkSet::read(&delivery.jwks) else {
        return;
    };
    let verifier = RustCrypto::verifying();
    match at_once(rules.check(&verifier, &delivery.compact, &keys, clock)) {
        Ok(_) => panic!("a token nobody signed was taken"),
        Err(refused) => drop((refused.kind(), refused.to_string())),
    }
}
