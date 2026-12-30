//! A Compute service that Moth serves, which `tests/viceroy.mjs` builds,
//! serves in Viceroy and asks over HTTP.
//!
//! It answers whether its start ran before it was asked (`GET /started`),
//! echoes a body of at most 16 bytes (`POST /echo`), and keeps notes in the
//! KV store `moth-test`, which `tests/viceroy.toml` links it to
//! (`GET /notes/{key}` and `PUT /notes/{key}`). A queue kept in the same
//! store, sent to by a request (`POST /queue/{key}`), whose consumer writes
//! the note of the key once an answer was sent. Its health: liveness
//! (`GET /livez`), readiness over the KV store (`GET /readyz`), and
//! doctor's report to a bearer token of an operator's alone
//! (`GET /doctor`). Its settings are in its Config Store and its Secret
//! Store: whether one is there (`GET /settings/{name}`), and what is told of
//! stores it is not linked to (`GET /unlinked`).

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod service {
    use std::convert::Infallible;
    use std::error::Error;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::task::Poll;
    use std::time::Duration;

    use http::StatusCode;
    use lunarlight_clock::SystemClock;
    use lunarlight_crypto::SharedKey;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_json::{New, Node};
    use lunarlight_moth::doctor::{Check, Finding};
    use lunarlight_moth::{App, Body, Health, Limits, Param, Parameter};
    use lunarlight_moth_auth::{AppAuth, Bearer};
    use lunarlight_moth_fastly::kv::{Fastly, FastlyKv};
    use lunarlight_moth_fastly::{Service as Served, Stores, SystemRandom, Unopened, serve};
    use lunarlight_moth_queue::AppQueues as _;
    use lunarlight_port::poll_once;
    use lunarlight_queue::{
        Consumer, Envelope, Failure, KvQueue, Message, MessageId, Queue, QueueName, Received, Unfit,
    };
    use lunarlight_rand::Undrawn;
    use lunarlight_secret::{Secret, Secrets as _};
    use lunarlight_settings::Reader;
    use lunarlight_signin::Bearers;
    use lunarlight_store::Kv as _;
    use lunarlight_token::Keys;

    /// The KV store the service is linked to.
    const STORE: &str = "moth-test";

    /// What the service is told: the key its operator's bearer tokens are
    /// signed with, in its Secret Store, and how many bytes of a body it
    /// reads, in its Config Store.
    struct Told {
        key: Secret<String>,
        most: usize,
    }

    /// The two stores the service's settings are in.
    fn stores() -> Result<Stores, Unopened> {
        Stores::new().config("moth-config")?.secrets("moth-secrets")
    }

    /// The service's settings, every one that is missing or wrong told at
    /// once.
    fn told() -> Result<Told, Box<dyn Error>> {
        let stores = stores()?;
        let reading = Reader::whole(&stores, async |from| {
            let key = from.needed("TOKEN_KEY").await;
            let most = from.needed("MOST_BODY").await;
            Ok(Told {
                key: key?,
                most: most?,
            })
        });
        // Fastly answers each lookup before the program runs on.
        match poll_once(reading) {
            Poll::Ready(told) => Ok(told?),
            Poll::Pending => Err("the settings waited".into()),
        }
    }

    /// The service's KV store, as the kit's key-value port.
    type Notes = FastlyKv<Fastly, SystemRandom>;

    /// What its handlers use.
    struct Service {
        notes: Notes,
        queue: Arc<KvQueue<Notes, SystemClock>>,
        started: Arc<AtomicBool>,
    }

    /// Whether the KV store answers: what the service cannot serve without.
    struct Store(Notes);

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

    /// The name of the setting a path names.
    struct SettingName;

    impl Parameter for SettingName {
        const NAME: &str = "name";
        type Value = String;
    }

    /// That the setting is there, and nothing of its value, or the kind of the
    /// error it is told by.
    async fn setting(Param(name): Param<SettingName>) -> &'static str {
        let stores = match stores() {
            Ok(stores) => stores,
            Err(unopened) => return unopened.kind(),
        };
        match stores.get(&name).await {
            Ok(_) => "there",
            Err(error) => error.kind(),
        }
    }

    /// What is told of a store of either kind that the service is not linked to.
    async fn unlinked() -> String {
        let told = |opened: Result<Stores, Unopened>| match opened {
            Ok(_) => "opened".to_owned(),
            Err(unopened) => format!("{} {}", unopened.kind(), unopened.store()),
        };
        let config = told(Stores::new().config("no-config"));
        let secrets = told(Stores::new().secrets("no-secrets"));
        format!("{config}, {secrets}")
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

    /// A message of the queue `written`: the key of the note to write.
    struct Later(String);

    impl Message for Later {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::String(&self.0))
        }

        fn read(node: Node<'_>) -> Result<Self, Unfit> {
            let key = node.as_str().ok_or_else(|| Unfit::new("it is no key"))?;
            Ok(Self(key.to_owned()))
        }
    }

    fn written() -> Result<Queue<Later>, Box<dyn Error>> {
        let envelope = Envelope::new("https://notes.example", "example.note.asked")?;
        Ok(Queue::new(QueueName::new("written")?, envelope))
    }

    /// Asks for the note at the key to be written once this is answered.
    async fn later(Param(key): Param<NoteKey>, service: Arc<Service>) -> StatusCode {
        let (Ok(queue), Ok(id)) = (written(), MessageId::new(&key)) else {
            return StatusCode::BAD_REQUEST;
        };
        match queue.send(&*service.queue, id, &Later(key)).await {
            Ok(()) => StatusCode::ACCEPTED,
            Err(_) => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    /// The service's KV store, opened.
    fn opened() -> Result<Notes, Box<dyn Error>> {
        let store = Fastly::open(STORE)?;
        Ok(FastlyKv::overwrite_protection_unproven(store, SystemRandom))
    }

    /// The application: its store opened, and its routes; and its queue.
    fn application() -> Result<Served<Service>, Box<dyn Error>> {
        let told = told()?;
        let (notes, asked, kept) = (opened()?, opened()?, Arc::new(opened()?));
        // A note written twice reads as one written once, so two requests may
        // be handed one message.
        let queue = KvQueue::shared(opened()?, SystemClock, Duration::from_secs(60))?;
        let queue = Arc::new(queue);
        let consumer = move |received: Received<Later>| {
            let (notes, key) = (Arc::clone(&kept), [received.into_message().0]);
            async move {
                let written = notes.set_if(&key, b"written later".to_vec(), None).await;
                written.map(drop).map_err(Failure::again)
            }
        };
        let health = Health::new("moth fastly doctor").ready(Store(asked));
        let started = Arc::new(AtomicBool::new(false));
        let marked = Arc::clone(&started);
        let mark = async move {
            marked.store(true, Ordering::SeqCst);
            Ok::<(), Infallible>(())
        };
        let key = SharedKey::from_text(&told.key)?;
        let bearers = Bearers::new(Keys::new().hmac("ops-1", key)?, "operator");
        let service = Service {
            notes,
            queue: Arc::clone(&queue),
            started,
        };
        let app = App::new(service)
            .bearers_outliving_resets(bearers, RustCrypto::new(Undrawn), SystemClock)?
            .limits(Limits::new().body(told.most))
            .starting("mark", mark)
            .get("/started", has_started)?
            .post("/echo", echo)?
            .get("/settings/{name}", setting)?
            .get("/unlinked", unlinked)?
            .get("/notes/{key}", read)?
            .put("/notes/{key}", write)?
            .post("/queue/{key}", later)?
            .queue(Consumer::new(written()?, consumer, Undrawn))?
            .liveness("/livez")?
            .readiness("/readyz", &health)?
            .doctor::<Bearer>("/doctor", &health)?;
        Ok(Served::polling(app, queue))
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
