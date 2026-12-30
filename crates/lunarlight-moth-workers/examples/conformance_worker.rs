//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Worker, which `tests/conformance.mjs` runs inside workerd and asks
//! the shared suite of `vectors/moth/hosts/` over HTTP. Its rate limit's
//! buckets and the keys of its receipts are kept in the D1 database `DB`, and
//! the files it serves in the R2 bucket `FILES`. Beside it are the job an
//! answer wakes and the work after it, as `conformance::waking` adds them.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::sync::Arc;

    use lunarlight_moth::conformance;
    use lunarlight_moth_files::conformance::serving;
    use lunarlight_moth_workers::{Console, Env, SystemClock, Worker, serve};
    use lunarlight_rand::SystemRandom;
    use lunarlight_store::{Limiter, Once, SqlKv};

    fn build(env: &Env) -> Result<Worker<()>, Box<dyn Error>> {
        let kv = Arc::new(SqlKv::new(Arc::new(env.d1("DB")?), "kept"));
        let laid = Arc::clone(&kv);
        let limits = vec!["limits".to_owned()];
        let limiter = Limiter::new(Arc::clone(&kv), SystemClock, limits);
        let once = Once::new(kv, SystemClock, SystemRandom, vec!["receipts".to_owned()]);
        let app = conformance::streaming(conformance::application(limiter, once)?)?;
        let app = conformance::waking(serving(app, env.r2("FILES")?)?)?
            .log(Console)
            .starting("the store's table", async move { laid.lay_out().await });
        Ok(Worker::new(app))
    }

    serve!(build);
}
