//! The application every host is held to, `lunarlight_moth::conformance`,
//! as one module for every runtime, which `tests/node.mjs` serves in Node and
//! `tests/workerd.mjs` inside workerd, each asking the shared suite of
//! `vectors/moth/hosts/` over HTTP. Its rate limit's buckets and the keys of
//! its receipts are kept in the memory of the isolate or the process, which
//! is one in each test.
//!
//! Beside it are what this host adds: `/region` answers the variable
//! `REGION` handed in, `/token` how long the secret `TOKEN` is, and `/ports`
//! what each other port answers, a line each, so that one handed in, one
//! handed in as `null` and one never handed in are told apart; and the
//! job an answer wakes and the work after it, as `conformance::waking` adds
//! them; and `post`, a job of a moment that came long ago and that it
//! leaves where it was, so that each look finds it due; and `/panics`, which
//! panics with the words its query's `say` names, where the application knows
//! the variable `HIDDEN` as a secret; and `POST /waited` and
//! `POST /finished`, whose work takes [`WORKING`] and is carried out once for
//! each `Idempotency-Key`: one sent again to the first waits for it, and the
//! work of the second goes on where its client hung up. Each answers how many
//! times its work began. `POST /turned` is let through one at a time, by a
//! gate all its requests share, and answers the place it came in and the place
//! it was let through in. `/slow` takes as long and has no key, and
//! `/slow/done` answers how many times it came to its end. It reads a body
//! within five seconds rather than the minute the shared application gives
//! one, so that the test of a body that trickles in past that time ends
//! soon.
//!
//! Its build is `async`, and waits [`BUILT`] before it answers, as one that
//! asks a provider for its metadata first waits for the answer: so each test
//! serves a module whose build waited, and several requests may come while it
//! does.
//!
//! Where `serve!` is written, a module of each crate it reaches the runtime
//! through stands empty in that crate's name, so a path to one that is not
//! the macro's own reaches nothing and the example does not build: so it is
//! proved to serve from a crate that names none of them as a dependency.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod module {
    use std::error::Error;
    use std::hint::black_box;
    use std::num::NonZeroUsize;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, UNIX_EPOCH};

    use lunarlight_clock::SystemClock;
    use lunarlight_egress::{Outward, Policy, Timer as _};
    use lunarlight_egress_fetch::FetchTimer;
    use lunarlight_moth::{
        App, Fired, Group, Held, Idempotent, Peer, Query, Refusal, RouteError, conformance,
    };
    use lunarlight_moth_fetch::{Console, Fetch, PortError, Ports, UnboundPort, serve};
    use lunarlight_pace::Gate;
    use lunarlight_rand::SystemRandom;
    use lunarlight_redact::Redactor;
    use lunarlight_secret::Secret;
    use lunarlight_store::{Limiter, MemoryKv, Once};
    use lunarlight_testkit::a_turn;

    // Each empty, in the name of a crate `serve!` reaches the runtime
    // through, as the example's documentation says.
    mod wasm_bindgen {}
    mod wasm_bindgen_futures {}
    mod js_sys {}
    mod web_sys {}

    /// What `answer` says: its text, or the port it was handed none of, by
    /// its name, its kind and its words.
    fn told<T>(answer: Result<T, UnboundPort>, text: impl FnOnce(T) -> Option<String>) -> String {
        match answer {
            Ok(value) => text(value).unwrap_or_else(|| "no text".to_owned()),
            Err(unbound) => format!("unbound {} {}: {unbound}", unbound.name(), unbound.kind()),
        }
    }

    /// Whether `client` was made, or the port it was handed none of, by its
    /// kind, whether it has a source, and its words.
    fn made<T>(client: Result<T, PortError>) -> String {
        match client {
            Ok(_) => "made".to_owned(),
            Err(unported) => {
                let source = unported.source().is_some();
                format!("unported {} {source}: {unported}", unported.kind())
            }
        }
    }

    /// Panics with what `query` has it say.
    async fn panics(query: Query) -> Result<&'static str, Refusal> {
        let said: String = query.parse("say")?;
        assert!(black_box(false), "{said}");
        Ok("calm")
    }

    /// What each port answers, a line each, as `/ports` sends it.
    fn probed(ports: &Ports) -> String {
        let policy = || Policy::STANDARD.outward(Outward::NamesUnchecked);
        [
            format!("{ports:?}"),
            format!("packs {}", ports.packs()),
            told(ports.ai(), |ai| ai.as_string()),
            told(ports.streams(), |streams| streams.as_string()),
            told(ports.sql("d1"), |sql| sql.as_string()),
            told(ports.sql("pg"), |sql| sql.as_string()),
            told(ports.kv("deno"), |kv| kv.as_string()),
            made(ports.sockets(policy())),
            made(ports.http_named("checked", policy())),
            made(ports.sockets_named("dialled", policy())),
        ]
        .join("\n")
    }

    /// How long the build waits, so that several requests come while it does.
    const BUILT: Duration = Duration::from_millis(400);

    /// How long a request to `/turned` holds the one turn there is.
    const TURN: Duration = Duration::from_millis(100);

    /// How long the work of `/waited` and `/finished` takes.
    const WORKING: Duration = Duration::from_millis(500);

    /// The most one sent again to `/waited` waits for the first.
    const WAITING: Duration = Duration::from_secs(10);

    /// `app` with the group at `path`, its work carried out once for each key
    /// of a client's, as `said` has the group say of it.
    fn once(
        app: App<()>,
        path: &'static str,
        said: impl FnOnce(Idempotent) -> Idempotent,
    ) -> Result<App<()>, RouteError> {
        let keys = vec![path.to_owned()];
        let once = Once::new(MemoryKv::new(), SystemClock, SystemRandom, keys);
        let of_whom = |peer: Option<Peer>| peer.map(Peer::subject);
        let group = Group::new(path).idempotent(said(Idempotent::new(once, of_whom)));
        let begun = Arc::new(AtomicU32::new(0));
        let work = move || {
            let times = begun.fetch_add(1, Ordering::Relaxed).saturating_add(1);
            async move {
                FetchTimer.sleep(WORKING).await;
                times.to_string()
            }
        };
        app.group(group, |app| app.post("", work))
    }

    async fn build(ports: &Ports) -> Result<Fetch<(), Held>, Box<dyn Error>> {
        a_turn().await;
        FetchTimer.sleep(BUILT).await;
        let limits = vec!["limits".to_owned()];
        let limiter = Limiter::new(MemoryKv::new(), SystemClock, limits);
        let receipts = vec!["receipts".to_owned()];
        let kept = Once::new(MemoryKv::new(), SystemClock, SystemRandom, receipts);
        let region = ports.var("REGION")?;
        let token = ports.secret("TOKEN").await?;
        let length = token.expose().len().to_string();
        let later = told(ports.secret("LATER").await, |later| {
            Some(later.expose().len().to_string())
        });
        let refused = told(ports.secret("REFUSED").await, |_| None);
        let probe = [probed(ports), later, refused].join("\n");
        let app = conformance::reading_within(limiter, kept, Duration::from_secs(5))?;
        let app = conformance::later(app)?;
        let app = once(app, "/waited", |said| said.waiting(WAITING))?;
        let app = once(app, "/finished", Idempotent::finishing)?;
        let ended = Arc::new(AtomicU32::new(0));
        let done = Arc::clone(&ended);
        let gate = Arc::new(Gate::new(NonZeroUsize::MIN));
        let (came, turns) = (AtomicU32::new(0), Arc::new(AtomicU32::new(0)));
        let app = conformance::streaming(app)?
            .post("/turned", move || {
                let came = came.fetch_add(1, Ordering::Relaxed);
                let (gate, turns) = (Arc::clone(&gate), Arc::clone(&turns));
                async move {
                    let _inside = gate.enter().await;
                    let turn = turns.fetch_add(1, Ordering::Relaxed);
                    FetchTimer.sleep(TURN).await;
                    format!("{came} {turn}")
                }
            })?
            .get("/slow", move || {
                let ended = Arc::clone(&ended);
                async move {
                    FetchTimer.sleep(WORKING).await;
                    ended.fetch_add(1, Ordering::Relaxed);
                    "slow"
                }
            })?
            .get("/slow/done", move || {
                let times = done.load(Ordering::Relaxed);
                async move { times.to_string() }
            })?
            .get("/region", move || {
                let region = region.clone();
                async move { region }
            })?
            .get("/token", move || {
                let length = length.clone();
                async move { length }
            })?
            .get("/panics", panics)?
            .get("/ports", move || {
                let probe = probe.clone();
                async move { probe }
            })?;
        // The moment of `post`: 14 November 2023, long before any test runs.
        let moment = UNIX_EPOCH.checked_add(Duration::from_secs(1_700_000_000));
        let app = conformance::waking(app)?
            .schedule_at(
                "post",
                move |_| async move { Ok::<_, std::io::Error>(moment) },
                |_, fired: Fired| async move {
                    fired.logger().info("posted");
                    Ok::<(), std::io::Error>(())
                },
            )?
            .log(Console);
        let hidden = ports.var("HIDDEN").map(Secret::new);
        let redactor = Redactor::builder().known(hidden.into_iter().collect());
        let app = app.redactor(redactor.build()?);
        let app = conformance::holding(app)?;
        Ok(Fetch::new(app).held(Duration::from_secs(60)))
    }

    serve!(build);
}
