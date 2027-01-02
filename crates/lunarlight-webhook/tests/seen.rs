//! A delivery is accepted once, whatever the store it is remembered in.

#[cfg(test)]
mod seen {
    use std::sync::Arc;
    use std::time::Duration;

    use hmac::{Hmac, KeyInit, Mac};
    use jiff::Timestamp;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::Headers;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::hex;
    use lunarlight_testkit::{FakeSeen, StoppedClock, answered};
    use lunarlight_webhook::{
        DynSeen, Encoding, Hash, Key, Keys, Scheme, Seen, SeenError, Verified, VerifyError, verify,
    };
    use sha2::Sha256;

    const KEY: &str = "an invented signing secret";

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).unwrap()
    }

    fn verified(scheme: &Scheme<'_>, value: String, body: &str) -> Verified {
        let headers = Headers::received([("Acme", value)]);
        let keys: Keys = [Key::new(Secret::new(KEY))].into_iter().collect();
        let verifier = RustCrypto::verifying();
        answered(verify(
            &verifier,
            scheme,
            &headers,
            body.as_bytes(),
            &keys,
            &StoppedClock::at(at(0)),
        ))
        .unwrap()
        .unwrap()
    }

    /// A delivery signed at the epoch, which is accepted for five minutes.
    fn delivery(body: &str) -> Verified {
        let mac = <Hmac<Sha256> as KeyInit>::new_from_slice(KEY.as_bytes()).unwrap();
        let signature = mac.chain_update(format!("0.{body}")).finalize();
        let hex = hex(&signature.into_bytes());
        verified(&Scheme::stamped("Acme"), format!("t=0,v1={hex}"), body)
    }

    #[test]
    fn a_delivery_is_accepted_once() {
        let seen = FakeSeen::default();
        let one = delivery("one");
        assert_eq!(
            answered(one.clone().once(&seen, at(10))).unwrap(),
            Ok(one.clone())
        );
        assert_eq!(
            answered(one.once(&seen, at(10))).unwrap(),
            Err(VerifyError::Replayed)
        );
        let other = delivery("other");
        assert_eq!(
            answered(other.clone().once(&seen, at(10))).unwrap(),
            Ok(other)
        );
    }

    #[test]
    fn it_is_remembered_for_as_long_as_its_time_is_accepted() {
        for (until, last) in [(10, 300), (900, 900)] {
            let clock = StoppedClock::default();
            let seen = FakeSeen::new(&clock);
            let once = || answered(delivery("one").once(&seen, at(until))).unwrap();
            assert!(once().is_ok());
            clock.set(at(last));
            assert_eq!(once(), Err(VerifyError::Replayed), "{until}");
            clock.advance(Duration::from_secs(1));
            assert!(once().is_ok(), "{until}");
        }
    }

    #[test]
    fn a_signed_time_says_until_when_it_is_accepted() {
        assert_eq!(delivery("one").until(), Some(at(300)));
        let mac = <Hmac<Sha256> as KeyInit>::new_from_slice(KEY.as_bytes()).unwrap();
        let signature = mac.chain_update("one").finalize().into_bytes();
        let untimed = verified(
            &Scheme::body("Acme", "", Hash::Sha256, Encoding::Hex),
            hex(&signature),
            "one",
        );
        assert_eq!(untimed.until(), None);
    }

    #[test]
    fn what_may_be_a_replay_is_not_accepted() {
        let seen = FakeSeen::default();
        seen.fail_next(SeenError::new("it is full"));
        assert_eq!(
            answered(delivery("one").once(&seen, at(10))).unwrap(),
            Err(VerifyError::Unkept {
                reason: SeenError::new("it is full")
            })
        );
        let unsigned = verified(&Scheme::token("Acme"), KEY.to_owned(), "one");
        assert_eq!(
            answered(unsigned.once(&seen, at(10))).unwrap(),
            Err(VerifyError::Unidentified)
        );
    }

    #[test]
    fn a_delivery_released_is_accepted_again() {
        let seen = FakeSeen::default();
        let one = delivery("one");
        let accepted = answered(one.clone().once(&seen, at(10))).unwrap().unwrap();
        answered(accepted.release(&seen)).unwrap().unwrap();
        assert_eq!(
            answered(one.clone().once(&seen, at(10))).unwrap(),
            Ok(one.clone())
        );
        assert_eq!(
            answered(one.once(&seen, at(10))).unwrap(),
            Err(VerifyError::Replayed)
        );
    }

    #[test]
    fn a_release_the_store_fails_says_so_and_one_of_no_id_asks_nothing() {
        let seen = FakeSeen::default();
        let one = delivery("one");
        let accepted = answered(one.clone().once(&seen, at(10))).unwrap().unwrap();
        seen.fail_next(SeenError::new("it is gone"));
        assert_eq!(
            answered(accepted.release(&seen)).unwrap(),
            Err(SeenError::new("it is gone"))
        );
        assert_eq!(
            answered(one.once(&seen, at(10))).unwrap(),
            Err(VerifyError::Replayed)
        );
        // A store told to fail its next call fails no release of a
        // delivery that names no id, which never asks it.
        let unsigned = verified(&Scheme::token("Acme"), KEY.to_owned(), "one");
        seen.fail_next(SeenError::new("it is gone"));
        assert_eq!(answered(unsigned.release(&seen)).unwrap(), Ok(()));
        assert_eq!(
            answered(delivery("two").once(&seen, at(10))).unwrap(),
            Err(VerifyError::Unkept {
                reason: SeenError::new("it is gone")
            })
        );
    }

    /// That `form` accepts a delivery `store` has not seen, and that `store`
    /// then has: a form that answered without asking would fail one of the two.
    fn remembers_as(form: impl Seen, store: &FakeSeen) {
        let one = || delivery("one");
        assert_eq!(answered(one().once(&form, at(10))).unwrap(), Ok(one()));
        assert_eq!(
            answered(one().once(store, at(10))).unwrap(),
            Err(VerifyError::Replayed)
        );
        // Released through the form, it is forgotten by the store.
        answered(one().release(&form)).unwrap().unwrap();
        assert_eq!(answered(one().once(store, at(10))).unwrap(), Ok(one()));
    }

    #[test]
    fn every_form_of_a_store_remembers_as_the_store_itself() {
        let store = Arc::new(FakeSeen::default());
        remembers_as(&*store as &dyn DynSeen, &store);
        let store = Arc::new(FakeSeen::default());
        let boxed: Box<dyn DynSeen + Send + '_> = Box::new(&*store);
        remembers_as(boxed, &store);
        let store = Arc::new(FakeSeen::default());
        let shared: Arc<dyn DynSeen + Send> = Arc::clone(&store) as _;
        remembers_as(shared, &store);
    }
}
