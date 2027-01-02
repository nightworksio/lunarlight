//! `cassette`: the bridge's cassette, replay and recorder, each a class
//! holding the bridge's own. A request, an answer, a scrub and the rules of
//! a replay are JSON, as the bridge's module writes them, and each secret
//! they name is handed beside them. A recorder sends through the host's own
//! client, asked through the question loop.

use lunarlight_bridge::cassette as bridge;
use pyo3::prelude::*;
use pyo3::types::PyList;

use crate::clock::Clock;
use crate::failure::{Result, answered, guarded, guarded_over};
use crate::secrets::{Lent, lent, named};
use crate::task::written;

/// Adds the classes of `cassette` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> Result<()> {
    module.add_class::<Cassette>()?;
    module.add_class::<Replay>()?;
    module.add_class::<Recorder>()?;
    Ok(())
}

/// Recorded HTTP exchanges.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Cassette(bridge::Cassette);

#[pymethods]
impl Cassette {
    /// The cassette the text of a file holds, read within the JSON
    /// `limits`.
    #[staticmethod]
    fn read(text: &str, limits: &str) -> Result<Self> {
        guarded_over(text.len(), || {
            bridge::Cassette::read(text, limits).map(Self)
        })
    }

    /// What it holds, as JSON.
    fn exchanges(&self) -> Result<String> {
        answered(|| self.0.exchanges())
    }

    /// The text of its file.
    fn written(&self) -> Result<String> {
        guarded(|| self.0.written())
    }

    /// The cassette, scrubbed by the JSON `scrub`, each secret it names the
    /// one at its place in `values`, named by the name at the same place in
    /// `names`, where it is given one.
    #[pyo3(signature = (scrub, values = Vec::new(), names = None))]
    fn scrubbed(
        &self,
        scrub: &str,
        values: Vec<Lent>,
        names: Option<&Bound<'_, PyList>>,
    ) -> Result<Self> {
        let secrets = named(values, names)?;
        guarded(|| self.0.scrubbed(scrub, &lent(&secrets)).map(Self))
    }
}

/// A cassette played back.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Replay(bridge::Replay);

#[pymethods]
impl Replay {
    /// A replay of `cassette` by the JSON `rules`.
    #[new]
    fn new(cassette: &Cassette, rules: &str) -> Result<Self> {
        guarded(|| bridge::Replay::new(&cassette.0, rules).map(Self))
    }

    /// The answer to the JSON `request`, as JSON, each secret it names the
    /// one at its place in `values`, named as a scrub's are.
    #[pyo3(signature = (request, values = Vec::new(), names = None))]
    fn send(
        &self,
        request: &str,
        values: Vec<Lent>,
        names: Option<&Bound<'_, PyList>>,
    ) -> Result<String> {
        let secrets = named(values, names)?;
        guarded_over(request.len(), || self.0.send(request, &lent(&secrets)))
    }

    /// Fails where a request was none the cassette holds, or an exchange
    /// that had to be asked for was not.
    fn finish(&self) -> Result<()> {
        guarded(|| self.0.finish())
    }
}

/// What sends each request through the host's client and records it. The
/// engine reads the time behind a lock, so each method that may need it
/// reads the clock first, as `clock` says, and lets go of the interpreter
/// while it waits for the lock.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Recorder {
    held: bridge::Recorder,
    clock: Clock,
}

#[pymethods]
impl Recorder {
    /// A recorder of the JSON `recording`, each secret its scrub names the
    /// one at its place in `values`, named as a scrub's are, dated by the
    /// clock `now` reads: a function that answers the whole milliseconds
    /// since the Unix epoch, read before each method that may need the time.
    /// One that raises, or answers no whole number or one the engine does not
    /// hold, dates what is recorded at no time.
    #[new]
    fn new(
        recording: &str,
        values: Vec<Lent>,
        names: Option<&Bound<'_, PyList>>,
        now: Py<PyAny>,
    ) -> Result<Self> {
        let secrets = named(values, names)?;
        let clock = Clock::new(now);
        let told = clock.told().clone();
        let held =
            guarded(|| bridge::Recorder::new(recording, &lent(&secrets), move || told.now()))?;
        Ok(Self { held, clock })
    }

    /// Sends the JSON `request` through the host's client, asked by the
    /// `Task` it answers, and records it with its answer: the response, as
    /// JSON.
    #[pyo3(signature = (request, values = Vec::new(), names = None))]
    fn send(
        &self,
        py: Python<'_>,
        request: &str,
        values: Vec<Lent>,
        names: Option<&Bound<'_, PyList>>,
    ) -> Result<Py<PyAny>> {
        let secrets = named(values, names)?;
        self.clock.read(py);
        let step = answered(|| py.detach(|| self.held.send(request, &lent(&secrets))))?;
        written(py, step)
    }

    /// Reads the clock for the time the engine reads next: the package
    /// calls it once the client has answered, before the answer is handed
    /// on, so how long an answer took is told.
    fn read_clock(&self, py: Python<'_>) {
        self.clock.read(py);
    }

    /// What was recorded, scrubbed.
    fn cassette(&self, py: Python<'_>) -> Result<Cassette> {
        self.clock.read(py);
        guarded(|| py.detach(|| self.held.cassette().map(Cassette)))
    }
}
