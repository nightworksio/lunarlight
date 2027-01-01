//! The serving of a Slack app's session in a Durable Object, on the runtime:
//! its alarm, the requests and the sockets it goes out by, and the object's
//! database, which keeps what was handed over.

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_egress::{Egress, NoResolver, Timed};
use lunarlight_egress_fetch::{FetchHttp, FetchTimer};
use lunarlight_egress_workers::Workers;
use lunarlight_gateway::Error;
use lunarlight_gateway::slack::{Driven, Handler, Session, Settings};
use lunarlight_moth_fetch_handler::apart_in_object;
use lunarlight_queue::Failure;
use lunarlight_rand::SystemRandom;
use lunarlight_secret::Secret;
use lunarlight_store_durable_object::DurableObject;
use wasm_bindgen_futures::spawn_local;

use super::{GATEWAY_EVERY, lapsed};
use crate::pure::alarm::Woken;
use crate::pure::gateway::WORK_WITHIN;
use crate::pure::gateway::slack::{Marks, Reads, Serving, Unfinished, marked, served};
use crate::wasm::connections::Object;
use crate::wasm::console::said;
use crate::wasm::objects::{Alarm, Working};
use crate::wasm::timer::WorkersTimer;

/// How long the app has for a piece of its work unless told otherwise:
/// fifteen minutes, as long as the platform has the work of a queue, a cron
/// trigger or an alarm run.
pub const SLACK_WORK_WITHIN: Duration = WORK_WITHIN;

/// A Slack app's session in Socket Mode, held by a Durable Object of its
/// class `Held`, as the work of the object's alarm,
/// [`Worker::alarm`](crate::Worker::alarm).
///
/// The alarm comes round as [`DiscordGateway`](crate::DiscordGateway)'s does,
/// and begins a serving where the object holds none that runs. Slack keeps
/// nothing of a connection, so each serving asks for one afresh, and what
/// nobody acknowledged meanwhile Slack delivers again over it.
///
/// # What an envelope comes to
///
/// - It is acknowledged once, within the three seconds Slack gives it. One
///   whose acknowledgement may carry an answer, as a slash command's, waits
///   two seconds for the app's. Any other is acknowledged at once, and so is
///   one the app takes longer over: its work goes on beside the session, and
///   what it answers then is not sent, so it answers by the `response_url`.
/// - The app works on at most 32 at once beside each other, in no order. The
///   next waits for one of them to be done.
/// - The app has [`SLACK_WORK_WITHIN`] for each, or what
///   [`work_within`](Self::work_within) says. Past it the work is **dropped
///   where it stands**, which a line on the console says, and its place is
///   free. Nor is it begun again: work that takes longer is a queue's or a
///   workflow's.
/// - It is handed over once. Before the app has it, it is marked in the
///   object's SQLite database, an event by its `event_id`, and is known
///   there for 25 hours, longer than Slack delivers one again. So work that
///   was cut off, as the object was let go of or deployed anew, is not done
///   a second time, and **not taken up again either**: an app whose work must
///   be done writes it down first, as in the object's database or a queue.
/// - Where the database did not keep the mark, the envelope is handed over,
///   and a line on the console says that it may be again.
///
/// A connection Slack is about to end serves on until the next is greeted. One
/// that died without a word is not told of, as a Worker cannot ping, and is
/// replaced within the hour: each connection is, unless the settings say
/// otherwise with `Settings::lasts_at_most`.
///
/// A serving counts as running only while it can read on. Where the app's work
/// keeps it from that for a minute and a half, as 32 pieces that do not end
/// do, the next alarm begins another beside them, which reads on.
///
/// A serving the session stopped, as where Slack refused the token, is said,
/// and the next alarm begins another. The first alarm is set by the
/// application, with `Object::wake_after`, in a call or a request it sends
/// the object, and the class is one whose storage is SQLite's.
pub struct SlackGateway<H> {
    token: Secret<String>,
    settings: Settings,
    http: Egress<FetchHttp, Timed<FetchTimer>>,
    sockets: Egress<Workers, NoResolver>,
    handler: Rc<H>,
    every: Duration,
    within: Duration,
}

impl<H> SlackGateway<H> {
    /// The session of the app whose app-level token is `token`, which asks
    /// for its connections through `http`, opens them through `sockets` and
    /// is served to `handler`, the alarm coming round each
    /// [`GATEWAY_EVERY`].
    ///
    /// `http` is that of [`http`](crate::http()) and `sockets` are those of
    /// [`sockets`](crate::sockets), each held to a policy that lets Slack's
    /// hosts be reached.
    ///
    /// # Errors
    ///
    /// `Reason::BadToken` where `token` could not be sent in a header as it
    /// is written.
    pub fn new(
        token: Secret<String>,
        http: Egress<FetchHttp, Timed<FetchTimer>>,
        sockets: Egress<Workers, NoResolver>,
        handler: H,
    ) -> Result<Self, Error> {
        // A token no session takes is told as the Worker is built, and not
        // at each alarm.
        Session::new(token.clone(), Settings::new(), SystemRandom)?;
        Ok(Self {
            token,
            settings: Settings::new(),
            http,
            sockets,
            handler: Rc::new(handler),
            every: GATEWAY_EVERY,
            within: SLACK_WORK_WITHIN,
        })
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

    /// The same, the app's work on an envelope dropped where it is not done
    /// `within` of the app being handed it, and so is what it does as it is
    /// told of a connection or a failure.
    #[must_use]
    pub const fn work_within(mut self, within: Duration) -> Self {
        self.within = within;
        self
    }
}

/// The token is a credential, and nothing of it is written.
impl<H> fmt::Debug for SlackGateway<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlackGateway")
            .field("every", &self.every)
            .finish_non_exhaustive()
    }
}

impl<H: Handler + 'static> Alarm for SlackGateway<H> {
    fn woken<'a>(&'a self, object: &'a Object, _woken: Woken) -> Working<'a> {
        Box::pin(async move {
            let live = Arc::clone(&object.lives().slack);
            if !lapsed(object, &live, self.every).await? {
                return Ok(());
            }
            let sql = object.sql();
            let sql = sql.ok_or_else(|| Failure::again("the object's storage is not reached"))?;
            let session = Session::new(self.token.clone(), self.settings.clone(), SystemRandom);
            let session = session.map_err(Failure::never)?;
            let generation = live.begin(SystemClock.now());
            let reads = Reads::new(SystemClock, WorkersTimer, live, generation);
            let (sockets, http) = (self.sockets.clone(), self.http.clone());
            let (handler, within) = (Rc::clone(&self.handler), self.within);
            spawn_local(apart_in_object(async move {
                let marks = Stored(sql);
                let driven = Driven::new(session, sockets, http, SystemClock, &reads);
                let serving = Serving::new(&*handler, &marks, &reads, within);
                if let Err(stopped) = served(driven, &serving).await {
                    let told = "an app's session stopped, and the next alarm begins another";
                    said(None, format_args!("{told}: {stopped}"));
                }
                serving.finished().await;
            }));
            Ok(())
        })
    }
}

/// The object's database, where each envelope handed over is marked.
struct Stored(DurableObject);

impl Marks for Stored {
    async fn first(&self, name: &str) -> bool {
        match marked(&self.0, name, SystemClock.now()).await {
            Ok(first) => first,
            Err(unmarked) => {
                let told = "an envelope of Slack's was not marked as handed over, and may be again";
                said(None, format_args!("{told}: {unmarked}"));
                true
            }
        }
    }

    fn unfinished(&self, unfinished: &Unfinished) {
        said(None, unfinished);
    }
}
