//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Worker, which `tests/conformance.mjs` runs inside workerd and asks
//! the shared suite of `vectors/moth/hosts/` over HTTP. Its rate limit's
//! buckets are kept in the D1 database `DB`.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::sync::Arc;

    use lunarlight_moth::conformance;
    use lunarlight_moth_workers::{Console, Env, SystemClock, Worker, serve};
    use lunarlight_store::{Limiter, SqlKv};

    fn build(env: &Env) -> Result<Worker<()>, Box<dyn Error>> {
        let kv = Arc::new(SqlKv::new(Arc::new(env.d1("DB")?), "limits"));
        let laid = Arc::clone(&kv);
        let limiter = Limiter::new(kv, SystemClock, vec!["limits".to_owned()]);
        let app = conformance::application(limiter)?
            .log(Console)
            .starting("the limits' table", async move { laid.lay_out().await });
        Ok(Worker::new(app))
    }

    serve!(build);
}
