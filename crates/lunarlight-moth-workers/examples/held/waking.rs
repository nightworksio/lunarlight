//! What both probes ask of an object that holds a session: to set its alarm,
//! and when it is set for, over the routes their scripts ask.

use std::error::Error;
use std::time::{Duration, UNIX_EPOCH};

use http::StatusCode;
use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_gateway::{Flow, Lost};
use lunarlight_json::{New, Node};
use lunarlight_log::{Level, Log as _};
use lunarlight_moth::{App, Hold, Param, Parameter, host_line};
use lunarlight_moth_workers::{Calls, Console, Env, Object, Worker, Working};
use lunarlight_queue::{Message, Unfit, WorkError};
use lunarlight_redact::Redactor;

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
            _ => Err(Unfit::new("it asks nothing of an object")),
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
            .ok_or_else(|| Unfit::new("it tells nothing of an object"))?;
        Ok(Self(told.to_owned()))
    }
}

/// The objects, each of which holds a session.
struct Bots;

impl Calls for Bots {
    type Call = Ask;
    type Reply = Told;

    fn called<'a>(&'a self, object: &'a Object, call: Ask) -> Working<'a, Told> {
        Box::pin(async move {
            if let Ask::Wake = call {
                let soon = Duration::from_millis(100);
                object.wake_after(soon).await.map_err(WorkError::again)?;
            }
            let at = object.wakes_at().await.map_err(WorkError::again)?;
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

/// The object a path names.
struct Name;

impl Parameter for Name {
    const NAME: &str = "name";
    type Value = String;
}

/// Writes `line` to the Worker's console, where a probe's script reads it.
pub fn tell(line: &str) {
    let redactor = Redactor::builder().build().ok();
    Console.write(&host_line(redactor.as_ref(), Level::Info, line));
}

/// What a probe's bot does of a connection it lost to `cause`: it says so, and
/// serves on.
pub fn unconnected(cause: &Lost) -> Flow {
    tell(&format!("the bot lost its connection: {}", cause.kind()));
    Flow::On
}

/// `worker`, whose objects are asked so.
pub fn answering<C: Send + Sync + 'static, K: Hold>(worker: Worker<C, K>) -> Worker<C, K> {
    worker.calls(Bots)
}

/// `app`, whose route `/gateway` answers `shown`, and whose routes of an
/// object set its alarm a tenth of a second from now and say how many seconds
/// from now it is set for.
pub fn routed<C: Send + Sync + 'static>(
    app: App<C>,
    env: &Env,
    shown: String,
) -> Result<App<C>, Box<dyn Error>> {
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
    Ok(app
        .get("/gateway", move || std::future::ready(shown.clone()))?
        .post("/bots/{name}/wake", asked(Ask::Wake))?
        .get("/bots/{name}", asked(Ask::Read))?)
}
