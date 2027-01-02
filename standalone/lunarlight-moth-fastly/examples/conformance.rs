//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Compute service, which `tests/conformance.mjs` serves in Viceroy
//! and asks the shared suite of `vectors/moth/hosts/` over HTTP. Its rate
//! limit's buckets and the keys of its receipts are kept in the KV store
//! `moth-test`, which `tests/viceroy.toml` links it to, and the files it
//! serves in the bucket `notes` at the endpoint the config store `conformance`
//! names, the script's stand-in for S3.

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod service {
    use std::error::Error;

    use fastly::ConfigStore;
    use lunarlight_clock::SystemClock;
    use lunarlight_egress::{Outward, Policy};
    use lunarlight_moth::{App, conformance};
    use lunarlight_moth_fastly::egress;
    use lunarlight_moth_fastly::files::{Bucket, Credentials, S3Files, S3Objects};
    use lunarlight_moth_fastly::kv::{Fastly, FastlyKv};
    use lunarlight_moth_fastly::serve;
    use lunarlight_moth_files::conformance::serving;
    use lunarlight_rand::SystemRandom;
    use lunarlight_secret::Secret;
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
        let app = conformance::later(conformance::application(limiter, once)?)?;
        let bucket = Bucket {
            name: "notes".to_owned(),
            region: "eu-west-1".to_owned(),
            endpoint: ConfigStore::try_open("conformance")?.try_get("s3")?,
        };
        // The stand-in is on the machine's own loopback, and its key opens
        // nothing else.
        let http = egress::client(Policy::STANDARD.outward(Outward::InternalAllowed))?;
        let keys = Credentials::new(Secret::new("conformance"), Secret::new("conformance"));
        let files = S3Files::new(S3Objects::new(&bucket, keys, http, SystemClock)?);
        serving(conformance::streaming(app)?, files)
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
