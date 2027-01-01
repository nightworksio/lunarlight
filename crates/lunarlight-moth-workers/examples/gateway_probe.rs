//! The Worker of `gateway_worker`, aimed at no Discord, which
//! `tests/gateway.mjs` runs inside workerd: its gateway connects to an
//! address on this machine, which the sockets' policy refuses before any
//! socket is opened, and waits an hour before it connects again, so that one
//! serving begun is one connection tried and one line said.
//!
//! Where the Worker has a variable `DISCORD`, its script stands in for every
//! host the Worker reaches, and the gateway connects to Discord's own address.
//! The bot then says each dispatch it is handed, and hangs on one that holds the
//! text `hung`, for which it has two seconds.
//!
//! `/gateway` answers how the gateway shows itself. `POST /bots/{name}/wake`
//! sets the alarm of the object `name` a tenth of a second from now, and
//! `GET /bots/{name}` says how many seconds from now its alarm is set for:
//! the hour the gateway sets it again for, once the alarm came round.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
#[path = "held/waking.rs"]
mod waking;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::time::Duration;

    use lunarlight_clock::Timer as _;
    use lunarlight_egress::{Outward, Policy};
    use lunarlight_gateway::discord::{Dispatch, Handler, Identify, Settings};
    use lunarlight_gateway::{Backoff, Flow, Lost};
    use lunarlight_moth::App;
    use lunarlight_moth_workers::{DiscordGateway, Env, Worker, WorkersTimer, serve};
    use lunarlight_secret::Secret;

    use super::waking::{answering, routed, tell};

    /// Where the gateway connects: this machine, which the policy refuses.
    const NOWHERE: &str = "wss://127.0.0.1:9/";

    /// How long the gateway waits before it connects again, and how often
    /// its alarm comes round: longer than any test runs.
    const HOUR: Duration = Duration::from_secs(3_600);

    /// How long the bot has for a dispatch, where it has a Discord.
    const MOST: Duration = Duration::from_secs(2);

    /// A bot that says what it is handed and each connection it lost, and serves
    /// on.
    struct Bot;

    impl Handler for Bot {
        async fn dispatched(&self, dispatch: Dispatch) -> Flow {
            let sequence = dispatch.sequence().unwrap_or_default();
            tell(&format!(
                "the bot was handed {} {sequence}",
                dispatch.name()
            ));
            if dispatch.data().contains("\"hung\"") {
                WorkersTimer.sleep(HOUR).await;
            }
            Flow::On
        }

        async fn lost(&self, cause: &Lost, _wait: Duration) -> Flow {
            tell(&format!("the bot lost its connection: {}", cause.kind()));
            Flow::On
        }
    }

    fn build(env: &Env) -> Result<Worker<()>, Box<dyn Error>> {
        let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
        let sockets = lunarlight_moth_workers::sockets(policy)?;
        let settings = if env.var("DISCORD").is_ok() {
            Settings::new()
        } else {
            Settings::new()
                .gateway(NOWHERE)?
                .backoff(Backoff::new(HOUR, HOUR))
        };
        let token = Secret::new("a token of no bot".to_owned());
        let gateway = DiscordGateway::new(token, Identify::new(1 << 9), sockets, Bot)
            .settings(settings)
            .every(HOUR)
            .work_within(MOST);
        let app = routed(App::new(()), env, format!("{gateway:?}"))?;
        Ok(answering(Worker::new(app)).alarm(gateway))
    }

    serve!(build);
}
