//! `lunarlight_crypto::x509` reads any certificate revocation list, or
//! refuses it as `unreadable_list`, and holds any certificate to it, and
//! never stops the process: a list is fetched from wherever a certificate
//! says it is.
//!
//! The verifier takes every signature, so a list answers wherever its
//! bytes let it. The certificate is held to the one list, as the only one
//! below a root that is itself: it is let through only where the list
//! answers for it and does not name it.

#![no_main]

use std::future::{Future, ready};

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::x509::{Certificate, ChainError, Check, RevocationList, X509Error};
use lunarlight_crypto::{Algorithm, CryptoError, Verifier, VerifyingKey};
use lunarlight_testkit::answered;

/// A verifier that takes every signature.
struct Yes;

impl Verifier for Yes {
    fn verify(
        &self,
        _: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        _: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Ok(true))
    }
}

#[derive(Debug, Arbitrary)]
struct Case {
    list: Vec<u8>,
    certificate: Vec<u8>,
    root: Vec<u8>,
    now: i32,
}

fuzz_target!(|case: Case| {
    let certificate = Certificate::read(&case.certificate);
    if let Ok(certificate) = &certificate {
        for point in certificate.revocation_points() {
            assert!(!point.is_empty() && point.bytes().all(|byte| byte.is_ascii_graphic()));
        }
    }
    let list = match RevocationList::read(&case.list) {
        Ok(list) => list,
        Err(error) => return assert_eq!(error, X509Error::UnreadableList),
    };
    let (Ok(certificate), Ok(root)) = (certificate, Certificate::read(&case.root)) else {
        return;
    };
    let now = Timestamp::from_second(i64::from(case.now)).expect("a moment");
    let (chain, roots, lists) = ([certificate], [root], [list]);
    let plain = answered(Check::new(&roots, now).verify(&Yes, &chain)).expect("nothing waits");
    let check = Check::new(&roots, now).against(&lists);
    let held = answered(check.verify(&Yes, &chain)).expect("nothing waits");
    match held {
        Ok(()) => {
            assert_eq!(plain, Ok(()));
            assert!(lists[0].holds_at(now) && lists[0].understood());
            assert!(!lists[0].names(&chain[0]));
        }
        Err(ChainError::Revoked) => assert!(lists[0].names(&chain[0])),
        Err(ChainError::RevocationUnknown) => assert_eq!(plain, Ok(())),
        Err(other) => assert_eq!(plain, Err(other)),
    }
});
