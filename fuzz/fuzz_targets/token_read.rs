//! `lunarlight_token`'s `Keys::read` refuses every token nobody signed, and
//! a token it mints reads back as it was minted, and neither ever stops the
//! process.
//!
//! The text presented, the purpose expected, the time and the leeway are
//! the fuzzer's. The keys are not: an HMAC key and an Ed25519 key it never
//! holds the means to sign with, so a text of its own that reads is a
//! forgery, and a finding. What a token is minted with is the fuzzer's too,
//! its purpose, how long it lasts, its subject, its issuer, whom it is for,
//! its nonce and the time, and a token minted that does not read back, or
//! reads as something else, is a finding.
//!
//! Each signature is made and checked through the pure implementation of
//! the ports, which answers at once, so each answer is ready the first time
//! it is polled.

#![no_main]

use std::future::Future;
use std::task::Poll;
use std::time::Duration;

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::{PrivateKey, PublicKey, SharedKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_port::poll_once;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeClock, FakeRandom};
use lunarlight_token::{Expect, Hash, Keys, Mint, Signing};

// RFC 8037's Ed25519 key of appendix A, which is no credential, is read from
// crypto's fixtures, which keep every published key a scanner of secrets
// would take for a leaked one.

/// The key's private half: its PKCS#8 in the armour the fixture leaves out.
const ED25519: &str = concat!(
    "-----BEGIN PRIVATE KEY-----\n",
    include_str!("../../crates/lunarlight-crypto/fixtures/rfc8037-a-pkcs8.b64"),
    "-----END PRIVATE KEY-----\n",
);

/// The key's public half.
const ED25519_PUBLIC: &str =
    include_str!("../../crates/lunarlight-crypto/fixtures/rfc8037-a-spki.pem");

#[derive(Debug, Arbitrary)]
struct Case {
    presented: String,
    expected: String,
    now: i64,
    nanos: i32,
    leeway: u64,
    minted: Minted,
}

#[derive(Debug, Arbitrary)]
struct Minted {
    ed25519: bool,
    purpose: String,
    lasts: u64,
    subject: Option<String>,
    issuer: Option<String>,
    audience: Option<String>,
    nonce: Vec<u8>,
}

/// What `future` answers when it is polled once. One that waits is a
/// finding: nothing here waits for anything.
fn at_once<T>(future: impl Future<Output = T>) -> T {
    match poll_once(future) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("the crypto waited, and the pure one never does"),
    }
}

fuzz_target!(|case: Case| {
    let shared = SharedKey::new(Secret::new(vec![7; 32])).expect("32 bytes are a key");
    let private =
        PrivateKey::from_pem(&Secret::new(ED25519.to_owned())).expect("RFC 8037's key reads");
    let public = PublicKey::from_pem(ED25519_PUBLIC).expect("its public half reads");
    let keys = Keys::new()
        .hmac("k1", shared.clone())
        .and_then(|keys| keys.ed25519("e1", public))
        .expect("two ids are two keys");
    let signing = if case.minted.ed25519 {
        Signing::ed25519("e1", private)
    } else {
        Signing::hmac("k1", shared)
    }
    .expect("the key signs");

    let now = Timestamp::new(case.now, case.nanos).unwrap_or(Timestamp::UNIX_EPOCH);
    let clock = FakeClock::at(now);
    let crypto = RustCrypto::new(FakeRandom::seeded(1));
    let expect = Expect::new(&case.expected).leeway(Duration::from_secs(case.leeway));

    match at_once(keys.read(&crypto, &clock, &case.presented, &expect)) {
        Ok(_) => panic!("a token nobody signed was read: {:?}", case.presented),
        Err(refused) => drop((refused.kind(), refused.to_string())),
    }

    let mut asked = Mint::new(&case.minted.purpose, Duration::from_secs(case.minted.lasts));
    if let Some(subject) = &case.minted.subject {
        asked = asked.subject(subject);
    }
    if let Some(issuer) = &case.minted.issuer {
        asked = asked.issuer(issuer);
    }
    if let Some(audience) = &case.minted.audience {
        asked = asked.audience(audience);
    }
    let random = FakeRandom::of(case.minted.nonce.clone());
    let minted = match at_once(signing.mint(&crypto, &random, &clock, &asked)) {
        Ok(minted) => minted,
        Err(refused) => return drop((refused.kind(), refused.to_string())),
    };
    let token = minted.token().expose();
    assert_eq!(&Hash::of(token), minted.hash());
    assert_eq!(Hash::read(&minted.hash().to_string()), Ok(*minted.hash()));

    let mut mine = Expect::new(&case.minted.purpose);
    if let Some(audience) = &case.minted.audience {
        mine = mine.audience(audience);
    }
    let claims = at_once(keys.read(&crypto, &clock, token, &mine))
        .unwrap_or_else(|refused| panic!("{token} was minted and not read: {refused}"));
    assert_eq!(claims.purpose(), case.minted.purpose);
    assert_eq!(claims.subject(), case.minted.subject.as_deref());
    assert_eq!(claims.issuer(), case.minted.issuer.as_deref());
    assert_eq!(claims.issued(), minted.issued());
    assert_eq!(claims.expires(), minted.expires());
    assert_eq!(claims.hash(), minted.hash());
});
