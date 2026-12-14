//! A Compute service that Moth serves, which `tests/viceroy.mjs` builds,
//! serves in Viceroy and asks over HTTP.
//!
//! It answers whether its start ran before it was asked (`GET /started`),
//! echoes a body of at most 16 bytes (`POST /echo`), and keeps notes in the
//! KV store `moth-test`, which `tests/viceroy.toml` links it to
//! (`GET /notes/{key}` and `PUT /notes/{key}`).

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod service {
    use std::convert::Infallible;
    use std::error::Error;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use http::StatusCode;
    use lunarlight_moth::{App, Body, Limits, Path};
    use lunarlight_moth_fastly::kv::{Fastly, FastlyKv};
    use lunarlight_moth_fastly::{SystemRandom, serve};
    use lunarlight_store::Kv as _;

    /// The KV store the service is linked to.
    const STORE: &str = "moth-test";

    /// What its handlers use.
    struct Service {
        notes: FastlyKv<Fastly, SystemRandom>,
        started: Arc<AtomicBool>,
    }

    /// Whether the service had started when it was asked.
    async fn has_started(service: Arc<Service>) -> String {
        service.started.load(Ordering::SeqCst).to_string()
    }

    /// The body it was handed.
    async fn echo(Body(body): Body) -> Vec<u8> {
        body
    }

    /// The key of the note `path` names.
    fn key(path: &Path) -> [String; 1] {
        [path.get("key").unwrap_or_default().to_owned()]
    }

    /// The note at the key, `404` where there is none.
    async fn read(path: Path, service: Arc<Service>) -> Result<Vec<u8>, StatusCode> {
        match service.notes.get(&key(&path)).await {
            Ok(Some(stamped)) => Ok(stamped.value),
            Ok(None) => Err(StatusCode::NOT_FOUND),
            Err(_) => Err(StatusCode::SERVICE_UNAVAILABLE),
        }
    }

    /// The note at the key made or replaced with the body: `204`, or `409`
    /// where another writer came between the read and the write.
    async fn write(path: Path, Body(note): Body, service: Arc<Service>) -> StatusCode {
        let key = key(&path);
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
        let started = Arc::new(AtomicBool::new(false));
        let marked = Arc::clone(&started);
        let mark = async move {
            marked.store(true, Ordering::SeqCst);
            Ok::<(), Infallible>(())
        };
        let app = App::new(Service { notes, started })
            .limits(Limits::new().body(16))
            .starting("mark", mark)
            .get("/started", has_started)?
            .post("/echo", echo)?
            .get("/notes/{key}", read)?
            .put("/notes/{key}", write)?;
        Ok(app)
    }

    /// Answers the request this run was started for.
    pub fn run() {
        serve(application());
    }
}

fn main() {
    #[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
    service::run();
}
