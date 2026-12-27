//! An application's scheduled jobs: declared, listed for its host's own
//! trigger, and run by their names.

use std::error::Error;
use std::future::Future;
use std::sync::Arc;
use std::time::SystemTime;

use lunarlight_schedule::Schedule;

use super::App;
use crate::held::Hold;
use crate::jobs::{self, Fired, Job, JobError};
use crate::log::{Level, field};
use crate::watch::{self, Ended};

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, with the job `name` doing `job` each time
    /// `schedule` fires.
    ///
    /// The core keeps no clock and no timer, as it reaches no runtime: a
    /// host reads the application's [`jobs`](Self::jobs) and maps each to
    /// a trigger of its own, a platform's cron or a timer it sleeps on, and
    /// [`fire`](Self::fire)s the job by its name when it goes off. The job
    /// is handed the context and what fired it, the instant it was due at
    /// among it.
    ///
    /// # Errors
    ///
    /// [`JobError::Repeated`] where the application has a job of the name
    /// already, which a host could not tell from it.
    pub fn schedule<J, F, E>(
        mut self,
        name: impl Into<String>,
        schedule: Schedule,
        job: J,
    ) -> Result<Self, JobError>
    where
        J: Fn(Arc<C>, Fired) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(), E>> + Send + 'static,
        E: Error + Send + Sync + 'static,
    {
        let name = name.into();
        if self.jobs.iter().any(|job| job.name == name) {
            return Err(JobError::Repeated { name });
        }
        self.jobs.push(Job::new(name, schedule, job));
        Ok(self)
    }

    /// Its jobs, each its name and its schedule, in the order they were
    /// added: what a host maps to its triggers.
    pub fn jobs(&self) -> impl Iterator<Item = (&str, &Schedule)> {
        self.jobs
            .iter()
            .map(|job| (job.name.as_str(), &job.schedule))
    }

    /// Each job and the instant it is due at, for every instant one fires
    /// at after `after` and no later than `until`, in the order of their
    /// instants, and of the jobs' where two are due at once: what a host
    /// fires when a trigger of its own goes off at `until`, its last at
    /// `after`.
    ///
    /// A job of every minute is due as many times as there are minutes
    /// between the two, so a host that was down a while bounds the stretch
    /// it asks for.
    #[must_use]
    pub fn due(&self, after: SystemTime, until: SystemTime) -> Vec<(&str, SystemTime)> {
        let mut due: Vec<(&str, SystemTime)> = self
            .jobs
            .iter()
            .flat_map(|job| {
                jobs::fires(&job.schedule, after, until).map(|at| (job.name.as_str(), at))
            })
            .collect();
        due.sort_by_key(|(_, at)| *at);
        due
    }

    /// The job that is due first after `after`, and its instant, the first
    /// added of those due at once: what a host that keeps a timer of its
    /// own sleeps until.
    #[must_use]
    pub fn next_due(&self, after: SystemTime) -> Option<(&str, SystemTime)> {
        self.jobs
            .iter()
            .filter_map(|job| jobs::next(&job.schedule, after).map(|at| (job.name.as_str(), at)))
            .min_by_key(|(_, at)| *at)
    }

    /// Runs the job `name` for the instant `due`, and logs that it ran or
    /// that it failed. The run borrows nothing of the application, so a
    /// host can spawn it.
    ///
    /// A host hands each run the instant it was due at, and not the one it
    /// runs at, so that a run that is late does the work of its own
    /// instant.
    ///
    /// # Errors
    ///
    /// [`JobError::Unknown`] where the application has no job of the name,
    /// and [`JobError::Failed`] where its work failed, its own error the
    /// source, which the log line leaves out as the error's `Display` does.
    pub fn fire(
        &self,
        name: &str,
        due: SystemTime,
    ) -> impl Future<Output = Result<(), JobError>> + Send + use<C, K> {
        let job = self.jobs.iter().find(|job| job.name == name);
        let running = job.map(|job| {
            let watching = self.pipeline.watching_job(name, due);
            let logger = self.pipeline.logger(None, watch::trace(&watching));
            let fired = Fired::new(name, due, logger.clone());
            (job.run(Arc::clone(&self.context), fired), watching, logger)
        });
        let name = name.to_owned();
        async move {
            let Some((running, watching, logger)) = running else {
                return Err(JobError::Unknown { name });
            };
            let named = field("moth.job.name", name.as_str()).said();
            match running.await {
                Ok(()) => {
                    logger.write_own(Level::Info, &format!("the job `{name}` ran"), &[named]);
                    watch::ended(watching, &Ended::Ran);
                    Ok(())
                }
                Err(fault) => {
                    let failed = JobError::Failed { name, fault };
                    // Its own words, which name the job and not the fault.
                    let words = field("exception.message", failed.to_string()).said();
                    logger.write_own(Level::Error, &failed.to_string(), &[named, words]);
                    watch::ended(watching, &Ended::Failed { fault: &failed });
                    Err(failed)
                }
            }
        }
    }
}
