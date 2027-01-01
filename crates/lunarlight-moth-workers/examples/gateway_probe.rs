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
#[path = "held/waking.rs"]
mod waking;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::time::Duration;

    use lunarlight_egress::{Outward, Policy};
    use lunarlight_gateway::discord::{Dispatch, Handler, Identify, Settings};
    use lunarlight_gateway::{Backoff, Flow, Lost};
    use lunarlight_moth::App;
    use lunarlight_moth_workers::{DiscordGateway, Env, Worker, serve};
    use lunarlight_secret::Secret;

    use super::waking::{answering, routed, tell};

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
            tell(&format!("the bot lost its connection: {}", cause.kind()));
            Flow::On
        }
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
        let app = routed(App::new(()), env, format!("{gateway:?}"))?;
        Ok(answering(Worker::new(app)).alarm(gateway))
    }

    serve!(build);
}
