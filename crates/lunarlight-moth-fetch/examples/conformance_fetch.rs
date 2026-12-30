//! The application every host is held to, `lunarlight_moth::conformance`,
//! as one module for every runtime, which `tests/node.mjs` serves in Node and
//! `tests/workerd.mjs` inside workerd, each asking the shared suite of
//! `vectors/moth/hosts/` over HTTP. Its rate limit's buckets and the keys of
//! its receipts are kept in the memory of the isolate or the process, which
//! is one in each test.
//!
//! Beside it are what this host adds: `/region` answers the variable
//! `REGION` handed in, `/token` how long the secret `TOKEN` is, and `POST
//! /wake` wakes the job `tick` at the instant its query names, which writes
//! `ticked` to the console as it runs.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod module {
    use std::error::Error;
    use std::sync::Arc;
    use std::time::Duration;

    use lunarlight_moth::{Fired, Query, Refusal, Response, Wake, conformance};
    use lunarlight_moth_fetch::{Console, Fetch, Ports, SystemClock, SystemRandom, serve};
    use lunarlight_moth_fetch_handler::instant;
    use lunarlight_schedule::Interval;
    use lunarlight_store::{Limiter, MemoryKv, Once};

    /// The job an answer wakes, which says it ran.
    async fn tick(_: Arc<()>, fired: Fired) -> Result<(), std::io::Error> {
        fired.logger().info("ticked");
        Ok(())
    }

    /// An answer that wakes `tick` at the instant its query names in
    /// milliseconds since the epoch.
    async fn wake(query: Query) -> Result<Response, Refusal> {
        let at: f64 = query.parse("at")?;
        let at = instant(at).ok_or_else(|| Refusal::Unreadable {
            name: "at".to_owned(),
        })?;
        let mut answer = Response::new(b"woken".to_vec());
        Wake::at("tick", at).on(&mut answer);
        Ok(answer)
    }

    fn build(ports: &Ports) -> Result<Fetch<()>, Box<dyn Error>> {
        let limits = vec!["limits".to_owned()];
        let limiter = Limiter::new(MemoryKv::new(), SystemClock, limits);
        let receipts = vec!["receipts".to_owned()];
        let once = Once::new(MemoryKv::new(), SystemClock, SystemRandom, receipts);
        let region = ports.var("REGION")?;
        let token = ports.secret("TOKEN")?;
        let length = token.expose().len().to_string();
        let app = conformance::streaming(conformance::application(limiter, once)?)?
            .get("/region", move || {
                let region = region.clone();
                async move { region }
            })?
            .get("/token", move || {
                let length = length.clone();
                async move { length }
            })?
            .post("/wake", wake)?
            .schedule("tick", Interval::minutes(60)?, tick)?
            .log(Console);
        Ok(Fetch::new(app).held(Duration::from_secs(60)))
    }

    serve!(build);
}
