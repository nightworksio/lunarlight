//! `redact`: the bridge's redactor, its stream, the gate, the matching by
//! shape and the values learned, each a class holding the bridge's own, and
//! its functions, in `asked`, as `redact_<function>`. The rules and every value
//! are JSON, as the bridge's module writes them, and each secret they name is
//! handed beside them.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lunarlight_bridge::Failure as Failed;
use lunarlight_bridge::Instant;
use lunarlight_bridge::redact as bridge;
use lunarlight_bridge::secret::Secret;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList};

use crate::clock::Clock;
use crate::failure::{Result, answered, guarded, guarded_over};
use crate::secrets::{Lent, held, lent, named, texts};

mod asked;

/// Adds the classes and functions of `redact` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> Result<()> {
    module.add_class::<Redactor>()?;
    module.add_class::<Stream>()?;
    module.add_class::<Gate>()?;
    module.add_class::<Alike>()?;
    module.add_class::<Learned>()?;
    module.add("REDACT_MARKER", bridge::MARKER)?;
    module.add("REDACT_MOST_VALUES", bridge::MOST_VALUES)?;
    module.add("REDACT_REFERENCE_MOST_BYTES", bridge::MOST_REFERENCE_BYTES)?;
    let most_word = bridge::MOST_REFERENCE_WORD_BYTES;
    module.add("REDACT_REFERENCE_MOST_WORD_BYTES", most_word)?;
    asked::register(module)
}

/// A redactor, made once from its rules and used for every text.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Redactor(bridge::Redactor);

#[cfg(feature = "trace")]
impl Redactor {
    /// The bridge's redactor, which a trace's texts pass through.
    pub(crate) const fn bridge(&self) -> &bridge::Redactor {
        &self.0
    }
}

#[pymethods]
impl Redactor {
    /// The redactor the JSON `rules` describe, each value they know the
    /// one at its place in `values`, named by the name at the same place in
    /// `names`, where it is given one.
    #[new]
    #[pyo3(signature = (rules, values = Vec::new(), names = None))]
    fn new(rules: &str, values: Vec<Lent>, names: Option<&Bound<'_, PyList>>) -> Result<Self> {
        let secrets = named(values, names)?;
        guarded(|| bridge::Redactor::new(rules, &lent(&secrets)).map(Self))
    }

    /// `text` without what the rules match, and the report, as JSON.
    fn text(&self, text: &str) -> Result<String> {
        guarded_over(text.len(), || Ok(self.0.text(text)))
    }

    /// Each text of the JSON list `texts`, as `text` answers it, as a JSON
    /// list.
    fn texts(&self, texts: &str) -> Result<String> {
        guarded_over(texts.len(), || self.0.texts(texts))
    }

    /// What `text` answers takes out of `text`, as a list of texts: each a
    /// credential, handed as a text of its own, never inside JSON.
    fn taken(&self, text: &str) -> Result<Vec<String>> {
        guarded_over(text.len(), || Ok(texts(&self.0.taken(text))))
    }

    /// The name of each known value it does not look for, as it is shorter than
    /// the rules say, as a JSON list: null for one without a name.
    fn left_out(&self) -> Result<String> {
        answered(|| self.0.left_out())
    }

    /// Each secret the rules find in `text`, as a JSON list of
    /// `{ "rule", "offset", "line" }`.
    fn scan(&self, text: &str) -> Result<String> {
        guarded_over(text.len(), || Ok(self.0.scan(text)))
    }

    /// The JSON `value` without what the rules match, and the report, as
    /// JSON.
    fn value(&self, value: &str) -> Result<String> {
        guarded_over(value.len(), || self.0.value(value))
    }

    /// A stream, which reads lines of up to `longest_line` bytes whole
    /// where that is given.
    #[pyo3(signature = (longest_line = None))]
    fn stream(&self, longest_line: Option<usize>) -> Result<Stream> {
        answered(|| Stream(Mutex::new(self.0.stream(longest_line))))
    }
}

/// A chunked scrubber, which answers as the text does wherever its input
/// is cut. One whose call broke off answers `fault` from then on.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Stream(Mutex<bridge::Stream>);

#[pymethods]
impl Stream {
    /// The redacted bytes that no later piece can change.
    fn push<'py>(&self, py: Python<'py>, piece: &[u8]) -> Result<Bound<'py, PyBytes>> {
        let pushed = guarded_over(piece.len(), || {
            self.held().map(|mut stream| stream.push(piece))
        })?;
        Ok(PyBytes::new(py, &pushed))
    }

    /// The rest.
    fn finish<'py>(&self, py: Python<'py>) -> Result<Bound<'py, PyBytes>> {
        let rest = guarded(|| self.held().map(|mut stream| stream.finish()))?;
        Ok(PyBytes::new(py, &rest))
    }

    /// What was removed so far, by rule, as JSON.
    fn report(&self) -> Result<String> {
        guarded(|| self.held().map(|stream| stream.report()))
    }
}

impl Stream {
    /// The bridge's stream, for one call at a time, or `fault` where a
    /// call broke off inside it: what it holds may be half written, and a
    /// scrubber that went on from there could let bytes it held back out
    /// unredacted.
    fn held(&self) -> Result<MutexGuard<'_, bridge::Stream>, Failed> {
        self.0
            .lock()
            .map_err(|_| Failed::new(Failed::FAULT, Failed::FAULT_SAID))
    }
}

/// What looks for known secrets, however a text writes them.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Gate(bridge::Gate);

#[pymethods]
impl Gate {
    /// A gate for the secrets `values`.
    #[new]
    fn new(values: Vec<Lent>) -> Result<Self> {
        let secrets = held(values, &[]);
        guarded(|| bridge::Gate::new(&lent(&secrets)).map(Self))
    }

    /// Whether `text` holds a secret, however it is written in it.
    fn finds(&self, text: &[u8]) -> Result<bool> {
        guarded_over(text.len(), || Ok(self.0.finds(text)))
    }

    /// `text`, where it holds no secret.
    fn check(&self, text: &str) -> Result<String> {
        guarded_over(text.len(), || self.0.check(text))
    }

    /// `text` redacted by `redactor`, where what is left holds no secret.
    fn redacted(&self, redactor: &Redactor, text: &str) -> Result<String> {
        guarded_over(text.len(), || self.0.redacted(&redactor.0, text))
    }
}

/// Which values are held to their shape alone.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Alike(bridge::Alike);

#[pymethods]
impl Alike {
    /// Every value held to itself, but a UUID where `uuids`, a text of each
    /// number of hexadecimal digits in `hex`, and an RFC 3339 moment where
    /// `moments`, each to its shape.
    #[new]
    fn new(uuids: bool, hex: Vec<u32>, moments: bool) -> Result<Self> {
        answered(move || Self(bridge::Alike::new(uuids, &hex, moments)))
    }

    /// The pointers of the first difference of the JSON `taken` from the
    /// JSON `held`, as a JSON list, or `null` where they are alike.
    fn difference(&self, held: &str, taken: &str) -> Result<String> {
        guarded_over(held.len(), || self.0.difference(held, taken))
    }
}

/// Values learned while the process runs, removed by the redactor it hands
/// out. Each method that sets something answers a new object with the same
/// values, so calls chain, and is refused once a value is learned.
///
/// The values are behind a lock, under which the engine reads the time,
/// so a method that may read it reads the clock first, as `clock` says, and
/// each lets go of the interpreter while it waits for the lock.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Learned {
    held: bridge::Learned,
    clock: Timed,
}

/// The clock the values are let go by, or none, shared as the values and
/// every setting are by each object made from the same `Learned`.
type Timed = Arc<Mutex<Option<Arc<Clock>>>>;

impl Learned {
    /// `held`, read by the same clock as this.
    fn with(&self, held: bridge::Learned) -> Self {
        Self {
            held,
            clock: Arc::clone(&self.clock),
        }
    }

    /// The same values, let go by `clock`, or by none.
    ///
    /// # Errors
    ///
    /// A `request` once a value is learned, and the clock is the one it was.
    fn timed_by(&self, py: Python<'_>, clock: Option<Clock>) -> Result<Self, Failed> {
        let told = clock
            .as_ref()
            .map_or_else(bridge::Told::new, |clock| clock.told().clone());
        // A clock that is never told the time tells none, at which no value is
        // let go: the values are held for good.
        let held = py.detach(|| self.held.told(&told))?;
        *self.clock.lock().unwrap_or_else(PoisonError::into_inner) = clock.map(Arc::new);
        Ok(self.with(held))
    }

    /// Tells the engine the time where it has a clock, before a method
    /// that may read it takes the lock. The clock is read with no lock
    /// held, so it may call back into these values.
    fn read(&self, py: Python<'_>) {
        let clock = self
            .clock
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(clock) = clock {
            clock.read(py);
        }
    }
}

/// `secret`, expiring `expires` milliseconds after the Unix epoch where it is
/// given that.
///
/// # Errors
///
/// A `request` for an instant the engine does not hold.
fn expiring(secret: Secret, expires: Option<i64>) -> Result<Secret, Failed> {
    let expires = expires.map(Instant::of).transpose()?;
    Ok(secret.with_expires_if(expires))
}

#[pymethods]
impl Learned {
    /// Values learned for a redactor of the JSON `rules`, each value they
    /// know handed as a redactor's is, each value learned left alone where
    /// it is shorter than `shortest` characters.
    #[new]
    #[pyo3(signature = (rules, shortest, values = Vec::new(), names = None))]
    fn new(
        rules: &str,
        shortest: u32,
        values: Vec<Lent>,
        names: Option<&Bound<'_, PyList>>,
    ) -> Result<Self> {
        let secrets = named(values, names)?;
        let held = guarded(|| bridge::Learned::new(rules, shortest, &lent(&secrets)))?;
        Ok(Self {
            held,
            clock: Arc::default(),
        })
    }

    /// The same, letting go of a value by the clock `now` reads: a function
    /// that answers the whole milliseconds since the Unix epoch, read before
    /// each method that may need the time. One that raises, or answers no
    /// whole number or one the engine does not hold, tells no time, at which
    /// no value is let go.
    fn timed(&self, py: Python<'_>, now: Py<PyAny>) -> Result<Self> {
        guarded(|| self.timed_by(py, Some(Clock::new(now))))
    }

    /// The same values, let go by no clock: each is held for good.
    fn for_good(&self, py: Python<'_>) -> Result<Self> {
        guarded(|| self.timed_by(py, None))
    }

    /// The same, holding a value `seconds` past its expiry.
    fn margin(&self, py: Python<'_>, seconds: u64) -> Result<Self> {
        guarded(|| py.detach(|| self.held.margin(seconds).map(|held| self.with(held))))
    }

    /// The same, holding a value that was only sent for `seconds`.
    fn retained(&self, py: Python<'_>, seconds: u64) -> Result<Self> {
        guarded(|| py.detach(|| self.held.retained(seconds).map(|held| self.with(held))))
    }

    /// The same, taking `many` values for many.
    fn crowded_past(&self, py: Python<'_>, many: u32) -> Result<Self> {
        guarded(|| py.detach(|| self.held.crowded_past(many).map(|held| self.with(held))))
    }

    /// The same, removing each value in every spelling as well.
    fn spelled(&self, py: Python<'_>) -> Result<Self> {
        guarded(|| py.detach(|| self.held.spelled().map(|held| self.with(held))))
    }

    /// The secret `value`, reported under `name` where it is given one,
    /// held for as long as the process runs, or until it can no longer be
    /// valid where it expires `expires` milliseconds after the Unix epoch.
    #[pyo3(signature = (value, name = None, expires = None))]
    fn keep(
        &self,
        py: Python<'_>,
        value: &[u8],
        name: Option<&str>,
        expires: Option<i64>,
    ) -> Result<()> {
        let secret = guarded(|| expiring(Secret::new(value, name), expires))?;
        self.read(py);
        guarded(|| py.detach(|| self.held.keep(&secret)))
    }

    /// The same secret, held until it expires `expires` milliseconds after
    /// the Unix epoch, and can no longer be valid.
    #[pyo3(signature = (value, name, expires))]
    fn keep_until(
        &self,
        py: Python<'_>,
        value: &[u8],
        name: Option<&str>,
        expires: i64,
    ) -> Result<()> {
        let secret = Secret::new(value, name);
        let expires = guarded(|| Instant::of(expires))?;
        self.read(py);
        guarded(|| py.detach(|| self.held.keep_until(&secret, expires)))
    }

    /// Every secret of the text the JSON `text` writes, a list of
    /// `{ "plain": text }` and `{ "secret": place }`, each secret the one at
    /// its place in `values`, named by the name at the same place in
    /// `names` and expiring at the milliseconds at the same place in
    /// `expires`, where it is given them, held until it can no longer be
    /// valid.
    #[pyo3(signature = (text, values = Vec::new(), names = None, expires = Vec::new()))]
    fn sent(
        &self,
        py: Python<'_>,
        text: &str,
        values: Vec<Lent>,
        names: Option<&Bound<'_, PyList>>,
        expires: Vec<Option<i64>>,
    ) -> Result<()> {
        let secrets = named(values, names)?;
        let mut expires = expires.into_iter();
        let secrets = guarded(|| {
            let secrets = secrets.into_iter();
            let each = secrets.map(|secret| expiring(secret, expires.next().flatten()));
            each.collect::<Result<Vec<Secret>, Failed>>()
        })?;
        self.read(py);
        guarded(|| py.detach(|| self.held.sent(text, &lent(&secrets))))
    }

    /// How many values are many, for a caller to warn as it nears it.
    fn many(&self, py: Python<'_>) -> Result<usize> {
        answered(|| py.detach(|| self.held.many()))
    }

    /// How many values are held, where more are held than are many, told
    /// once each time it becomes so.
    fn crowded(&self, py: Python<'_>) -> Result<Option<usize>> {
        self.read(py);
        answered(|| py.detach(|| self.held.crowded()))
    }

    /// A redactor of the rules and every value held now.
    fn redactor(&self, py: Python<'_>) -> Result<Redactor> {
        self.read(py);
        guarded(|| py.detach(|| self.held.redactor().map(Redactor)))
    }

    /// A gate for every value held now of at least the shortest length.
    fn gate(&self, py: Python<'_>) -> Result<Gate> {
        self.read(py);
        guarded(|| py.detach(|| self.held.gate().map(Gate)))
    }
}
