//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Worker, which `tests/conformance.mjs` runs inside workerd and asks
//! the shared suite of `vectors/moth/hosts/` over HTTP. Its rate limit's
//! buckets and the keys of its receipts are kept in the D1 database `DB`, and
//! the files it serves in the R2 bucket `FILES`. Beside it, `POST /wake`
//! wakes the job `tick` at the instant its query names, which writes
//! `ticked` once it ran.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::sync::Arc;
    use std::time::{Duration, UNIX_EPOCH};

    use lunarlight_moth::{Fired, Query, Refusal, Response, Wake, conformance};
    use lunarlight_moth_files::conformance::serving;
    use lunarlight_moth_workers::{Console, Env, SystemClock, Worker, serve};
    use lunarlight_rand::SystemRandom;
    use lunarlight_schedule::Interval;
    use lunarlight_store::{Limiter, Once, SqlKv};

    /// The job an answer wakes, which says it ran.
    async fn tick(_: Arc<()>, fired: Fired) -> Result<(), std::io::Error> {
        fired.logger().info("ticked");
        Ok(())
    }

    /// An answer that wakes `tick` at the instant its query names in
    /// milliseconds since the epoch.
    async fn wake(query: Query) -> Result<Response, Refusal> {
        let at: u64 = query.parse("at")?;
        let mut answer = Response::new(b"woken".to_vec());
        Wake::at("tick", UNIX_EPOCH + Duration::from_millis(at)).on(&mut answer);
        Ok(answer)
    }

    fn build(env: &Env) -> Result<Worker<()>, Box<dyn Error>> {
        let kv = Arc::new(SqlKv::new(Arc::new(env.d1("DB")?), "kept"));
        let laid = Arc::clone(&kv);
        let limits = vec!["limits".to_owned()];
        let limiter = Limiter::new(Arc::clone(&kv), SystemClock, limits);
        let once = Once::new(kv, SystemClock, SystemRandom, vec!["receipts".to_owned()]);
        let app = conformance::streaming(conformance::application(limiter, once)?)?;
        let app = serving(app, env.r2("FILES")?)?
            .post("/wake", wake)?
            .schedule("tick", Interval::minutes(60)?, tick)?
            .log(Console)
            .starting("the store's table", async move { laid.lay_out().await });
        Ok(Worker::new(app))
    }

    serve!(build);
}
