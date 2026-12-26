//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Compute service, which `tests/conformance.mjs` serves in Viceroy
//! and asks the shared suite of `vectors/moth/hosts/` over HTTP. Its rate
//! limit's buckets and the keys of its receipts are kept in the KV store
//! `moth-test`, which `tests/viceroy.toml` links it to.

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod service {
    use std::error::Error;

    use lunarlight_moth::{App, conformance};
    use lunarlight_moth_fastly::kv::{Fastly, FastlyKv};
    use lunarlight_moth_fastly::{SystemClock, SystemRandom, serve};
    use lunarlight_store::{Limiter, Once};

    /// The application, its buckets and its receipts' keys in the KV store.
    fn application() -> Result<App<()>, Box<dyn Error>> {
        let kv = || -> Result<_, Box<dyn Error>> {
            let store = Fastly::open("moth-test")?;
            Ok(FastlyKv::overwrite_protection_unproven(store, SystemRandom))
        };
        let limiter = Limiter::new(kv()?, SystemClock, vec!["limits".to_owned()]);
        let receipts = vec!["receipts".to_owned()];
        let once = Once::new(kv()?, SystemClock, SystemRandom, receipts);
        let app = conformance::application(limiter, once)?;
        Ok(conformance::streaming(app)?)
    }

    /// Answers the request this run was started for.
    pub fn run() {
        serve(application);
    }
}

fn main() {
    #[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
    service::run();
}
