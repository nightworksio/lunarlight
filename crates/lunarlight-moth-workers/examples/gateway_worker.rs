//! A Worker whose Durable Objects hold a Discord bot's session, as the
//! work of their alarm, which `tests/workerd.mjs` builds with the `gateway`
//! feature: the application, a bot that reads each dispatch, and the
//! gateway it is served by.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;

    use lunarlight_egress::{Outward, Policy};
    use lunarlight_gateway::Flow;
    use lunarlight_gateway::discord::{Dispatch, Handler, Identify};
    use lunarlight_moth::App;
    use lunarlight_moth_workers::{DiscordGateway, Env, Worker, serve};

    /// A bot that reads each dispatch and serves on.
    struct Bot;

    impl Handler for Bot {
        async fn dispatched(&self, _dispatch: Dispatch) -> Flow {
            Flow::On
        }
    }

    /// The intent of the messages of a server's channels.
    const INTENTS: u64 = 1 << 9;

    /// The application, its objects holding the bot's session.
    fn build(env: &Env) -> Result<Worker<()>, Box<dyn Error>> {
        let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
        let app = App::new(());
        let intents = INTENTS;
        let sockets = lunarlight_moth_workers::sockets(policy)?;
        let token = env.secret("DISCORD_TOKEN")?;
        let gateway = DiscordGateway::new(token, Identify::new(intents), sockets, Bot);
        Ok(Worker::new(app).alarm(gateway))
    }

    serve!(build);
}
