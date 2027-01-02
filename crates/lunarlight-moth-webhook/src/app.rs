//! The webhooks of an application: those it sends, held in its context for
//! the handler that writes one and sent from a scheduled job, and those it
//! is sent, each verified before its handler runs.

use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use http::Method;
use lunarlight_clock::{Clock, Timer};
use lunarlight_egress::Resolver;
use lunarlight_http::Http;
use lunarlight_moth::{
    App, Extract, Feature, Handler, Hold, Holds, Incoming, JobError, Need, RouteError, Wiring,
};
use lunarlight_rand::Random;
use lunarlight_schedule::When;
use lunarlight_store::{MigrateError, Sql};
use lunarlight_webhook_sender::{Ran, RunError, Subscribers, Webhooks};

use crate::inbound::{Verifying, Webhook};

/// The name of the job [`AppWebhooks::run_webhooks`] adds, and of the start
/// step that makes the tables.
pub const JOB: &str = "webhooks";

/// What an application gains with this crate: the webhooks it sends, sent,
/// and those it is sent, verified.
pub trait AppWebhooks<C>: Sized {
    /// The application, sending the webhooks `W` its context holds: their
    /// tables are made as it starts, what is due is sent from the job
    /// [`JOB`] at each instant of `when`, and a handler takes them as
    /// [`Sending`].
    ///
    /// The context holds them, as it holds every port, so a handler is
    /// handed them as it is handed any part of it and nothing is put beside
    /// a request for them. The application keeps the mark that it runs them,
    /// which is what a route that takes [`Sending`] needs to start.
    ///
    /// The time between two is how long a webhook waits at most before its
    /// first try, and each minute is what every host fires. An application
    /// that would send one sooner calls
    /// [`run`](lunarlight_webhook_sender::Webhooks::run) itself, after the
    /// request that wrote it.
    ///
    /// # Errors
    ///
    /// [`JobError::Repeated`] where the application has a job named [`JOB`]
    /// already.
    fn run_webhooks<W>(self, when: impl Into<When>) -> Result<Self, JobError>
    where
        W: Sends + Send + 'static,
        C: Holds<Arc<W>>;

    /// The application, with a `POST` of `template` that `hook` verifies
    /// as a webhook's delivery before `handler` answers it.
    ///
    /// The body is checked as it was received, byte for byte, before any
    /// extractor reads it, and the handler is then handed it as any other
    /// is, as `Body`, `Text` or `Json`, with what was proven of it as a
    /// [`Delivery`](crate::Delivery). A delivery that fails its check, or
    /// that was verified once before where the hook remembers them, reaches
    /// no handler: it is answered as [`Unverified`](crate::Unverified), and
    /// its log line says why.
    ///
    /// # Errors
    ///
    /// As `App::route` says.
    fn webhook<H, Args>(
        self,
        template: &str,
        hook: Webhook,
        handler: H,
    ) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>;
}

impl<C: Send + Sync + 'static, K: Hold> AppWebhooks<C> for App<C, K> {
    fn run_webhooks<W>(self, when: impl Into<When>) -> Result<Self, JobError>
    where
        W: Sends + Send + 'static,
        C: Holds<Arc<W>>,
    {
        let laid = <C as Holds<Arc<W>>>::part(self.context());
        self.keep(Sent::<W>(PhantomData))
            .starting(JOB, async move { laid.lay_out().await })
            .schedule(JOB, when, |context: Arc<C>, _| async move {
                let webhooks = <C as Holds<Arc<W>>>::part(&context);
                webhooks.run().await.map(drop)
            })
    }

    fn webhook<H, Args>(self, template: &str, hook: Webhook, handler: H) -> Result<Self, RouteError>
    where
        H: Handler<C, Args>,
    {
        let verifying = Verifying::new(hook, handler);
        self.mounted::<_, Args>(Method::POST, template, Wiring::nothing(), verifying)
    }
}

lunarlight_port::port! {
    /// The webhooks an application sends, as its start and its job ask them:
    /// [`Webhooks`] over any ports, which an application names once, as an
    /// alias, for [`AppWebhooks::run_webhooks`] and for [`Sending`].
    ///
    /// A reference to them, a `Box` of them and an `Arc` of them are each
    /// one, and so is a `dyn DynSends`.
    pub trait Sends: Sync {
        /// Makes their tables, answering how many statements that took.
        ///
        /// # Errors
        ///
        /// A [`MigrateError`] where a table could not be made.
        fn lay_out(&self) -> impl Future<Output = Result<usize, MigrateError>> + Send => lay_out_boxed;

        /// Sends what is due, and answers what it came to.
        ///
        /// # Errors
        ///
        /// A [`RunError`] where the database failed, as
        /// [`Webhooks::run`] says.
        fn run(&self) -> impl Future<Output = Result<Ran, RunError>> + Send => run_boxed;
    }
    /// [`Sends`] as a trait object, for an application that chooses the ports
    /// of its webhooks as it starts: every `Sends` is one.
    pub trait DynSends;
}

impl<N, H, R, S, C, D> Sends for Webhooks<N, H, R, S, C, D>
where
    N: Subscribers + Send + 'static,
    H: Http + Send + 'static,
    R: Resolver + Timer + Clock + Send + 'static,
    S: Sql + Clone + Send + 'static,
    C: Clock + Clone + Send + 'static,
    D: Random + Send + 'static,
{
    fn lay_out(&self) -> impl Future<Output = Result<usize, MigrateError>> + Send {
        Webhooks::lay_out(self)
    }

    fn run(&self) -> impl Future<Output = Result<Ran, RunError>> + Send {
        Webhooks::run(self)
    }
}

/// The mark that the application runs the webhooks `W`, which a route that
/// takes [`Sending`] of them needs to start. The job is the work, and the
/// core holds a host to it, so the mark leaves a host none.
struct Sent<W>(PhantomData<fn() -> W>);

impl<W: 'static> Feature for Sent<W> {
    fn work(&self) -> Option<&'static str> {
        None
    }
}

/// The webhooks of an application, `W` the type of its [`Webhooks`], as an
/// argument of the handler that writes one: the part of the context that
/// holds them.
///
/// An application names the type once, as an alias, and its handlers take
/// `Sending<Alias>`. One that takes them is refused `unwired` as it starts
/// where the application does not run them, since what it wrote would never
/// be sent.
///
/// ```
/// use std::sync::Arc;
///
/// use lunarlight_moth::{App, Holds, Runs};
/// use lunarlight_moth_webhook::Sending;
///
/// /// Stands for the type of the application's webhooks.
/// struct Hooks;
///
/// /// What the application holds.
/// struct Shop {
///     hooks: Arc<Hooks>,
/// }
///
/// impl Holds<Arc<Hooks>> for Shop {
///     fn part(&self) -> Arc<Hooks> {
///         Arc::clone(&self.hooks)
///     }
/// }
///
/// async fn place(Sending(_hooks): Sending<Hooks>) -> &'static str {
///     "placed"
/// }
///
/// let shop = Shop { hooks: Arc::new(Hooks) };
/// let app = App::new(shop).post("/orders", place)?;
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

impl<C: Holds<Arc<W>>, W: Send + Sync + 'static> Extract<C> for Sending<W> {
    type Refused = std::convert::Infallible;

    fn wiring() -> Wiring {
        Wiring::of(Need::kept::<Sent<W>>(
            "the webhooks it sends",
            "`AppWebhooks::run_webhooks`",
        ))
    }

    fn extract(_: &Incoming, context: &Arc<C>) -> Result<Self, Self::Refused> {
        Ok(Self(<C as Holds<Arc<W>>>::part(context)))
    }
}

#[cfg(test)]
mod tests;
