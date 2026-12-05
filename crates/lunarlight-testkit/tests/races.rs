//! What is raced for on real threads, where a fake that looks first and writes
//! later is found out.

#[cfg(test)]
mod races {
    use std::sync::Arc;

    use jiff::Timestamp;
    use lunarlight_store::Kv;
    use lunarlight_testkit::{FakeKv, FakeSeen};
    use lunarlight_webhook::Seen;

    const RACERS: usize = 4;
    const ROUNDS: usize = 2_000;

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_delivery_that_arrives_several_times_at_once_is_new_once() {
        let seen = Arc::new(FakeSeen::default());
        let racers = [(); RACERS].map(|()| {
            let seen = Arc::clone(&seen);
            tokio::spawn(async move {
                let mut new = 0;
                for round in 0..ROUNDS {
                    let id = round.to_string();
                    new += usize::from(seen.insert(&id, Timestamp::MAX).await.unwrap());
                }
                new
            })
        });
        let mut new = 0;
        for racer in racers {
            new += racer.await.unwrap();
        }
        assert_eq!(new, ROUNDS);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn no_write_to_a_key_is_lost() {
        let kv = Arc::new(FakeKv::default());
        let racers = [(); RACERS].map(|()| {
            let kv = Arc::clone(&kv);
            tokio::spawn(async move {
                let key = ["count".to_owned()];
                let mut written = 0;
                for _ in 0..ROUNDS {
                    let (mut value, expected) = match kv.get(&key).await.unwrap() {
                        Some(stamped) => (stamped.value, Some(stamped.versionstamp)),
                        None => (Vec::new(), None),
                    };
                    value.extend([0]);
                    let set = kv.set_if(&key, value, expected).await.unwrap();
                    written += usize::from(set.is_some());
                }
                written
            })
        });
        let mut written = 0;
        for racer in racers {
            written += racer.await.unwrap();
        }
        let counted = kv.get(&["count".to_owned()]).await.unwrap().unwrap();
        assert_eq!(counted.value.len(), written);
    }
}
