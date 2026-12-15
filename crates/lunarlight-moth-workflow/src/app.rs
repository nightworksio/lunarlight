//! The workflows of a Moth application, kept for its host, and run over a
//! store by a scheduled job where the host has no workflows of its own.

use lunarlight_clock::Clock;
use lunarlight_moth::{App, Hold, JobError};
use lunarlight_rand::Random;
use lunarlight_schedule::Schedule;
use lunarlight_store::Kv;

use crate::engine::Engine;
use crate::workflow::Workflows;

/// The name of the job [`AppWorkflows::run_workflows`] adds.
pub const JOB: &str = "workflows";

/// What an application gains with this crate: its workflows, kept for its
/// host, and run over a store where the host has none of its own.
///
/// The workflows are kept in the application, under the type
/// [`Workflows`], as the core keeps what a feature crate adds; the core
/// names no workflow. A host with workflows of its own reads them once, as
/// it sets up, and runs each instance its platform hands it.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_moth::App;
/// use lunarlight_moth_workflow::{
///     AppWorkflows, Attempt, Engine, Failure, Flow, LIFETIME, Steps, Stop, Tries, Workflow,
///     WorkflowName, Workflows,
/// };
/// use lunarlight_testkit::schedule::utc;
/// use lunarlight_testkit::{FakeClock, FakeKv, FakeRandom};
///
/// /// An order: charged, and its receipt sent a minute later.
/// let orders: Flow<String> = Flow::new(WorkflowName::new("orders")?);
/// let body = |steps: Steps, order: String| async move {
///     let charge = move |_: Attempt| {
///         let order = order.clone();
///         async move { Ok::<String, Failure>(format!("charged {order}")) }
///     };
///     let receipt: String = steps.run("charge", Tries::STANDARD, charge).await?;
///     steps.sleep("cool off", Duration::from_secs(60)).await?;
///     let send = move |_: Attempt| {
///         let receipt = receipt.clone();
///         async move { Ok::<String, Failure>(receipt) }
///     };
///     steps.run("send the receipt", Tries::STANDARD, send).await?;
///     Ok::<(), Stop>(())
/// };
/// let workflows = Workflows::new().with(Workflow::new(orders, body))?;
/// let (kv, clock, random) = (FakeKv::default(), FakeClock::default(), FakeRandom::seeded(1));
/// let engine = Engine::new(kv, clock, random, "one", LIFETIME)?;
/// let app = App::new(()).run_workflows(workflows, engine, utc("* * * * *")?)?;
/// assert_eq!(app.jobs().map(|(name, _)| name).collect::<Vec<_>>(), ["workflows"]);
/// assert!(app.workflows().is_some());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait AppWorkflows: Sized {
    /// The application, keeping `workflows` for a host that runs them on
    /// workflows of its own.
    #[must_use]
    fn keep_workflows(self, workflows: Workflows) -> Self;

    /// The application, keeping `workflows` and running each of their
    /// instances that is due over `engine`, from the job [`JOB`], each
    /// time `schedule` fires: for a host with a store and scheduled jobs,
    /// and no workflows of its own.
    ///
    /// An instance that sleeps goes on at the first firing at or after
    /// the instant it sleeps until, so the schedule is how late it may be.
    /// A firing whose pass could not reach the store fails, and the next
    /// goes on from the last step recorded.
    ///
    /// # Errors
    ///
    /// [`JobError::Repeated`] where the application has a job named
    /// [`JOB`] already.
    fn run_workflows<K, C, R>(
        self,
        workflows: Workflows,
        engine: Engine<K, C, R>,
        schedule: Schedule,
    ) -> Result<Self, JobError>
    where
        K: Kv + Send + 'static,
        C: Clock + Send + 'static,
        R: Random + Send + 'static;

    /// Its workflows, where it keeps any: what its host runs.
    fn workflows(&self) -> Option<&Workflows>;
}

impl<A: Send + Sync + 'static, Holding: Hold> AppWorkflows for App<A, Holding> {
    fn keep_workflows(self, workflows: Workflows) -> Self {
        self.extend(workflows)
    }

    fn run_workflows<K, C, R>(
        self,
        workflows: Workflows,
        engine: Engine<K, C, R>,
        schedule: Schedule,
    ) -> Result<Self, JobError>
    where
        K: Kv + Send + 'static,
        C: Clock + Send + 'static,
        R: Random + Send + 'static,
    {
        let run = workflows.clone();
        self.keep_workflows(workflows)
            .schedule(JOB, schedule, move |_, _| {
                let (engine, workflows) = (engine.clone(), run.clone());
                async move { engine.run_due(&workflows).await.map(drop) }
            })
    }

    fn workflows(&self) -> Option<&Workflows> {
        self.extension::<Workflows>()
    }
}

#[cfg(test)]
mod tests;
