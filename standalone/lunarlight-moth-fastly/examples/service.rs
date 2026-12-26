//! A Compute service that Moth serves, which `tests/viceroy.mjs` builds,
//! serves in Viceroy and asks over HTTP.
//!
//! It answers whether its start ran before it was asked (`GET /started`),
//! echoes a body of at most 16 bytes (`POST /echo`), and keeps notes in the
//! KV store `moth-test`, which `tests/viceroy.toml` links it to
//! (`GET /notes/{key}` and `PUT /notes/{key}`). Its health: liveness
//! (`GET /livez`), readiness over the KV store (`GET /readyz`), and
//! doctor's report to a bearer token of an operator's alone
//! (`GET /doctor`).

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod service {
    use std::convert::Infallible;
    use std::error::Error;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use http::StatusCode;
    use lunarlight_clock::SystemClock;
    use lunarlight_crypto::SharedKey;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_moth::doctor::{Check, Finding};
    use lunarlight_moth::{App, Body, Health, Limits, Param, Parameter};
    use lunarlight_moth_auth::{AppAuth, Bearer};
    use lunarlight_moth_fastly::kv::{Fastly, FastlyKv};
    use lunarlight_moth_fastly::{SystemRandom, serve};
    use lunarlight_rand::Undrawn;
    use lunarlight_secret::Secret;
    use lunarlight_signin::Bearers;
    use lunarlight_store::Kv as _;
    use lunarlight_token::Keys;

    /// The KV store the service is linked to.
    const STORE: &str = "moth-test";

    /// The key the tests' bearer tokens are signed with, which
    /// `tests/viceroy.mjs` signs with too. A service of its own reads its
    /// key from its secret store.
    const TOKEN_KEY: &str = "the operator's key of the tests, 32 bytes or more";

    /// What its handlers use.
    struct Service {
        notes: FastlyKv<Fastly, SystemRandom>,
        started: Arc<AtomicBool>,
    }

    /// Whether the KV store answers: what the service cannot serve without.
    struct Store(FastlyKv<Fastly, SystemRandom>);

    impl Check for Store {
        fn id(&self) -> &'static str {
            "kv.reachable"
        }

        fn title(&self) -> &'static str {
            "The KV store"
        }

        fn run(&self) -> impl Future<Output = Finding> + Send {
            let key = ["ready".to_owned()];
            async move {
                match self.0.get(&key).await {
                    Ok(_) => Finding::ok("The KV store answers."),
                    Err(_) => Finding::fail(
                        "The KV store does not answer.",
                        "No note can be read or written.",
                        "Link a KV store named moth-test to the service.",
                    ),
                }
            }
        }
    }

    /// Whether the service had started when it was asked.
    async fn has_started(service: Arc<Service>) -> String {
        service.started.load(Ordering::SeqCst).to_string()
    }

    /// The body it was handed.
    async fn echo(Body(body): Body) -> Vec<u8> {
        body
    }

    /// The key of the note a path names.
    struct NoteKey;

    impl Parameter for NoteKey {
        const NAME: &str = "key";
        type Value = String;
    }

    /// The note at the key, `404` where there is none.
    async fn read(
        Param(key): Param<NoteKey>,
        service: Arc<Service>,
    ) -> Result<Vec<u8>, StatusCode> {
        match service.notes.get(&[key]).await {
            Ok(Some(stamped)) => Ok(stamped.value),
            Ok(None) => Err(StatusCode::NOT_FOUND),
            Err(_) => Err(StatusCode::SERVICE_UNAVAILABLE),
        }
    }

    /// The note at the key made or replaced with the body: `204`, or `409`
    /// where another writer came between the read and the write.
    async fn write(
        Param(key): Param<NoteKey>,
        Body(note): Body,
        service: Arc<Service>,
    ) -> StatusCode {
        let key = [key];
        let expected = match service.notes.get(&key).await {
            Ok(found) => found.map(|stamped| stamped.versionstamp),
            Err(_) => return StatusCode::SERVICE_UNAVAILABLE,
        };
        match service.notes.set_if(&key, note, expected).await {
            Ok(Some(_)) => StatusCode::NO_CONTENT,
            Ok(None) => StatusCode::CONFLICT,
            Err(_) => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    /// The application: its store opened, and its routes.
    fn application() -> Result<App<Service>, Box<dyn Error>> {
        let store = Fastly::open(STORE)?;
        let notes = FastlyKv::overwrite_protection_unproven(store, SystemRandom);
        let asked = FastlyKv::overwrite_protection_unproven(Fastly::open(STORE)?, SystemRandom);
        let health = Health::new("moth fastly doctor").ready(Store(asked));
        let started = Arc::new(AtomicBool::new(false));
        let marked = Arc::clone(&started);
        let mark = async move {
            marked.store(true, Ordering::SeqCst);
            Ok::<(), Infallible>(())
        };
        let key = SharedKey::from_text(&Secret::named("TOKEN_KEY", TOKEN_KEY.to_owned()))?;
        let bearers = Bearers::new(Keys::new().hmac("ops-1", key)?, "operator");
        let app = App::new(Service { notes, started })
            .bearers_outliving_resets(bearers, RustCrypto::new(Undrawn), SystemClock)
            .limits(Limits::new().body(16))
            .starting("mark", mark)
            .get("/started", has_started)?
            .post("/echo", echo)?
            .get("/notes/{key}", read)?
            .put("/notes/{key}", write)?
            .liveness("/livez")?
            .readiness("/readyz", &health)?
            .doctor::<Bearer>("/doctor", &health)?;
        Ok(app)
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
