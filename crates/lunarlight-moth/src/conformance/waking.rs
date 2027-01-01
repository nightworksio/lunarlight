//! The job an answer wakes, the one that job wakes in its turn, and the work
//! after them, for a host that fires one.

use std::convert::Infallible;
use std::error::Error;
use std::future::ready;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_port::Boxed;
use lunarlight_schedule::Interval;

use crate::{After, App, Fired, Leave, Logger, Query, Refusal, Response, Then, Wake};

/// `app`, that of [`application`](super::application), with the route that
/// wakes `tick`, the one that wakes `chime`, which wakes `tick` in its turn,
/// the one that leaves work which wakes `tick` once it is done, both jobs, and
/// the work after `tick`. An application of [`later`](super::later) takes them,
/// as one of them leaves work. Every host that fires a job an answer
/// wakes serves the same, so none writes a copy of its own that reads `at`
/// otherwise.
///
/// # Errors
///
/// A [`RouteError`](crate::RouteError) where `/wake`, `/wake/chime` or
/// `/wake/left` cannot be added, and a [`JobError`](crate::JobError) where the application has a
/// job named `tick` or `chime` already.
pub fn waking(app: App<()>) -> Result<App<()>, Box<dyn Error>> {
    let ran = Ran::default();
    let kept = ran.clone();
    let hourly = Interval::minutes(60)?;
    let app = app
        .post("/wake", |query: Query| ready(woken("tick", &query)))?
        .post("/wake/chime", |query: Query| ready(woken("chime", &query)))?
        .post("/wake/left", left)?
        .schedule("tick", hourly, move |_, fired| {
            kept.tick(&fired);
            async { Ok::<(), Infallible>(()) }
        })?
        .schedule("chime", hourly, chime)?;
    Ok(app.after(ran))
}

/// The logger of the job `tick` once it ran, kept for the work after it,
/// which takes it and writes `after the tick` through it. Until the job runs
/// none is kept, so the work after an answer is none.
#[derive(Clone, Default)]
struct Ran(Arc<Mutex<Option<Logger>>>);

impl Ran {
    /// The job an answer wakes, which says it ran and keeps its logger for
    /// the work after it.
    fn tick(&self, fired: &Fired) {
        fired.logger().info("ticked");
        if let Ok(mut kept) = self.0.lock() {
            *kept = Some(fired.logger().clone());
        }
    }
}

impl After for Ran {
    fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
        let logger = self.0.lock().ok()?.take()?;
        Some(Box::pin(async move { logger.info("after the tick") }))
    }
}

/// The job that wakes `tick` at the instant it was due at itself, which has
/// come, so a host runs the two one after the other.
async fn chime(_: Arc<()>, fired: Fired) -> Result<Wake, Infallible> {
    fired.logger().info("chimed");
    Ok(Wake::at("tick", fired.due()))
}

/// An answer that wakes `job` at the instant its query's `at` names, in
/// whole milliseconds since the epoch: the one way of writing an instant
/// that every runtime of JavaScript writes `Date.now()` in.
fn woken(job: &'static str, query: &Query) -> Result<Response, Refusal> {
    let at = named(query)?;
    let mut answer = Response::new(b"woken".to_vec());
    Wake::at(job, at).on(&mut answer);
    Ok(answer)
}

/// The same answer, which wakes nothing itself: the work left through `leave`
/// wakes `tick` at that instant once it is done.
async fn left(leave: Leave, query: Query) -> Result<&'static str, Refusal> {
    let at = named(&query)?;
    let work = async move { Wake::at("tick", at) };
    leave.place()?.leave("conformance", work, |_| async {});
    Ok("woken")
}

/// The instant `query`'s `at` names.
fn named(query: &Query) -> Result<SystemTime, Refusal> {
    let at: u64 = query.parse("at")?;
    // An instant past what the platform's clock holds, as one that counts in
    // hundreds of nanoseconds holds fewer, is unreadable.
    UNIX_EPOCH
        .checked_add(Duration::from_millis(at))
        .ok_or(Refusal::Unreadable {
            name: "at".to_owned(),
        })
}

#[cfg(test)]
mod tests;
