//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Spin component, which `tests/conformance.mjs` serves in Spin and
//! asks the shared suite of `vectors/moth/hosts/` over HTTP. Its rate
//! limit's buckets and the keys of its receipts are kept in Spin's own
//! key-value store, `default`, and the files it serves in the bucket `notes`
//! at the endpoint its environment names, the script's stand-in for S3.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::convert::Infallible;
    use std::error::Error;
    use std::future::{Ready, ready};

    use lunarlight_clock::SystemClock;
    use lunarlight_egress::{Outward, Policy};
    use lunarlight_files_s3::{Bucket, Credentials};
    use lunarlight_moth::{App, conformance};
    use lunarlight_moth_files::conformance::serving;
    use lunarlight_moth_spin::{Backend, Config, Host};
    use lunarlight_rand::SystemRandom;
    use lunarlight_secret::Secret;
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
        let app = conformance::later(app)?;
        let given = wasip2::cli::environment::get_environment();
        let var = |name: &str| {
            let given = given.iter().find(|(named, _)| named == name);
            given.map(|(_, value)| value.clone())
        };
        // The stand-in is on the machine's own loopback, and its key opens
        // nothing else.
        let http = host.egress(Policy::STANDARD.outward(Outward::InternalAllowed))?;
        let keys = Credentials::new(Secret::new("conformance"), Secret::new("conformance"));
        let app = serving(
            app,
            host.files(&Bucket::configured("notes", var)?, keys, http)?,
        )?;
        Ok(app.log(host.log()))
    }

    lunarlight_moth_spin::export!(app, config);
}
