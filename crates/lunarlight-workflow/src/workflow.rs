//! A workflow: its name, the type of its input and its body; and the
//! workflows of an application, by their names.

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_port::Boxed;
use lunarlight_rand::Random;
use lunarlight_said::Message;
use lunarlight_store::Record;

use crate::instances::{InstanceError, Instances, Started, Status};
use crate::journal::DynJournal;
use crate::messages;
use crate::name::{InstanceId, WorkflowName};
use crate::steps::Steps;
use crate::stop::StopError;

/// A workflow by its name and the type of its input: what an application
/// starts an instance of, and what its [`Workflow`] is declared for.
///
/// It names no body, so a request's handler holds one to start an
/// instance with, and the application declares the body once.
pub struct Flow<I> {
    name: WorkflowName,
    input: PhantomData<fn(I)>,
}

impl<I> fmt::Debug for Flow<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Flow").field(&self.name).finish()
    }
}

impl<I> Clone for Flow<I> {
    fn clone(&self) -> Self {
        Self::new(self.name.clone())
    }
}

impl<I> Flow<I> {
    /// The workflow `name`, whose instances take an input of type `I`.
    #[must_use]
    pub const fn new(name: WorkflowName) -> Self {
        Self {
            name,
            input: PhantomData,
        }
    }

    /// Its name.
    #[must_use]
    pub const fn name(&self) -> &WorkflowName {
        &self.name
    }
}

impl<I: Record> Flow<I> {
    /// Starts the instance `id` of the workflow, with `input`, through
    /// `instances`: [`Started::Already`] where one of that id was started
    /// before, whose input stands.
    ///
    /// # Errors
    ///
    /// [`InstanceError`] where the input cannot be written, or the
    /// instances could not be reached.
    pub async fn start<S: Instances + ?Sized>(
        &self,
        instances: &S,
        id: &InstanceId,
        input: &I,
    ) -> Result<Started, InstanceError> {
        let input = input.to_bytes().map_err(InstanceError::unfit)?;
        instances.create(&self.name, id, input).await
    }

    /// Where the instance `id` of the workflow stands, through
    /// `instances`; `None` where it was never started, or was let go of.
    ///
    /// # Errors
    ///
    /// [`InstanceError`] where the instances could not be reached.
    pub async fn status<S: Instances + ?Sized>(
        &self,
        instances: &S,
        id: &InstanceId,
    ) -> Result<Option<Status>, InstanceError> {
        instances.status(&self.name, id).await
    }
}

/// The work of one run of an instance: a future that can be sent, of
/// whether the instance came to its end, which a host waits for.
///
/// A body is the application's own code, as often a closure as not, so
/// its future is a type of its own, which any closure makes.
pub struct Running(Boxed<'static, Result<(), StopError>>);

impl Running {
    /// The run `future` makes.
    #[must_use]
    pub fn new(future: impl Future<Output = Result<(), StopError>> + Send + 'static) -> Self {
        Self(Box::pin(future))
    }
}

impl Future for Running {
    type Output = Result<(), StopError>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        self.0.as_mut().poll(context)
    }
}

/// A future shows nothing of what it does.
impl fmt::Debug for Running {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Running").finish_non_exhaustive()
    }
}

/// What a workflow does with an instance: its work, step by step.
///
/// Any closure that takes the [`Steps`] and the input and answers a future
/// of whether the instance came to its end is one, as
/// `|steps, input| async move { … }` is; a body that needs the
/// application's ports holds them, as such a closure holds what it
/// captures.
pub trait Body<I>: Send + Sync {
    /// One run of the instance whose input is `input`, through `steps`.
    ///
    /// A run after a restart is a call of its own, from the start, so a
    /// body does all its work through its steps, as [`Steps`] says.
    fn run(&self, steps: Steps, input: I) -> Running;
}

impl<I, F, Fut> Body<I> for F
where
    F: Fn(Steps, I) -> Fut + Send + Sync,
    Fut: Future<Output = Result<(), StopError>> + Send + 'static,
{
    fn run(&self, steps: Steps, input: I) -> Running {
        Running::new(self(steps, input))
    }
}

/// A workflow as an application declares it: what it is, and its body.
pub struct Workflow<I, B> {
    flow: Flow<I>,
    body: B,
}

/// The body is the application's code, and shows nothing.
impl<I, B> fmt::Debug for Workflow<I, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Workflow")
            .field("flow", &self.flow)
            .finish_non_exhaustive()
    }
}

impl<I: Record + Send + 'static, B: Body<I>> Workflow<I, B> {
    /// The workflow `flow`, each instance of which `body` works through.
    #[must_use]
    pub const fn new(flow: Flow<I>, body: B) -> Self {
        Self { flow, body }
    }

    /// What it is.
    #[must_use]
    pub const fn flow(&self) -> &Flow<I> {
        &self.flow
    }
}

/// A workflow with the type of its input forgotten, as the application
/// holds it.
trait Declared: Send + Sync {
    /// One run of an instance whose input is `input`, as it was kept.
    fn run(&self, steps: Steps, input: &[u8]) -> Running;
}

impl<I: Record + Send + 'static, B: Body<I>> Declared for Workflow<I, B> {
    fn run(&self, steps: Steps, input: &[u8]) -> Running {
        match I::from_bytes(input) {
            Ok(input) => {
                let running = self.body.run(steps.clone(), input);
                Running::new(async move { steps.ended(running).await })
            }
            Err(_) => {
                Running::new(async move { Err(steps.unread("input", "reads its input").await) })
            }
        }
    }
}

/// The workflows of an application, each by its name: what its host runs
/// an instance of.
///
/// Its clones are the same workflows.
#[derive(Clone)]
pub struct Workflows {
    by_name: Arc<BTreeMap<WorkflowName, Arc<dyn Declared>>>,
    waits: Backoff,
}

/// No workflow.
impl Default for Workflows {
    fn default() -> Self {
        Self {
            by_name: Arc::default(),
            waits: Self::UNREAD,
        }
    }
}

/// The names; a body shows nothing.
impl fmt::Debug for Workflows {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.by_name.keys()).finish()
    }
}

impl Workflows {
    /// How long an instance waits between two passes over what no version read
    /// so far: a minute after the first, and twice as long after each later
    /// one, up to six hours.
    ///
    /// So a wait is about as long as the instance waited before it: one that is
    /// handed to the version before while a new one is rolled out goes on soon
    /// after, and one nothing reads is come back to four times a day.
    pub const UNREAD: Backoff = Backoff::new(Duration::from_mins(1), Duration::from_hours(6));

    /// No workflow.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same, a run coming back after `waits` to an input or a step's value
    /// this version cannot read, and to an instance of a workflow it has not:
    /// [`UNREAD`](Self::UNREAD) where nothing else is chosen.
    ///
    /// While a version is rolled out, a copy of the one before may be handed
    /// what the new one wrote, and the next pass may be the new one's. No pass
    /// is the last: such an instance waits and never fails, as a version that
    /// reads it may be live already, or be the next. No wait is spread, as a
    /// host that knows a sleep by its length is to find the same one on every
    /// run.
    #[must_use]
    pub const fn unread(mut self, waits: Backoff) -> Self {
        self.waits = waits;
        self
    }

    /// The same, with `workflow`.
    ///
    /// # Errors
    ///
    /// [`DoubledWorkflow`] where there is a workflow of its name already: which of
    /// the two an instance is of could not be told.
    pub fn with<I, B>(self, workflow: Workflow<I, B>) -> Result<Self, DoubledWorkflow>
    where
        I: Record + Send + 'static,
        B: Body<I> + 'static,
    {
        let name = workflow.flow.name.clone();
        if self.by_name.contains_key(&name) {
            return Err(DoubledWorkflow(name));
        }
        let mut by_name = (*self.by_name).clone();
        by_name.insert(name, Arc::new(workflow));
        Ok(Self {
            by_name: Arc::new(by_name),
            waits: self.waits,
        })
    }

    /// The name of each, in order.
    pub fn names(&self) -> impl Iterator<Item = &WorkflowName> {
        self.by_name.keys()
    }

    /// One run of the instance `id` of the workflow `workflow`, whose
    /// input was kept as `input`, its steps recorded in `journal` and each
    /// wait spread by a draw from `random`: what a host calls for each run
    /// of an instance, after a start and after each restart.
    ///
    /// Where there is no workflow of the name, or the input is none of its, the
    /// instance waits for a version that has it or reads it, and the run answers
    /// the journal's own stop, asleep, as [`unread`](Self::unread) says.
    #[must_use]
    pub fn run(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
        input: &[u8],
        journal: impl DynJournal + Send + 'static,
        random: impl Random + Send + 'static,
    ) -> Running {
        let steps = Steps::new(workflow, id, journal, random, self.waits);
        let Some(declared) = self.by_name.get(workflow) else {
            return Running::new(
                async move { Err(steps.unread("workflow", "has its workflow").await) },
            );
        };
        declared.run(steps, input)
    }
}

/// A workflow added to an application that has one of its name already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubledWorkflow(pub(crate) WorkflowName);

impl DoubledWorkflow {
    /// The name the application has two workflows of.
    #[must_use]
    pub const fn name(&self) -> &WorkflowName {
        &self.0
    }

    /// The error's kind, `doubled`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "doubled"
    }
}

impl DoubledWorkflow {
    fn message(&self) -> Message<'_> {
        messages::doubled(self.0.as_str())
    }
}

lunarlight_said::says!(DoubledWorkflow);

impl std::error::Error for DoubledWorkflow {}

#[cfg(test)]
mod tests;
