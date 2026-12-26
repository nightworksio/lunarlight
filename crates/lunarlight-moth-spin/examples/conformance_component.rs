//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Spin component, which `tests/conformance.mjs` serves in Spin and
//! asks the shared suite of `vectors/moth/hosts/` over HTTP. Its rate
//! limit's buckets and the keys of its receipts are kept in Spin's own
//! key-value store, `default`.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::convert::Infallible;
    use std::error::Error;
    use std::future::{Ready, ready};

    use lunarlight_clock::SystemClock;
    use lunarlight_moth::{App, conformance};
    use lunarlight_moth_spin::{Backend, Config, Host};
    use lunarlight_rand::SystemRandom;
    use lunarlight_store::{Limiter, Once};

    /// The application keeps nothing in a database, and names Spin's own.
    fn config() -> Ready<Result<Config, Infallible>> {
        ready(Ok(Config::new(Backend::sqlite("default"))))
    }

    fn app(host: &Host) -> Result<App<()>, Box<dyn Error>> {
        let limiter = Limiter::new(host.kv("default")?, SystemClock, vec!["limits".to_owned()]);
        let receipts = vec!["receipts".to_owned()];
        let once = Once::new(host.kv("default")?, SystemClock, SystemRandom, receipts);
        let app = conformance::streaming(conformance::application(limiter, once)?)?;
        Ok(app.log(host.log()))
    }

    lunarlight_moth_spin::export!(app, config);
}
