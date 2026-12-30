//! The application every host is held to, `lunarlight_moth::conformance`,
//! as one module for every runtime, which `tests/node.mjs` serves in Node and
//! `tests/workerd.mjs` inside workerd, each asking the shared suite of
//! `vectors/moth/hosts/` over HTTP. Its rate limit's buckets and the keys of
//! its receipts are kept in the memory of the isolate or the process, which
//! is one in each test.
//!
//! Beside it are what this host adds: `/region` answers the variable
//! `REGION` handed in, and `/token` how long the secret `TOKEN` is; and the
//! job an answer wakes and the work after it, as `conformance::waking` adds
//! them. It reads a body within five seconds rather than the minute the
//! shared application gives one, so that the test of a body that trickles in
//! past that time ends soon.
//!
//! Its build is `async`, and waits a turn before it answers, as one that asks
//! a provider for its metadata first waits for the answer: so each test
//! serves a module whose build waited.
//!
//! Where `serve!` is written, a module of each crate it reaches the runtime
//! through stands empty in that crate's name, so a path to one that is not
//! the macro's own reaches nothing and the example does not build: so it is
//! proved to serve from a crate that names none of them as a dependency.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod module {
    use std::error::Error;
    use std::time::Duration;

    use lunarlight_moth::conformance;
    use lunarlight_moth_fetch::{Console, Fetch, Ports, SystemClock, SystemRandom, serve};
    use lunarlight_store::{Limiter, MemoryKv, Once};
    use lunarlight_testkit::a_turn;

    // Each empty, in the name of a crate `serve!` reaches the runtime
    // through, as the example's documentation says.
    mod wasm_bindgen {}
    mod wasm_bindgen_futures {}
    mod js_sys {}
    mod web_sys {}

    async fn build(ports: &Ports) -> Result<Fetch<()>, Box<dyn Error>> {
        a_turn().await;
        let limits = vec!["limits".to_owned()];
        let limiter = Limiter::new(MemoryKv::new(), SystemClock, limits);
        let receipts = vec!["receipts".to_owned()];
        let once = Once::new(MemoryKv::new(), SystemClock, SystemRandom, receipts);
        let region = ports.var("REGION")?;
        let token = ports.secret("TOKEN")?;
        let length = token.expose().len().to_string();
        let app = conformance::reading_within(limiter, once, Duration::from_secs(5))?;
        let app = conformance::later(app)?;
        let app = conformance::streaming(app)?
            .get("/region", move || {
                let region = region.clone();
                async move { region }
            })?
            .get("/token", move || {
                let length = length.clone();
                async move { length }
            })?;
        let app = conformance::waking(app)?.log(Console);
        Ok(Fetch::new(app).held(Duration::from_secs(60)))
    }

    serve!(build);
}
