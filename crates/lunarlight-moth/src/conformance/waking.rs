//! The job an answer wakes, and the work after it, for a host that fires
//! one.

use std::convert::Infallible;
use std::error::Error;
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use lunarlight_port::Boxed;
use lunarlight_schedule::Interval;

use crate::{After, App, Fired, Logger, Query, Refusal, Response, Then, Wake};

/// `app`, that of [`application`](super::application), with the route that
/// wakes `tick`, the job itself, and the work after it. Every host that
/// fires a job an answer wakes serves the same three, so none writes a copy
/// of its own that reads `at` otherwise.
///
/// # Errors
///
/// A [`RouteError`](crate::RouteError) where `/wake` cannot be added, and a
/// [`JobError`](crate::JobError) where the application has a job named
/// `tick` already.
pub fn waking(app: App<()>) -> Result<App<()>, Box<dyn Error>> {
    let ran = Ran::default();
    let kept = ran.clone();
    let hourly = Interval::minutes(60)?;
    let app = app
        .post("/wake", wake)?
        .schedule("tick", hourly, move |_, fired| {
            kept.tick(&fired);
            async { Ok::<(), Infallible>(()) }
        })?;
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

/// An answer that wakes `tick` at the instant its query's `at` names, in
/// whole milliseconds since the epoch: the one way of writing an instant
/// that every runtime of JavaScript writes `Date.now()` in.
async fn wake(query: Query) -> Result<Response, Refusal> {
    let at: u64 = query.parse("at")?;
    // An instant past what the platform's clock holds, as one that counts in
    // hundreds of nanoseconds holds fewer, is unreadable.
    let at = UNIX_EPOCH
        .checked_add(Duration::from_millis(at))
        .ok_or(Refusal::Unreadable {
            name: "at".to_owned(),
        })?;
    let mut answer = Response::new(b"woken".to_vec());
    Wake::at("tick", at).on(&mut answer);
    Ok(answer)
}

#[cfg(test)]
mod tests;
