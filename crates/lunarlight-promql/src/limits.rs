//! How much a query may cost.

use std::time::Duration;

use crate::error::Kind;
use crate::samples::SamplesError;

/// How much of a query is read, and how much answering it may cost.
///
/// A query is a line of text that may ask for every sample of a year, and
/// often comes from a person's browser. Each bound is checked before the
/// memory or the work it bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    query_bytes: usize,
    depth: usize,
    expressions: usize,
    compiled: usize,
    steps: usize,
    series: usize,
    samples: usize,
    reads: usize,
    work: usize,
    time: Duration,
}

impl Limits {
    /// The engine's own limits:
    ///
    /// - 16 KiB of a query;
    /// - expressions 128 deep, each operand of a chain a level of its own;
    /// - 100 regular expressions, each of 1 MiB of memory compiled;
    /// - 11 001 steps, the ends of the 11 000 stretches of time that
    ///   Prometheus' API allows;
    /// - 50 000 series of one selector, and of one answer;
    /// - 10 million samples, those read and those worked out together;
    /// - 500 million samples looked at in the windows of functions such as
    ///   `rate`, one counted again for each step that looks at it;
    /// - 50 million bytes of labels read by regular expressions, those of
    ///   every selector together, a byte counted again for each expression
    ///   and once for each 16 KiB that one takes compiled;
    /// - 2 minutes, as Prometheus gives a query.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            query_bytes: 16 * 1024,
            depth: 128,
            expressions: 100,
            compiled: 1024 * 1024,
            steps: 11_001,
            series: 50_000,
            samples: 10_000_000,
            reads: 500_000_000,
            work: 50_000_000,
            time: Duration::from_mins(2),
        }
    }

    /// The same limits, with a query of at most `query_bytes` bytes.
    #[must_use]
    pub const fn query_bytes(mut self, query_bytes: usize) -> Self {
        self.query_bytes = query_bytes;
        self
    }

    /// The same limits, with expressions at most `depth` deep. An operator
    /// is one deeper than the deeper of its operands, so `1 + 2 + 3` is
    /// three deep.
    #[must_use]
    pub const fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// The same limits, with at most `expressions` regular expressions in a
    /// query.
    #[must_use]
    pub const fn expressions(mut self, expressions: usize) -> Self {
        self.expressions = expressions;
        self
    }

    /// The same limits, with at most `compiled` bytes of memory for each
    /// regular expression.
    #[must_use]
    pub const fn compiled(mut self, compiled: usize) -> Self {
        self.compiled = compiled;
        self
    }

    /// The same limits, with at most `steps` steps of a query. Those of a
    /// subquery count as samples.
    #[must_use]
    pub const fn steps(mut self, steps: usize) -> Self {
        self.steps = steps;
        self
    }

    /// The same limits, with at most `series` series of each selector, and
    /// of what any expression answers.
    #[must_use]
    pub const fn series(mut self, series: usize) -> Self {
        self.series = series;
        self
    }

    /// The same limits, with at most `samples` samples: those read from the
    /// store, and a value for each series and step of each expression.
    #[must_use]
    pub const fn samples(mut self, samples: usize) -> Self {
        self.samples = samples;
        self
    }

    /// The same limits, with at most `reads` samples looked at in the
    /// windows of functions over a range.
    #[must_use]
    pub const fn reads(mut self, reads: usize) -> Self {
        self.reads = reads;
        self
    }

    /// The same limits, with at most `work` bytes of labels read by regular
    /// expressions, each label a byte longer than it is. A byte is counted
    /// again for each expression, and four, sixteen or sixty-four times for
    /// one that takes more than 16, 64 or 256 KiB compiled, since one byte
    /// may cost as much as an expression is large.
    ///
    /// The store counts it, as it is what asks them, and says so where there
    /// is no more: see [`Selection::selects`](crate::Selection::selects).
    ///
    /// # Your own number
    ///
    /// The 50 million it starts with are a guess, worked out and not
    /// measured: enough to ask every series of a small store several times,
    /// and at the worst, where a small expression is in all of its places at
    /// once, about as long as a query may take. What a query takes is about how many series have its metric, times the
    /// bytes of the label it asks of. Of 10 000 series with an address of 20
    /// bytes, `up{instance=~"10[.].*"}` reads 210 000.
    ///
    /// To find yours, note [`Cost::work`](crate::Cost::work) of each answer
    /// for as long as your dashboards take to ask all they ask, and set some
    /// times the most you saw. A query that is refused says the bound and not
    /// what it needed: ask it once, yourself, of an engine with a higher one,
    /// and its answer says. [`Limits::samples`] and [`Limits::reads`] are
    /// found the same way.
    #[must_use]
    pub const fn work(mut self, work: usize) -> Self {
        self.work = work;
        self
    }

    /// The same limits, with at most `time` for a query, by the engine's
    /// clock.
    #[must_use]
    pub const fn time(mut self, time: Duration) -> Self {
        self.time = time;
        self
    }

    /// The most bytes of a query.
    #[must_use]
    pub const fn most_query_bytes(self) -> usize {
        self.query_bytes
    }

    /// The deepest expression.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }

    /// The most regular expressions of a query.
    #[must_use]
    pub const fn most_expressions(self) -> usize {
        self.expressions
    }

    /// The most bytes of memory of one compiled regular expression.
    #[must_use]
    pub const fn most_compiled(self) -> usize {
        self.compiled
    }

    /// The most steps of a query.
    #[must_use]
    pub const fn most_steps(self) -> usize {
        self.steps
    }

    /// The most series of one selector, and of one answer.
    #[must_use]
    pub const fn most_series(self) -> usize {
        self.series
    }

    /// The most samples read and worked out.
    #[must_use]
    pub const fn most_samples(self) -> usize {
        self.samples
    }

    /// The most samples looked at in windows.
    #[must_use]
    pub const fn most_reads(self) -> usize {
        self.reads
    }

    /// The most bytes of labels that expressions read.
    #[must_use]
    pub const fn most_work(self) -> usize {
        self.work
    }

    /// The most time a query takes.
    #[must_use]
    pub const fn most_time(self) -> Duration {
        self.time
    }

    /// Why a query is not answered where the store failed with `error`: what
    /// passes a bound does so whoever tells it.
    pub(crate) const fn failed(self, error: SamplesError) -> Kind {
        match error {
            SamplesError::TooManySeries => Kind::TooManySeries {
                most: self.most_series(),
            },
            SamplesError::TooManySamples => Kind::TooManySamples {
                most: self.most_samples(),
            },
            SamplesError::TooMuchWork => Kind::TooMuchWork {
                most: self.most_work(),
            },
            error => Kind::Samples(error),
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engines_own_limits_are_what_the_docs_say() {
        let limits = Limits::default();
        assert_eq!(limits, Limits::new());
        assert_eq!(limits.most_query_bytes(), 16_384);
        assert_eq!(limits.most_depth(), 128);
        assert_eq!(limits.most_expressions(), 100);
        assert_eq!(limits.most_compiled(), 1_048_576);
        assert_eq!(limits.most_steps(), 11_001);
        assert_eq!(limits.most_series(), 50_000);
        assert_eq!(limits.most_samples(), 10_000_000);
        assert_eq!(limits.most_reads(), 500_000_000);
        assert_eq!(limits.most_work(), 50_000_000);
        assert_eq!(limits.most_time().as_secs(), 120);
    }

    #[test]
    fn each_setter_sets_its_own_bound() {
        let limits = Limits::new()
            .query_bytes(1)
            .depth(2)
            .compiled(3)
            .steps(4)
            .series(5)
            .samples(6)
            .reads(7)
            .time(Duration::from_secs(8))
            .expressions(9)
            .work(10);
        assert_eq!(limits.most_query_bytes(), 1);
        assert_eq!(limits.most_depth(), 2);
        assert_eq!(limits.most_compiled(), 3);
        assert_eq!(limits.most_steps(), 4);
        assert_eq!(limits.most_series(), 5);
        assert_eq!(limits.most_samples(), 6);
        assert_eq!(limits.most_reads(), 7);
        assert_eq!(limits.most_time().as_secs(), 8);
        assert_eq!(limits.most_expressions(), 9);
        assert_eq!(limits.most_work(), 10);
    }
}
