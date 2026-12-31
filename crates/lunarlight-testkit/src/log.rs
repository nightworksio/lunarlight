//! The lines a program writes, kept.

use std::sync::Arc;

use lunarlight_log::{Line, Log};

use crate::held::Held;

/// A [`Log`] that keeps each line it is handed, in order, for the test to
/// read back. Each line passed through a redactor before it was handed
/// over, as every line does. Its clones keep into one list.
#[derive(Debug, Clone, Default)]
pub struct FakeLog(Arc<Held<Vec<Line>>>);

impl FakeLog {
    /// A log that was handed no line.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Each line it was handed, in the order it was.
    #[must_use]
    pub fn lines(&self) -> Vec<Line> {
        self.0.lock().clone()
    }

    /// Each line it was handed as it is written for a person: its level,
    /// then its text and its fields.
    #[must_use]
    pub fn said(&self) -> Vec<String> {
        self.0.lock().iter().map(Line::to_string).collect()
    }
}

impl Log for FakeLog {
    fn write(&self, line: &Line) {
        self.0.lock().push(line.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_keeps_each_line_in_order_and_its_clones_into_the_same_list() {
        let log = FakeLog::new();
        let shared = log.clone();
        let first = Line::withheld(None);
        log.write(&first);
        shared.write(&first);
        assert_eq!(log.lines(), [first.clone(), first.clone()]);
        assert_eq!(shared.said(), [first.to_string(), first.to_string()]);
        assert!(first.to_string().starts_with("error "), "{first}");
        assert_eq!(format!("{log:?}"), "FakeLog(..)");
    }
}
