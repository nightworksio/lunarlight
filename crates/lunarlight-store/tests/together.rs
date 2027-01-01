//! A batch of writes as a caller makes it that writes them one after
//! another where its store makes none together.

#[cfg(test)]
mod made {
    use lunarlight_store::{StoreError, Together, Write};
    use lunarlight_testkit::{FakeKv, LaggingKv, answered};

    /// Two keys that are set where neither is there.
    fn both() -> Vec<Write> {
        ["a", "b"]
            .map(|name| Write::Set {
                key: vec![name.to_owned()],
                value: b"1".to_vec(),
                expected: None,
            })
            .to_vec()
    }

    #[test]
    fn a_batch_a_store_does_not_take_is_told_from_one_that_was_not_made() {
        let kv = FakeKv::default();
        let made = || answered(Together::made(&kv, both())).unwrap();
        assert_eq!(made(), Ok(Some(true)));
        assert_eq!(made(), Ok(Some(false)));
        // A store that went away may have kept them, which is no refusal.
        let away = StoreError::unavailable("no answer in 5s");
        kv.fail_next(away.clone());
        assert_eq!(made(), Err(away));
        // One that makes no writes together refuses them.
        let apart = answered(Together::made(&LaggingKv::new(0), both()));
        assert_eq!(apart.unwrap(), Ok(None));
    }
}
