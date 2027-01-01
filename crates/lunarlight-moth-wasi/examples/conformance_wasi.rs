//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a component of `wasi:http`, which `tests/wasmtime.mjs` serves with
//! `wasmtime serve` and asks the shared suite of `vectors/moth/hosts/` over
//! HTTP. The files it serves are kept in the bucket `notes` at the endpoint
//! its environment names, the script's stand-in for S3.
//!
//! The host names no client, so its rate limit counts nobody and its
//! receipts are refused to a request with a key: their buckets and keys are
//! kept in the instance's memory, which no request finds again.
//!
//! `POST /after` leaves work for after its answer that waits for what never
//! comes, which the host is to cut and say so in its log. `POST /wake` has a
//! job woken, which the host runs at no instant and says so there too.
//!
//! `GET /environment` answers the region the component's environment holds,
//! as `wasi:cli` hands it over. Where the environment sets
//! `CONFORMANCE_BUILD` to `panics`, the build panics before the application
//! starts, quoting a password that its line in the log may not show.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::error::Error;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::SystemTime;

    use http::StatusCode;
    use lunarlight_egress::{Outward, Policy};
    use lunarlight_files_s3::{Bucket, Credentials};
    use lunarlight_moth::{After, App, Response, Then, Wake, conformance};
    use lunarlight_moth_files::conformance::serving;
    use lunarlight_moth_wasi::Host;
    use lunarlight_port::Boxed;
    use lunarlight_secret::{Secret, Secrets};
    use lunarlight_store::{Limiter, MemoryKv, Once};

    /// Whether this instance's request left work for after its answer: an
    /// instance answers one request, so it is that request's alone.
    static LEFT: AtomicBool = AtomicBool::new(false);

    /// The work `POST /after` leaves: a wait for what never comes.
    struct Lingering;

    impl After for Lingering {
        fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
            if !LEFT.load(Ordering::Relaxed) {
                return None;
            }
            Some(Box::pin(std::future::pending::<()>()))
        }
    }

    /// Leaves the work of `Lingering` for after the answer.
    async fn leave() -> StatusCode {
        LEFT.store(true, Ordering::Relaxed);
        StatusCode::ACCEPTED
    }

    /// Wakes a job the host runs at no instant.
    async fn wake() -> Response {
        let mut answer = Response::new(b"woken".to_vec());
        Wake::at("tick", SystemTime::UNIX_EPOCH).on(&mut answer);
        answer
    }

    fn app(host: &Host) -> Result<App<()>, Box<dyn Error>> {
        let told = host.var("CONFORMANCE_BUILD");
        assert!(
            told.as_deref() != Some("panics"),
            "the build was told to panic, password=hunter2"
        );
        let environment = host.environment();
        let limiter = Limiter::new(MemoryKv::new(), host.clock(), vec!["limits".to_owned()]);
        let receipts = vec!["receipts".to_owned()];
        let once = Once::new(MemoryKv::new(), host.clock(), host.random(), receipts);
        let app = conformance::streaming(conformance::application(limiter, once)?)?;
        let app = conformance::later(app)?;
        // The stand-in is on the machine's own loopback, and its key opens
        // nothing else.
        let http = host.egress(Policy::STANDARD.outward(Outward::InternalAllowed))?;
        let keys = Credentials::new(Secret::new("conformance"), Secret::new("conformance"));
        let bucket = Bucket::configured("notes", |name| host.var(name))?;
        let app = serving(app, host.files(&bucket, keys, http)?)?;
        let app = app.after(Lingering).post("/after", leave)?;
        let app = app.post("/wake", wake)?;
        let app = app.get("/environment", move || {
            let environment = environment.clone();
            async move {
                let region = environment.get("AWS_REGION").await;
                region
                    .map(|region| region.expose().clone())
                    .unwrap_or_default()
            }
        })?;
        Ok(app.log(host.log()))
    }

    lunarlight_moth_wasi::export!(app);
}
