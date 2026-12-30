//! Which of the processes that share a database runs a scheduled job: the
//! one that claims the run in the ledger that database keeps.

use lunarlight_clock::Timestamp;
use lunarlight_ledger::{Ledger, LedgerError, Taken};
use lunarlight_moth::LOOK_EVERY;
use lunarlight_moth_hyper::jobs::{Turn, Turns};
use lunarlight_schedule::When;
use lunarlight_store::Sql;

/// A process that runs a job where it claims the run in the ledger of the
/// database it shares, for the last instant the job missed or the moment the
/// application named: of several processes that wake for one instant, one
/// runs it.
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
