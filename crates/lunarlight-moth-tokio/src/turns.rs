//! Which of the processes that share a database runs a job whose instant came:
//! the one that claims the run in the ledger that database keeps, which holds
//! the wakes of the jobs as well.

use lunarlight_clock::Timestamp;
use lunarlight_ledger::{Ledger, LedgerError, Taken};
use lunarlight_moth::LOOK_EVERY;
use lunarlight_moth_hyper::jobs::{Kept, Turn, Turns};
use lunarlight_schedule::When;
use lunarlight_store::Sql;

/// A process that runs a job where it claims the run in the ledger of the
/// database it shares, for the last instant the job missed or the moment the
/// application named: of several processes that wake for one instant, one
/// runs it. A wake is held in the ledger too, so any of them may run it, one
/// does, and none is lost with the process that took the answer it was on.
pub(crate) struct Shared<S>(pub(crate) Ledger<S>);

impl<S: Sql + Send + 'static> Turns for Shared<S> {
    async fn turn(&self, name: &str, when: &When, _: Timestamp, now: Timestamp) -> Turn {
        let taken = match self.0.read().await {
            Ok(entries) => self.0.take(&entries, name, when, now).await,
            Err(broke) => Err(broke),
        };
        turned(name, taken)
    }

    async fn moment(&self, name: &str, moment: Timestamp, now: Timestamp) -> Turn {
        let taken = match self.0.read().await {
            Ok(entries) => {
                let taken = self.0.take_moment(&entries, name, moment, LOOK_EVERY, now);
                taken.await
            }
            Err(broke) => Err(broke),
        };
        turned(name, taken)
    }

    async fn woken(&self, name: &str, at: Timestamp, now: Timestamp) -> Turn {
        turned(name, self.0.take_wake(name, at, now).await)
    }

    async fn keep(&self, name: &str, at: Timestamp) -> Result<(), String> {
        let held = self.0.wake(name, at).await;
        held.map_err(|broke| format!("the job `{name}` is not woken at {at}: {broke}"))
    }

    async fn kept(&self, by: Timestamp) -> Result<Kept, String> {
        let wakes = self.0.wakes(by).await;
        let wakes =
            wakes.map_err(|broke| format!("no wake another process left is run: {broke}"))?;
        Ok(Kept {
            unreadable: wakes.unreadable(),
            wakes: wakes.all().map(|(job, at)| (job.to_owned(), at)).collect(),
        })
    }

    async fn forget(&self, jobs: &[String], now: Timestamp) -> Result<u64, String> {
        let jobs: Vec<&str> = jobs.iter().map(String::as_str).collect();
        let forgotten = self.0.forget(&jobs, now).await;
        forgotten.map_err(|broke| format!("the wakes of no job are not let go of: {broke}"))
    }

    fn lasts(&self) -> bool {
        true
    }
}

/// What the process does with `name`, as the ledger answered its take.
fn turned(name: &str, taken: Result<Taken, LedgerError>) -> Turn {
    match taken {
        Ok(Taken::Run(due)) => Turn::Run(due),
        Ok(_) => Turn::Pass,
        Err(broke) => Turn::Broke(format!("the job `{name}` did not run: {broke}")),
    }
}

#[cfg(test)]
mod tests;
