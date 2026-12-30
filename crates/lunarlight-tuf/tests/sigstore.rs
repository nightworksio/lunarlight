//! Sigstore's own repository, as it was recorded: `fixtures/README.md` says
//! where it is from. Nothing here asks the live one.

#[cfg(test)]
mod recorded {
    use lunarlight_cassette::{Cassette, Limits, Replay};
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_sigstore::TrustedRoot;
    use lunarlight_testkit::{FakeKv, answered};
    use lunarlight_tuf::{Client, Error, File, Kind, Repository};

    const AT: &str = "https://tuf-repo-cdn.sigstore.dev";
    const FIRST: &[u8] = include_bytes!("fixtures/12.root.json");
    const ELEVENTH: &[u8] = include_bytes!("fixtures/11.root.json");
    const ANSWERS: &str = include_str!("fixtures/sigstore.cassette");

    /// The moment of the recording.
    const THEN: &str = "2026-12-27T13:12:45Z";

    fn repository(first: &[u8]) -> Result<Repository, Error> {
        Repository::new(AT, &format!("{AT}/targets"), first)
    }

    fn replay() -> Replay {
        Replay::new(Cassette::from_json(ANSWERS, Limits::new()).unwrap()).in_order()
    }

    #[test]
    fn the_trusted_root_and_npms_keys_are_read() {
        let (http, store) = (replay(), FakeKv::default());
        let sigstore = repository(FIRST).unwrap();
        let client = Client::new(sigstore, &http, &store, RustCrypto::verifying());
        let renewed = answered(client.renew(THEN.parse().unwrap())).unwrap();
        let renewed = renewed.unwrap();

        // In the targets file of the root.
        let trusted = answered(renewed.target("trusted_root.json")).unwrap();
        assert!(TrustedRoot::from_json(&trusted.unwrap()).is_ok());

        // In the file of a role that one trusts with npm's paths.
        let keys = answered(renewed.target("registry.npmjs.org/keys.json")).unwrap();
        let keys = String::from_utf8(keys.unwrap()).unwrap();
        assert!(keys.contains("npm:signatures"));
        http.finish().unwrap();
    }

    /// The timestamp is signed anew each few days, so whoever is kept from a
    /// new one knows it soon.
    #[test]
    fn the_recording_is_a_freeze_once_its_timestamp_expired() {
        let http = replay();
        let sigstore = repository(FIRST).unwrap();
        let client = Client::new(sigstore, &http, FakeKv::default(), RustCrypto::verifying());
        let later = "2027-01-02T13:19:45Z".parse().unwrap();
        let error = answered(client.renew(later)).unwrap().unwrap_err();
        assert_eq!(error.file(), Some(File::Timestamp));
        assert_eq!(error.reason(), Kind::Freeze);
        assert!(http.finish().is_err(), "nothing after it is asked for");
    }

    /// The eleventh lists a key under an id that is not its hash, which the
    /// specification takes (TAP 12), and a repository held to the older
    /// rule does not.
    #[test]
    fn a_root_before_the_twelfth_is_refused_for_a_keys_id_where_ids_are_hashed() {
        assert!(repository(ELEVENTH).is_ok());
        let error = repository(ELEVENTH)
            .and_then(Repository::only_hashed_key_ids)
            .unwrap_err();
        assert_eq!(error.file(), Some(File::Root));
        assert_eq!(error.reason(), Kind::KeyId);
        assert!(
            repository(FIRST)
                .and_then(Repository::only_hashed_key_ids)
                .is_ok()
        );
    }
}
