//! The workflows of a Moth application, kept for its host, and run over a
//! store by a scheduled job where the host has no workflows of its own.

use lunarlight_clock::Clock;
use lunarlight_moth::{App, Feature, Hold, JobError};
use lunarlight_rand::Random;
use lunarlight_schedule::When;
use lunarlight_store::{Current, Kv};
use lunarlight_workflow::{Engine, Workflows};

/// The name of the job [`AppWorkflows::run_workflows`] adds.
pub const JOB: &str = "workflows";

/// What an application gains with this crate: its workflows, kept for its
/// host, and run over a store where the host has none of its own.
///
/// The workflows are a part of the application, its [`KeptWorkflows`], as
/// the core keeps what a feature crate adds; the core names no workflow. A
/// host with workflows of its own reads them once, as it sets up, and runs
/// each instance its platform hands it. One that has none does not say that
/// it runs them, and refuses to start an application that keeps its
/// workflows for its host; one that runs them from a job it takes, where it
/// runs jobs.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_moth::App;
/// use lunarlight_moth_workflow::AppWorkflows;
/// use lunarlight_testkit::schedule::utc;
/// use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};
/// use lunarlight_workflow::{
///     Attempt, Engine, WorkError, Flow, LIFETIME, STANDARD_TRIES, Steps, StopError, Workflow,
///     WorkflowName, Workflows,
/// };
///
/// /// An order: charged, and its receipt sent a minute later.
/// let orders: Flow<String> = Flow::new(WorkflowName::new("orders")?);
/// let body = |steps: Steps, order: String| async move {
///     let charge = move |_: Attempt| {
///         let order = order.clone();
///         async move { Ok::<String, WorkError>(format!("charged {order}")) }
///     };
///     let receipt: String = steps.run("charge", STANDARD_TRIES, charge).await?;
///     steps.sleep("cool off", Duration::from_secs(60)).await?;
///     let send = move |_: Attempt| {
///         let receipt = receipt.clone();
///         async move { Ok::<String, WorkError>(receipt) }
///     };
///     steps.run("send the receipt", STANDARD_TRIES, send).await?;
///     Ok::<(), StopError>(())
/// };
/// let workflows = Workflows::new().with(Workflow::new(orders, body))?;
/// let (kv, clock, random) = (FakeKv::default(), StoppedClock::default(), FakeRandom::seeded(1));
/// let engine = Engine::new(kv, clock, random, "one", LIFETIME)?;
/// let app = App::new(()).run_workflows(workflows, engine, utc("* * * * *")?)?;
/// assert_eq!(app.jobs().map(|(name, _)| name).collect::<Vec<_>>(), ["workflows"]);
/// assert!(app.workflows().is_some());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait AppWorkflows: Sized {
    /// The application, keeping `workflows` for a host that runs them on
    /// workflows of its own, Cloudflare Workers. Any other refuses to start
    /// the application: it would run none of them.
    #[must_use]
    fn keep_workflows(self, workflows: Workflows) -> Self;

    /// The application, keeping `workflows` and running each of their
    /// instances that is due over `engine`, from the job [`JOB`], at each
    /// instant of `when`: for a host with a store and scheduled jobs,
    /// and no workflows of its own.
    ///
    /// An instance that sleeps goes on at the first firing at or after
    /// the instant it sleeps until, so the time between two is how late it
    /// may be. A firing whose pass could not reach the store fails, and the next
    /// goes on from the last step recorded.
    ///
    /// An instance this version of the application cannot read is a line of the
    /// job's log, a warning, at each pass that could not: it waits for a version
    /// that can, as [`Workflows::unread`] says. So is one that came to its end
    /// beside records of steps this version did not ask for, and one whose body
    /// ended it in a run in which a step waits.
    ///
    /// # Errors
    ///
    /// [`JobError::Repeated`] where the application has a job named
    /// [`JOB`] already.
    fn run_workflows<K, C, R>(
        self,
        workflows: Workflows,
        engine: Engine<K, C, R>,
        when: impl Into<When>,
    ) -> Result<Self, JobError>
    where
        K: Kv + Current + Send + 'static,
        C: Clock + Send + 'static,
        R: Random + Send + 'static;

    /// Its workflows, where it keeps any: what its host runs.
    fn workflows(&self) -> Option<&Workflows>;
}

/// The workflows of an application, as the part of it they are: what a
/// host with workflows of its own names among what it runs, and what
/// [`AppWorkflows`] keeps and reads.
#[derive(Debug)]
pub struct KeptWorkflows {
    workflows: Workflows,
    /// Whether a job of the application runs them, so that nothing is left
    /// for its host but the job.
    scheduled: bool,
}

impl Feature for KeptWorkflows {
    fn work(&self) -> Option<&'static str> {
        (!self.scheduled).then_some("its workflows")
    }
}

impl<A: Send + Sync + 'static, Holding: Hold> AppWorkflows for App<A, Holding> {
    fn keep_workflows(self, workflows: Workflows) -> Self {
        self.keep(KeptWorkflows {
            workflows,
            scheduled: false,
        })
    }

    fn run_workflows<K, C, R>(
        self,
        workflows: Workflows,
        engine: Engine<K, C, R>,
        when: impl Into<When>,
    ) -> Result<Self, JobError>
    where
        K: Kv + Current + Send + 'static,
        C: Clock + Send + 'static,
        R: Random + Send + 'static,
    {
        let run = workflows.clone();
        let kept = KeptWorkflows {
            workflows,
            scheduled: true,
        };
        self.keep(kept).schedule(JOB, when, move |_, fired| {
            let (engine, workflows) = (engine.clone(), run.clone());
            async move {
                let say = |said: &str| fired.logger().warning(said);
                engine.run_due_saying(&workflows, &say).await.map(drop)
            }
        })
    }

    fn workflows(&self) -> Option<&Workflows> {
        self.feature::<KeptWorkflows>().map(|kept| &kept.workflows)
    }
}

#[cfg(test)]
mod tests;
