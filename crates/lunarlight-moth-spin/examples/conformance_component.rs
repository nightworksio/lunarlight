//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Spin component, which `tests/conformance.mjs` serves in Spin and
//! asks the shared suite of `vectors/moth/hosts/` over HTTP. Its rate
//! limit's buckets are kept in Spin's own key-value store, `default`.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::error::Error;

    use lunarlight_clock::SystemClock;
    use lunarlight_moth::{App, conformance};
    use lunarlight_moth_spin::Host;
    use lunarlight_store::Limiter;

    fn app(host: &Host) -> Result<App<()>, Box<dyn Error>> {
        let limiter = Limiter::new(host.kv("default")?, SystemClock, vec!["limits".to_owned()]);
        Ok(conformance::application(limiter)?.log(host.log()))
    }

    lunarlight_moth_spin::export!(app);
}
