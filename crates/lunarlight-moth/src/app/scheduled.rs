//! An application's scheduled jobs: declared, listed for its host's own
//! trigger, asked for the moment the application names, and run by their
//! names.

use std::error::Error;
use std::future::Future;
use std::sync::Arc;
use std::time::SystemTime;

use lunarlight_schedule::When;

use super::App;
use crate::held::Hold;
use crate::jobs::{self, Fired, Job, JobError};
use crate::wake::{Done, Wake};
use crate::watch::{self, Ended};
use lunarlight_log::{Level, field};

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, with the job `name` doing `job` at each instant of
    /// `when`: a `lunarlight_schedule` `Schedule`, a cron expression on a
    /// zone's wall clock, or an `Interval`, every so many minutes.
    ///
    /// ```
    /// use lunarlight_moth::App;
    /// use lunarlight_schedule::Interval;
    ///
    /// let app = App::new(()).schedule("sweep", Interval::minutes(90)?, |_, fired| async move {
    ///     fired.logger().info("swept");
    ///     Ok::<(), std::io::Error>(())
    /// })?;
    /// assert_eq!(app.jobs().count(), 1);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// Either names its instants whatever process reads it. A run that lasts
    /// past the next instant, a host that slept and two processes at once are
    /// each the host's to deal with, as the specification of Moth's hosts says
    /// of each. The instant a run is handed is the same in all of them, so a
    /// job whose work is to be done once claims it by its name and that.
    ///
    /// The core keeps no clock and no timer, as it reaches no runtime: a
    /// host reads the application's [`jobs`](Self::jobs) and maps each to
    /// a trigger of its own, a platform's cron or a timer it sleeps on, and
    /// [`fire`](Self::fire)s the job by its name when it goes off. The job
    /// is handed the context and what fired it, the instant it was due at
    /// among it.
    ///
    /// A job answers what [`Done`] says: nothing, or the job it leaves to be
    /// run later.
    ///
    /// # Errors
    ///
    /// [`JobError::Repeated`] where the application has a job of the name
    /// already, which a host could not tell from it.
    pub fn schedule<J, F, R, E>(
        mut self,
        name: impl Into<String>,
        when: impl Into<When>,
        job: J,
    ) -> Result<Self, JobError>
    where
        J: Fn(Arc<C>, Fired) -> F + Send + Sync + 'static,
        F: Future<Output = Result<R, E>> + Send + 'static,
        R: Done,
        E: Error + Send + Sync + 'static,
    {
        let name = self.unrepeated(name.into())?;
        self.jobs.push(Job::new(name, when.into(), job));
        Ok(self)
    }

    /// The application, with the job `name` doing `job` at the moment
    /// `moment` names: beside a cron schedule and an interval, a job whose
    /// instant the application knows only as it runs, such as the earliest
    /// of the posts it holds back.
    ///
    /// ```
    /// use std::time::{Duration, SystemTime};
    ///
    /// use lunarlight_moth::App;
    ///
    /// let held = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    /// let app = App::new(held).schedule_at(
    ///     "post",
    ///     |earliest| async move { Ok::<_, std::io::Error>(Some(*earliest)) },
    ///     |_, fired| async move {
    ///         fired.logger().info("posted");
    ///         Ok::<(), std::io::Error>(())
    ///     },
    /// )?;
    /// assert_eq!(app.moments().collect::<Vec<_>>(), ["post"]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// `moment` is asked each time the host looks, and names the instant the
    /// job is next to run at, or none where there is nothing to run; it may
    /// read a store, and name another moment each time. Where it names one
    /// that has come, the job is fired for it: [`Fired::due`] is that moment.
    /// A job that leaves its moment where it was, as one that failed does, is
    /// fired for it again at the host's next look.
    ///
    /// A host that keeps a timer of its own looks once it starts, once a job
    /// ran, and once a minute, and sleeps until the moment named where that
    /// comes first. A moment named sooner while it sleeps, as where a request
    /// holds a new post back, is seen at the next look, up to a minute late.
    /// To have it seen at once, leave a [`Wake`] of the job at that moment, on
    /// the answer or as what a job answers, once the moment is written:
    ///
    /// ```
    /// use std::time::SystemTime;
    ///
    /// use lunarlight_moth::{Response, Wake};
    ///
    /// /// The answer to a request that held a post back until `at`.
    /// fn held(at: SystemTime) -> Response {
    ///     let mut answer = Response::new(b"held".to_vec());
    ///     Wake::at("post", at).on(&mut answer);
    ///     answer
    /// }
    /// # drop(held(SystemTime::UNIX_EPOCH));
    /// ```
    ///
    /// A native process then runs the job at that moment, and once: the run of
    /// the moment does what the wake asked for. Of two that share a database,
    /// one runs it, and the other finds both taken.
    ///
    /// A run that is cut as its process ends is not begun again for that look,
    /// but a moment the run left where it was is, at the next one: so the job
    /// runs until the work is done where the moment is read of what is left to
    /// do. A [`Wake`] alone is run at most once, and a job of a schedule at most
    /// once for each of its instants.
    ///
    /// A host woken by a trigger of its platform's looks each
    /// time the trigger fires, so the job runs no sooner than that. Either
    /// asks [`moment`](Self::moment) or [`moments_due`](Self::moments_due);
    /// one that runs no job refuses to start the application, as it refuses
    /// one of a schedule.
    ///
    /// Of two processes that serve the same application over a database they
    /// share, a host that keeps `lunarlight-ledger`'s table there has one
    /// fire the job for the moment, as it has one fire a job of a schedule
    /// for its instant. Two that share none each fire it: which of them does
    /// the work is the job's to claim, by its name and that moment.
    ///
    /// # Errors
    ///
    /// [`JobError::Repeated`] where the application has a job of the name
    /// already, of a schedule or of a moment.
    pub fn schedule_at<M, G, D, J, F, R, E>(
        mut self,
        name: impl Into<String>,
        moment: M,
        job: J,
    ) -> Result<Self, JobError>
    where
        M: Fn(Arc<C>) -> G + Send + Sync + 'static,
        G: Future<Output = Result<Option<SystemTime>, D>> + Send + 'static,
        D: Error + Send + Sync + 'static,
        J: Fn(Arc<C>, Fired) -> F + Send + Sync + 'static,
        F: Future<Output = Result<R, E>> + Send + 'static,
        R: Done,
        E: Error + Send + Sync + 'static,
    {
        let name = self.unrepeated(name.into())?;
        self.jobs.push(Job::at(name, moment, job));
        Ok(self)
    }

    /// `name`, where the application has no job of it yet.
    fn unrepeated(&self, name: String) -> Result<String, JobError> {
        if self.jobs.iter().any(|job| job.name == name) {
            return Err(JobError::Repeated { name });
        }
        Ok(name)
    }

    /// Whether it has a job, of a schedule or of a moment, which a host
    /// that runs none would leave undone.
    pub(crate) fn has_jobs(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// Its jobs of a schedule or an interval, each its name and when it
    /// fires, in the order they were added: what a host maps to its
    /// triggers. A job of a moment is one of [`moments`](Self::moments).
    pub fn jobs(&self) -> impl Iterator<Item = (&str, &When)> {
        self.jobs
            .iter()
            .filter_map(|job| Some((job.name.as_str(), job.when()?)))
    }

    /// The names of its jobs of a moment, in the order they were added: what
    /// a host asks [`moment`](Self::moment) of, or maps to a trigger of its
    /// own that looks.
    pub fn moments(&self) -> impl Iterator<Item = &str> {
        self.jobs
            .iter()
            .filter(|job| job.is_moment())
            .map(|job| job.name.as_str())
    }

    /// The moment its job `name` is next to run at, as the application names
    /// it now: none where it names none, where it has no job of a moment of
    /// the name, and where the moment could not be read, which the
    /// application logs. It borrows nothing of the application, so a host
    /// can spawn it.
    pub fn moment(
        &self,
        name: &str,
    ) -> impl Future<Output = Option<SystemTime>> + Send + use<C, K> {
        let job = self.jobs.iter().find(|job| job.name == name);
        let asked = job.and_then(|job| job.moment(Arc::clone(&self.context)));
        let logger = self.pipeline.logger(None, None);
        let name = name.to_owned();
        async move {
            let Ok(moment) = asked?.await else {
                // The fault's own words may quote what it read, so the line
                // names the job alone, as a failed run's does.
                let named = field("moth.job.name", name.as_str()).said();
                let text = format!("the moment of the job `{name}` could not be read");
                logger.write_own(Level::Error, &text, &[named]);
                return None;
            };
            moment
        }
    }

    /// Each of its jobs of a moment whose moment has come by `now`, with that
    /// moment, in the order they were added: what a host fires each time a
    /// trigger of its platform's wakes it.
    pub fn moments_due(
        &self,
        now: SystemTime,
    ) -> impl Future<Output = Vec<(String, SystemTime)>> + Send + use<C, K> {
        let asked: Vec<_> = self
            .moments()
            .map(|name| (name.to_owned(), self.moment(name)))
            .collect();
        async move {
            let mut due = Vec::new();
            for (name, moment) in asked {
                if let Some(at) = moment.await.filter(|at| *at <= now) {
                    due.push((name, at));
                }
            }
            due
        }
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
            .jobs()
            .flat_map(|(name, when)| jobs::fires(when, after, until).map(move |at| (name, at)))
            .collect();
        due.sort_by_key(|(_, at)| *at);
        due
    }

    /// The job that is due first after `after`, and its instant, the first
    /// added of those due at once: what a host that keeps a timer of its
    /// own sleeps until.
    #[must_use]
    pub fn next_due(&self, after: SystemTime) -> Option<(&str, SystemTime)> {
        self.jobs()
            .filter_map(|(name, when)| jobs::next(when, after).map(|at| (name, at)))
            .min_by_key(|(_, at)| *at)
    }

    /// Runs the job `name` for the instant `due`, and logs that it ran or
    /// that it failed. The run borrows nothing of the application, so a
    /// host can spawn it.
    ///
    /// It answers the job the run leaves to be run later, where it leaves one,
    /// which the host does with what it does with one an answer carries.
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
    ) -> impl Future<Output = Result<Option<Wake>, JobError>> + Send + use<C, K> {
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
                Ok(wake) => {
                    logger.write_own(Level::Info, &format!("the job `{name}` ran"), &[named]);
                    watch::ended(watching, &Ended::Ran);
                    Ok(wake)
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
