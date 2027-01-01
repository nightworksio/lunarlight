//! The serving of a bot's session in a Durable Object, on the runtime: its
//! alarm, which comes round each period, the sockets it opens through
//! `cloudflare:sockets`, and the place it keeps in the object's storage.

use std::fmt;
use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_egress::{Egress, NoResolver};
use lunarlight_egress_workers::Workers;
use lunarlight_gateway::discord::{self, Identify, Session, Settings};
use lunarlight_moth_fetch_handler::apart_in_object;
use lunarlight_queue::Failure;
use lunarlight_rand::SystemRandom;
use lunarlight_secret::Secret;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;
use worker::worker_sys::DurableObjectStorage;

use crate::pure::alarm::Woken;
use crate::pure::gateway::{
    Dropped, KEY, Keep, Limit, Live, STALE, Stamped, Unkept, WORK_WITHIN, read, served,
};
use crate::wasm::connections::{Object, answered};
use crate::wasm::console::said;
use crate::wasm::objects::{Alarm, Working};
use crate::wasm::timer::WorkersTimer;

mod slack;

pub use self::slack::{SLACK_WORK_WITHIN, SlackGateway};

/// How often the alarm comes round unless told otherwise: a minute, so a
/// session the platform cut off is taken up again within a minute and the
/// grace [`STALE`] gives it, and what happened since is delivered: Discord
/// replays what it dispatched, and Slack delivers again what nobody
/// acknowledged.
pub const GATEWAY_EVERY: Duration = Duration::from_secs(60);

/// How long the bot has for a dispatch unless told otherwise: fifteen
/// minutes, as long as the platform has the work of a queue, a cron trigger
/// or an alarm run.
pub const DISCORD_WORK_WITHIN: Duration = WORK_WITHIN;

/// Has the alarm of `object` come round within `every`, and answers whether
/// a serving is to be begun: where `live` knows of none that runs.
async fn lapsed(object: &Object, live: &Live, every: Duration) -> Result<bool, Failure> {
    object.wake_within(every).await.map_err(Failure::again)?;
    Ok(live.lapsed(SystemClock.now(), STALE))
}

/// A Discord bot's session held by a Durable Object of its class `Held`,
/// as the work of the object's alarm, [`Worker::alarm`](crate::Worker::alarm).
///
/// Each time the alarm fires it is set again for [`GATEWAY_EVERY`] from then,
/// or left where it is set for sooner, before anything else, so that it comes
/// round whatever comes of the rest. Where the object holds a serving that
/// runs, that is all. Where it holds none, as an object let go of and made again holds none, a serving
/// is begun from the place the object kept, or afresh, and runs on beside
/// the object's other work: each dispatch is handed to the bot's handler,
/// and each place it moves the session on to is kept in the object's
/// storage, so that the next serving resumes where this one was cut off.
///
/// A serving that stops runs no more until the next alarm. One the handler
/// stopped is suspended, and the next resumes it; one the session stopped,
/// as where Discord refused the token, is said, its place forgotten, and
/// the next alarm begins one afresh. Clearing the alarm, with
/// `Object::wake_never`, stops one coming round; the serving under way
/// runs until the object is let go of.
///
/// # How long a dispatch may take
///
/// The session reads nothing while the bot works on a dispatch, so its beats
/// stop and Discord closes the connection. **A dispatch that takes longer than
/// some 100 seconds may come twice**: the serving is taken as cut off, and the
/// next is delivered the dispatch again, beside the work that goes on. A third
/// serving does not hand it over, and waits for the two. An object let go of
/// in the midst of it knows nothing of this, and hands it over anew.
///
/// The bot has [`DISCORD_WORK_WITHIN`] for it, or what
/// [`work_within`](Self::work_within) says, from when it was first handed
/// over. Past it the work is **dropped where it stands**, a line on the console
/// says so with the dispatch's name and sequence number, and the dispatch
/// counts as handled: it is delivered no more. So work that takes longer is a
/// queue's or a workflow's, and work that must not be done twice is known by
/// what it is about, as an interaction by its id.
///
/// # The object's alarm
///
/// The first alarm is set by the application, with `Object::wake_after`,
/// in a call or a request it sends the object. An object has one alarm, and
/// a pair of works is one of it, so an object holds an app's session of
/// [`SlackGateway`](crate::SlackGateway) too as `(discord, slack)`.
pub struct DiscordGateway<H> {
    token: Secret<String>,
    identify: Identify,
    settings: Settings,
    sockets: Egress<Workers, NoResolver>,
    handler: Rc<H>,
    every: Duration,
    within: Duration,
}

impl<H> DiscordGateway<H> {
    /// The session of the bot of `token`, which identifies as `identify`
    /// says, opened through `sockets` and served to `handler`, the alarm
    /// coming round each [`GATEWAY_EVERY`].
    ///
    /// `sockets` are those of [`sockets`](crate::sockets), held to a
    /// policy that lets the Gateway's hosts be reached.
    #[must_use]
    pub fn new(
        token: Secret<String>,
        identify: Identify,
        sockets: Egress<Workers, NoResolver>,
        handler: H,
    ) -> Self {
        Self {
            token,
            identify,
            settings: Settings::new(),
            sockets,
            handler: Rc::new(handler),
            every: GATEWAY_EVERY,
            within: DISCORD_WORK_WITHIN,
        }
    }

    /// The same, the session held to `settings`.
    #[must_use]
    pub fn settings(mut self, settings: Settings) -> Self {
        self.settings = settings;
        self
    }

    /// The same, the alarm coming round each `every`.
    #[must_use]
    pub const fn every(mut self, every: Duration) -> Self {
        self.every = every;
        self
    }

    /// The same, the bot's work on a dispatch dropped where it is not done
    /// `within` of the bot first being handed it, and so is what it does as it
    /// is told of a loss, a frame not read or its session's place.
    #[must_use]
    pub const fn work_within(mut self, within: Duration) -> Self {
        self.within = within;
        self
    }

    /// The session to serve: taken up from `kept`, where the object kept
    /// a place, and begun afresh otherwise.
    fn session(&self, kept: Option<discord::Resumable>) -> Session<SystemRandom> {
        let token = self.token.clone();
        let (identify, settings) = (self.identify.clone(), self.settings.clone());
        match kept {
            Some(kept) => Session::resume_from(token, identify, settings, SystemRandom, kept),
            None => Session::new(token, identify, settings, SystemRandom),
        }
    }
}

/// The token is a credential, and nothing of it is written.
impl<H> fmt::Debug for DiscordGateway<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiscordGateway")
            .field("every", &self.every)
            .finish_non_exhaustive()
    }
}

impl<H: discord::Handler + 'static> Alarm for DiscordGateway<H> {
    fn woken<'a>(&'a self, object: &'a Object, _woken: Woken) -> Working<'a> {
        Box::pin(async move {
            let live = Arc::clone(&object.lives().discord);
            if !lapsed(object, &live, self.every).await? {
                return Ok(());
            }
            let unread = |said| Failure::again(Unkept::Unread(said));
            let storage = object.reached().map_err(unread)?;
            let kept = answered(storage.get(KEY)).await.map_err(unread)?;
            let kept = kept.as_string().and_then(|kept| read(&kept));
            let generation = live.begin(SystemClock.now());
            let timer = Stamped::new(SystemClock, WorkersTimer, Arc::clone(&live), generation);
            let session = self.session(kept);
            let driven = discord::Driven::new(session, self.sockets.clone(), SystemClock, timer);
            let handler = Rc::clone(&self.handler);
            let keep = Stored(SendWrapper::new(storage));
            let limit = Limit::new(SystemClock, WorkersTimer, self.within);
            spawn_local(apart_in_object(async move {
                let served = served(driven, &*handler, &keep, &live, generation, &limit).await;
                if let Err(stopped) = served {
                    let told = "a bot's session stopped, and the next alarm begins one afresh";
                    said(None, format_args!("{told}: {stopped}"));
                }
            }));
            Ok(())
        })
    }
}

/// The object's storage, where the place of its session is kept.
///
/// A Worker runs on one thread, so the storage, which is the runtime's, is
/// shared as the handler's port asks.
struct Stored(SendWrapper<DurableObjectStorage>);

impl Keep for Stored {
    fn keep(&self, place: Option<Secret<String>>) -> impl Future<Output = ()> + Send {
        let asked = match &place {
            Some(place) => self.0.put(KEY, JsValue::from_str(place.expose())),
            None => self.0.delete(KEY),
        };
        SendWrapper::new(async move {
            if let Err(withheld) = answered(asked).await {
                said(None, Unkept::Unwritten(withheld));
            }
        })
    }

    fn dropped(&self, dropped: &Dropped) {
        said(None, dropped);
    }
}
