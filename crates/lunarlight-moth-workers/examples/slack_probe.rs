//! A Worker whose Durable Objects hold a Slack app's session and, beside it, a
//! bot's that reaches no Discord, both the work of their one alarm.
//! `tests/slack.mjs` runs it inside workerd against a Slack of its own, which
//! stands in for every host the Worker reaches.
//!
//! The app says each envelope it is handed, then what became of it: an event
//! of the text `slow` is done after four seconds, which is longer than Slack
//! waits, and one of the text `cut` never is, and is dropped after eight. A
//! slash command is answered.
//! The routes are those of `gateway_probe`.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
#[path = "held/waking.rs"]
mod waking;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::error::Error;
    use std::time::Duration;

    use lunarlight_clock::Timer as _;
    use lunarlight_egress::{Outward, Policy};
    use lunarlight_gateway::slack::{self, Acknowledged, Envelope, Link};
    use lunarlight_gateway::{Backoff, Error as Unread, Flow, Lost, discord};
    use lunarlight_moth::App;
    use lunarlight_moth_workers::{DiscordGateway, Env, SlackGateway, Worker, WorkersTimer, serve};
    use lunarlight_secret::Secret;

    use super::waking::{answering, routed, tell, unconnected};

    /// Where the bot connects: this machine, which the policy refuses.
    const NOWHERE: &str = "wss://127.0.0.1:9/";

    /// How often the bot's alarm comes round, and how long it waits before it
    /// connects again: longer than any test runs.
    const HOUR: Duration = Duration::from_secs(3_600);

    /// How often the app's does: sooner than the bot's, and longer than any
    /// test runs too.
    const HALF: Duration = Duration::from_secs(1_800);

    /// How long the app has for a piece of its work: longer than what is slow
    /// takes, and short enough for a test to see one dropped.
    const MOST: Duration = Duration::from_secs(8);

    /// The app, which says what it is told.
    struct Desk;

    impl slack::Handler for Desk {
        async fn envelope(&self, envelope: Envelope) -> Acknowledged {
            tell(&format!("the app was handed {}", envelope.id()));
            if envelope.accepts_response_payload() {
                return Acknowledged::new().payload(r#"{"text":"done"}"#);
            }
            if envelope.payload().contains("\"slow\"") {
                WorkersTimer.sleep(Duration::from_secs(4)).await;
            }
            if envelope.payload().contains("\"cut\"") {
                WorkersTimer.sleep(HOUR).await;
            }
            tell(&format!("the app is done with {}", envelope.id()));
            Acknowledged::new()
        }

        fn unreadable(&self, error: &Unread) -> impl Future<Output = Flow> + Send {
            tell(&format!("the app is told of a frame: {}", error.kind()));
            std::future::ready(Flow::On)
        }

        fn lost(
            &self,
            _link: Option<Link>,
            cause: &Lost,
            _wait: Duration,
        ) -> impl Future<Output = Flow> + Send {
            tell(&format!("the app is told of a loss: {}", cause.kind()));
            std::future::ready(Flow::On)
        }
    }

    /// The bot, which says each connection it lost.
    struct Bot;

    impl discord::Handler for Bot {
        fn dispatched(&self, _dispatch: discord::Dispatch) -> impl Future<Output = Flow> + Send {
            std::future::ready(Flow::On)
        }

        fn lost(&self, cause: &Lost, _wait: Duration) -> impl Future<Output = Flow> + Send {
            std::future::ready(unconnected(cause))
        }
    }

    fn build(env: &Env) -> Result<Worker<()>, Box<dyn Error>> {
        let policy = || Policy::STANDARD.outward(Outward::NamesUnchecked);
        let sockets = lunarlight_moth_workers::sockets(policy())?;
        let http = lunarlight_moth_workers::http(policy())?;
        let token = Secret::new("a token of no app".to_owned());
        let app = SlackGateway::new(token, http, sockets.clone(), Desk)?
            .every(HALF)
            .work_within(MOST);
        let settings = discord::Settings::new()
            .gateway(NOWHERE)?
            .backoff(Backoff::new(HOUR, HOUR));
        let token = Secret::new("a token of no bot".to_owned());
        let identify = discord::Identify::new(1 << 9);
        let bot = DiscordGateway::new(token, identify, sockets, Bot)
            .settings(settings)
            .every(HOUR);
        let routes = routed(App::new(()), env, format!("{app:?}"))?;
        Ok(answering(Worker::new(routes)).alarm((bot, app)))
    }

    serve!(build);
}
