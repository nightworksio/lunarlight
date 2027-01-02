//! `schedule`: when a cron expression or an interval fires and whether a
//! quiet window holds, each read on the wall clock of a zone, as the
//! bridge's module writes them. A zone is made once and kept, from the
//! bytes of its file or, with the feature `zones`, by its name.

use lunarlight_bridge::Instant;
use lunarlight_bridge::schedule as bridge;
use pyo3::prelude::*;

use crate::failure::{Result, guarded};

/// Adds the class and the functions of `schedule` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> Result<()> {
    module.add_class::<Zone>()?;
    module.add_function(wrap_pyfunction!(schedule_cron, module)?)?;
    module.add_function(wrap_pyfunction!(schedule_interval, module)?)?;
    Ok(())
}

/// A time zone, which every question of a wall clock is asked of.
#[pyclass(frozen, module = "lunarlight_native")]
pub(crate) struct Zone(bridge::Zone);

#[pymethods]
impl Zone {
    /// The zone the database the build carries names `name`, in any case.
    #[cfg(feature = "zones")]
    #[staticmethod]
    fn named(name: &str) -> Result<Self> {
        guarded(|| bridge::Zone::named(name).map(Self))
    }

    /// The zone whose file in the time zone database is `data`.
    #[staticmethod]
    fn tzif(data: &[u8]) -> Result<Self> {
        guarded(|| bridge::Zone::tzif(data).map(Self))
    }

    /// The first instants an expression fires at, as the JSON `firing`
    /// asks, as a JSON list.
    fn fires(&self, firing: &str) -> Result<String> {
        guarded(|| self.0.fires(firing))
    }

    /// The stretch of a window of every day each instant the JSON `asked`
    /// names is in or comes before, as a JSON list.
    fn quiet(&self, asked: &str) -> Result<String> {
        guarded(|| self.0.quiet(asked))
    }

    /// The same of a window of chosen days of the week, as JSON.
    fn weekly(&self, asked: &str) -> Result<String> {
        guarded(|| self.0.weekly(asked))
    }

    /// The instant the time on the wall clock the JSON `placed` writes
    /// stands for, in milliseconds since the Unix epoch, or `None` past the
    /// last instant there is.
    fn instant(&self, placed: &str) -> Result<Option<i64>> {
        guarded(|| {
            let at = self.0.instant(placed)?;
            Ok(at.map(Instant::milliseconds))
        })
    }
}

/// The expression `text`, read, as JSON.
#[pyfunction]
fn schedule_cron(text: &str) -> Result<String> {
    guarded(|| bridge::cron(text))
}

/// The first instants an interval fires at, as the JSON `asked` asks, as a
/// JSON list.
#[pyfunction]
fn schedule_interval(asked: &str) -> Result<String> {
    guarded(|| bridge::interval(asked))
}
