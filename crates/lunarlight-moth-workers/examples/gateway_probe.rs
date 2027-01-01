//! The Worker of `gateway_worker`, aimed at no Discord, which
//! `tests/gateway.mjs` runs inside workerd: its gateway connects to an
//! address on this machine, which the sockets' policy refuses before any
//! socket is opened, and waits an hour before it connects again, so that one
//! serving begun is one connection tried and one line said.
//!
//! `/gateway` answers how the gateway shows itself. `POST /bots/{name}/wake`
//! sets the alarm of the object `name` a tenth of a second from now, and
//! `GET /bots/{name}` says how many seconds from now its alarm is set for:
//! the hour the gateway sets it again for, once the alarm came round.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::time::{Duration, UNIX_EPOCH};

    use http::StatusCode;
    use lunarlight_clock::{Clock as _, SystemClock};
    use lunarlight_egress::{Outward, Policy};
    use lunarlight_gateway::discord::{Dispatch, Handler, Identify, Settings};
    use lunarlight_gateway::{Backoff, Flow, Lost};
    use lunarlight_json::{New, Node};
    use lunarlight_log::{Level, Log as _};
    use lunarlight_moth::{App, Param, Parameter, host_line};
    use lunarlight_moth_workers::{
        Calls, Console, DiscordGateway, Env, Object, Worker, Working, serve,
    };
    use lunarlight_queue::{Failure, Message, Unfit};
    use lunarlight_redact::Redactor;
    use lunarlight_secret::Secret;

    /// Where the gateway connects: this machine, which the policy refuses.
    const NOWHERE: &str = "wss://127.0.0.1:9/";

    /// How long the gateway waits before it connects again, and how often
    /// its alarm comes round: longer than any test runs.
    const HOUR: Duration = Duration::from_secs(3_600);

    /// A bot that says each connection it lost, and serves on.
    struct Bot;

    impl Handler for Bot {
        async fn dispatched(&self, _dispatch: Dispatch) -> Flow {
            Flow::On
        }

        async fn lost(&self, cause: &Lost, _wait: Duration) -> Flow {
            let redactor = Redactor::builder().build().ok();
            let said = format!("the bot lost its connection: {}", cause.kind());
            Console.write(&host_line(redactor.as_ref(), Level::Info, &said));
            Flow::On
        }
    }

    /// What an object is asked: to set its alarm, or when it is set for.
    #[derive(Clone, Copy)]
    enum Ask {
        /// To set its alarm a tenth of a second from now.
        Wake,
        /// When its alarm is set for.
        Read,
    }

    impl Message for Ask {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            match self {
                Self::Wake => write(&New::String("wake")),
                Self::Read => write(&New::String("read")),
            }
        }

        fn read(node: Node<'_>) -> Result<Self, Unfit> {
            match node.as_str() {
                Some("wake") => Ok(Self::Wake),
                Some("read") => Ok(Self::Read),
                _ => Err(Unfit::new("it asks nothing of a bot")),
            }
        }
    }

    /// What an object answers: how many whole seconds from now its alarm
    /// is set for, or `none`.
    struct Told(String);

    impl Message for Told {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::String(&self.0))
        }

        fn read(node: Node<'_>) -> Result<Self, Unfit> {
            let told = node
                .as_str()
                .ok_or_else(|| Unfit::new("it tells nothing of a bot"))?;
            Ok(Self(told.to_owned()))
        }
    }

    /// The objects, each of which holds a bot's session.
    struct Bots;

    impl Calls for Bots {
        type Call = Ask;
        type Reply = Told;

        fn called<'a>(&'a self, object: &'a Object, call: Ask) -> Working<'a, Told> {
            Box::pin(async move {
                if let Ask::Wake = call {
                    let soon = Duration::from_millis(100);
                    object.wake_after(soon).await.map_err(Failure::again)?;
                }
                let at = object.wakes_at().await.map_err(Failure::again)?;
                // The runtime's clock: `SystemTime::now` panics in a Worker.
                let now = SystemClock.now().as_millisecond();
                let left = at
                    .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
                    .map(|at| {
                        let at = i64::try_from(at.as_millis()).unwrap_or(i64::MAX);
                        at.saturating_sub(now) / 1_000
                    });
                let told = left.map_or_else(|| "none".to_owned(), |left| left.to_string());
                Ok(Told(told))
            })
        }
    }

    /// The bot a path names.
    struct Name;

    impl Parameter for Name {
        const NAME: &str = "name";
        type Value = String;
    }

    fn build(env: &Env) -> Result<Worker<()>, Box<dyn Error>> {
        let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
        let sockets = lunarlight_moth_workers::sockets(policy)?;
        let settings = Settings::new()
            .gateway(NOWHERE)?
            .backoff(Backoff::new(HOUR, HOUR));
        let token = Secret::new("a token of no bot".to_owned());
        let gateway = DiscordGateway::new(token, Identify::new(1 << 9), sockets, Bot)
            .settings(settings)
            .every(HOUR);
        let shown = format!("{gateway:?}");
        let bots = env.calls::<Bots>("HELD")?;
        let asked = move |ask: Ask| {
            let bots = bots.clone();
            move |Param(name): Param<Name>| {
                let bots = bots.clone();
                async move {
                    let told = bots.call(&format!("bot-{name}"), &ask).await;
                    told.map(|Told(told)| told)
                        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
                }
            }
        };
        let app = App::new(())
            .get("/gateway", move || std::future::ready(shown.clone()))?
            .post("/bots/{name}/wake", asked(Ask::Wake))?
            .get("/bots/{name}", asked(Ask::Read))?;
        Ok(Worker::new(app).calls(Bots).alarm(gateway))
    }

    serve!(build);
}
