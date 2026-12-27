//! The webhooks an application sends, put beside each request for the
//! handler that writes one, and sent from a scheduled job.

use std::fmt;
use std::sync::Arc;

use http::request::Parts;
use lunarlight_clock::{Clock, Timer};
use lunarlight_egress::Resolver;
use lunarlight_http::Http;
use lunarlight_moth::{
    Answered, App, Before, Extract, Hold, Incoming, JobError, Need, Refusal, Wiring,
};
use lunarlight_rand::Random;
use lunarlight_schedule::When;
use lunarlight_store::Sql;
use lunarlight_webhook_sender::{Subscribers, Webhooks};

/// The name of the job [`AppWebhooks::run_webhooks`] adds, and of the start
/// step that makes the tables.
pub const JOB: &str = "webhooks";

/// What an application gains with this crate: its webhooks, sent.
pub trait AppWebhooks: Sized {
    /// The application, sending `webhooks`: their tables are made as it
    /// starts, what is due is sent from the job [`JOB`] at each instant of
    /// `when`, and a handler takes them as [`Sending`].
    ///
    /// The time between two is how long a webhook waits at most before its first
    /// try, and each minute is what every host fires. An application that
    /// would send one sooner calls
    /// [`run`](lunarlight_webhook_sender::Webhooks::run) itself, after the
    /// request that wrote it.
    ///
    /// # Errors
    ///
    /// [`JobError::Repeated`] where the application has a job named [`JOB`]
    /// already.
    fn run_webhooks<N, H, R, S, C, D>(
        self,
        webhooks: Arc<Webhooks<N, H, R, S, C, D>>,
        when: impl Into<When>,
    ) -> Result<Self, JobError>
    where
        N: Subscribers + Send + 'static,
        H: Http + Send + 'static,
        R: Resolver + Timer + Clock + Send + 'static,
        S: Sql + Clone + Send + 'static,
        C: Clock + Clone + Send + 'static,
        D: Random + Send + 'static;
}

impl<A: Send + Sync + 'static, Holding: Hold> AppWebhooks for App<A, Holding> {
    fn run_webhooks<N, H, R, S, C, D>(
        self,
        webhooks: Arc<Webhooks<N, H, R, S, C, D>>,
        when: impl Into<When>,
    ) -> Result<Self, JobError>
    where
        N: Subscribers + Send + 'static,
        H: Http + Send + 'static,
        R: Resolver + Timer + Clock + Send + 'static,
        S: Sql + Clone + Send + 'static,
        C: Clock + Clone + Send + 'static,
        D: Random + Send + 'static,
    {
        let laid = Arc::clone(&webhooks);
        self.before(Beside(Arc::clone(&webhooks)))
            .starting(JOB, async move { laid.lay_out().await })
            .schedule(JOB, when, move |_, _| {
                let webhooks = Arc::clone(&webhooks);
                async move { webhooks.run().await.map(drop) }
            })
    }
}

/// The webhooks of an application, `W` the type of its
/// [`Webhooks`], as an argument of the handler that writes one.
///
/// An application names the type once, as an alias, and its handlers take
/// `Sending<Alias>`. One that takes them is refused `unwired` as it starts
/// where the application does not run them, since what it wrote would never
/// be sent.
///
/// ```
/// use std::sync::Arc;
///
/// use lunarlight_moth::{App, Runs};
/// use lunarlight_moth_webhook::Sending;
///
/// /// Stands for the type of the application's webhooks.
/// struct Hooks;
///
/// async fn place(Sending(_hooks): Sending<Hooks>) -> &'static str {
///     "placed"
/// }
///
/// let app = App::new(()).post("/orders", place)?;
/// let Err(refused) = lunarlight_testkit::answered(app.start(Runs::nothing()))? else {
///     return Err("nothing sends what the route writes".into());
/// };
/// assert_eq!(refused.kind(), "unwired");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Sending<W>(pub Arc<W>);

/// Whatever the webhooks are, one more holder of them.
impl<W> Clone for Sending<W> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

/// What it sends is not shown.
impl<W> fmt::Debug for Sending<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sending").finish_non_exhaustive()
    }
}

impl<W: Send + Sync + 'static> Sending<W> {
    /// What gives a request the webhooks.
    fn need() -> Need {
        Need::middleware::<Beside<W>>("the webhooks it sends", "`AppWebhooks::run_webhooks`")
    }
}

impl<A, W: Send + Sync + 'static> Extract<A> for Sending<W> {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Self::need())
    }

    fn extract(incoming: &Incoming, _: &Arc<A>) -> Result<Self, Refusal> {
        incoming.given(Self::need)
    }
}

/// The middleware that puts the webhooks beside each request.
struct Beside<W>(Arc<W>);

impl<W: Send + Sync + 'static> Before for Beside<W> {
    fn before(&self, request: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        request.extensions.insert(Sending(Arc::clone(&self.0)));
        std::future::ready(Ok(()))
    }
}

#[cfg(test)]
mod tests;
