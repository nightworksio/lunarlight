//! How much is kept of what a service says of its work.

use std::time::Duration;

/// How much a tracer, a logger or a meter keeps, and how often what it
/// keeps is due to be sent.
///
/// Memory is bounded: a span or a log record that ends while the queue is
/// full is dropped and counted, rather than held or waited for, as a
/// request is never slowed for its trace; the queue is full at so many
/// records or so many bytes, whichever comes first; a record keeps so many
/// attributes and no more; a text is kept to so many bytes; and a metric
/// keeps so many sets of attributes, past which a point is counted under
/// the one set OpenTelemetry names for what overflowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    records: usize,
    batch: usize,
    attributes: usize,
    value: usize,
    wait: Duration,
    series: usize,
    bytes: usize,
}

impl Limits {
    /// The limits a tracer has unless it is given its own, those an OTLP
    /// batch exporter has by default: 2048 records held, 512 of them sent
    /// at once, 128 attributes to a record, and what was held sent once it
    /// has waited five seconds; a text of at most 4 KiB; and 2000 sets of
    /// attributes to a metric, the most an OpenTelemetry SDK keeps by
    /// default. The records held take 8 MiB at most, which an exporter has
    /// no limit of: 4 KiB for each of 2048, where the texts of one may take
    /// half a megabyte.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            records: 2048,
            batch: 512,
            attributes: 128,
            value: 4096,
            wait: Duration::from_secs(5),
            series: 2000,
            bytes: 8 * 1024 * 1024,
        }
    }

    /// The same, holding at most `records` spans or log records that have
    /// ended and are not sent yet.
    #[must_use]
    pub const fn records(mut self, records: usize) -> Self {
        self.records = records;
        self
    }

    /// The same, sending at most `batch` records in one request, and at
    /// least one.
    #[must_use]
    pub const fn batch(mut self, batch: usize) -> Self {
        self.batch = if batch == 0 { 1 } else { batch };
        self
    }

    /// The same, keeping at most `attributes` attributes of a record.
    #[must_use]
    pub const fn attributes(mut self, attributes: usize) -> Self {
        self.attributes = attributes;
        self
    }

    /// The same, keeping at most `value` bytes of a text: an attribute's,
    /// a span's name and the words of its status, and a log record's body.
    #[must_use]
    pub const fn value(mut self, value: usize) -> Self {
        self.value = value;
        self
    }

    /// The same, holding a record that has ended at most `wait` before it
    /// is due to be sent.
    #[must_use]
    pub const fn wait(mut self, wait: Duration) -> Self {
        self.wait = wait;
        self
    }

    /// The same, keeping at most `series` sets of attributes of a metric,
    /// and at least one: a point of a set past them is counted under the
    /// set that says it overflowed.
    #[must_use]
    pub const fn series(mut self, series: usize) -> Self {
        self.series = if series == 0 { 1 } else { series };
        self
    }

    /// The same, holding records that have ended and are not sent yet of at
    /// most `bytes` bytes together. A record counts for the texts it holds
    /// and a fixed number of bytes for itself, each attribute and each value
    /// of a list.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The most records held.
    #[must_use]
    pub const fn most_records(self) -> usize {
        self.records
    }

    /// The most records sent in one request.
    #[must_use]
    pub const fn most_batch(self) -> usize {
        self.batch
    }

    /// The most attributes a record keeps.
    #[must_use]
    pub const fn most_attributes(self) -> usize {
        self.attributes
    }

    /// The most bytes of a text kept.
    #[must_use]
    pub const fn most_value(self) -> usize {
        self.value
    }

    /// The longest a record that has ended is held before it is due.
    #[must_use]
    pub const fn most_wait(self) -> Duration {
        self.wait
    }

    /// The most sets of attributes a metric keeps.
    #[must_use]
    pub const fn most_series(self) -> usize {
        self.series
    }

    /// The most bytes the records held take together.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
