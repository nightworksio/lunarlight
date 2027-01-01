//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Worker, which `tests/conformance.mjs` runs inside workerd and asks
//! the shared suite of `vectors/moth/hosts/` over HTTP. Its rate limit's
//! buckets and the keys of its receipts are kept in the D1 database `DB`, and
//! the files it serves in the R2 bucket `FILES`. Beside it are the job an
//! answer wakes and the work after it, as `conformance::waking` adds them.
//! It reads a body within five seconds rather than the minute the shared
//! application gives one, so that the test of a body that trickles in past
//! that time ends soon.
//!
//! Its build is `async`, and waits [`BUILT`] before it answers, as one that
//! asks a provider for its metadata first waits for the answer: so the test
//! serves a Worker whose build waited, through every event the suite sends, and
//! several requests may come while it does. `POST /turned` is let through one
//! at a time, by a gate all its requests share, and answers the place it came
//! in and the place it was let through in.
//!
//! Where `serve!` is written, a module of each crate it reaches the runtime
//! through stands empty in that crate's name, so a path to one that is not
//! the macro's own reaches nothing and the example does not build: so it is
//! proved to serve from a crate that names none of them as a dependency.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::num::NonZeroUsize;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use lunarlight_clock::SystemClock;
    use lunarlight_clock::Timer as _;
    use lunarlight_egress_fetch::FetchTimer;
    use lunarlight_moth::{Held, conformance};
    use lunarlight_moth_files::conformance::serving;
    use lunarlight_moth_workers::{Console, Env, Worker, serve};
    use lunarlight_pace::Gate;
    use lunarlight_rand::SystemRandom;
    use lunarlight_store::{Limiter, Once, SqlKv};
    use lunarlight_testkit::a_turn;

    // Each empty, in the name of a crate `serve!` reaches the runtime
    // through, as the example's documentation says.
    mod wasm_bindgen {}
    mod wasm_bindgen_futures {}
    mod js_sys {}
    mod web_sys {}

    /// How long the build waits, so that several requests come while it does.
    const BUILT: Duration = Duration::from_millis(400);

    /// How long a request to `/turned` holds the one turn there is.
    const TURN: Duration = Duration::from_millis(100);

    async fn build(env: &Env) -> Result<Worker<(), Held>, Box<dyn Error>> {
        a_turn().await;
        FetchTimer.sleep(BUILT).await;
        let kv = Arc::new(SqlKv::new(Arc::new(env.d1("DB")?), "kept"));
        let laid = Arc::clone(&kv);
        let limits = vec!["limits".to_owned()];
        let limiter = Limiter::new(Arc::clone(&kv), SystemClock, limits);
        let once = Once::new(kv, SystemClock, SystemRandom, vec!["receipts".to_owned()]);
        let app = conformance::reading_within(limiter, once, Duration::from_secs(5))?;
        let gate = Arc::new(Gate::new(NonZeroUsize::MIN));
        let (came, turns) = (AtomicU32::new(0), Arc::new(AtomicU32::new(0)));
        let app = conformance::later(conformance::streaming(app)?)?.post("/turned", move || {
            let came = came.fetch_add(1, Ordering::Relaxed);
            let (gate, turns) = (Arc::clone(&gate), Arc::clone(&turns));
            async move {
                let _inside = gate.enter().await;
                let turn = turns.fetch_add(1, Ordering::Relaxed);
                FetchTimer.sleep(TURN).await;
                format!("{came} {turn}")
            }
        })?;
        let app = conformance::waking(serving(app, env.r2("FILES")?)?)?
            .log(Console)
            .starting("the store's table", async move { laid.lay_out().await });
        Ok(Worker::new(conformance::holding(app)?))
    }

    serve!(build);
}
