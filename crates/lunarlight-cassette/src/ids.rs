//! Ids that are the same in every recording.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// The ids a recording renumbers.
///
/// A service numbers what it makes, so a recording made again has other ids
/// everywhere. Here each run of as many digits as an id has becomes the next of
/// a count, and the same id is the same number throughout the cassette, in a
/// URL, a header or a body: a request for what an earlier response named still
/// asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ids {
    digits: RangeInclusive<usize>,
    first: u64,
}

impl Ids {
    /// The ids of as many `digits`, counted from `first`, which should have as
    /// many.
    #[must_use]
    pub const fn new(digits: RangeInclusive<usize>, first: u64) -> Self {
        Self { digits, first }
    }
}

/// The ids of one cassette, and the number each was given.
#[derive(Debug)]
pub(crate) struct Given<'i> {
    ids: &'i Ids,
    /// The numbers the caller chose, which are no ids of the service.
    kept: Vec<&'i str>,
    numbers: BTreeMap<String, u64>,
}

impl<'i> Given<'i> {
    pub(crate) const fn new(ids: &'i Ids, kept: Vec<&'i str>) -> Self {
        Self {
            ids,
            kept,
            numbers: BTreeMap::new(),
        }
    }

    /// `text` with each id renumbered.
    pub(crate) fn renumbered(&mut self, text: &str) -> String {
        let mut written = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(|character: char| character.is_ascii_digit()) {
            let (before, from) = rest.split_at(at);
            // `%20` before an id is a space, and no part of it.
            let (space, from) = from.split_at_checked(encoded(before)).unwrap_or(("", from));
            let end = from.find(|character: char| !character.is_ascii_digit());
            let (run, after) = from.split_at(end.unwrap_or(from.len()));
            written.extend([before, space]);
            written.push_str(&self.number(run));
            rest = after;
        }
        written.push_str(rest);
        written
    }

    fn number(&mut self, run: &str) -> String {
        if !self.ids.digits.contains(&run.len()) || self.kept.contains(&run) {
            return run.to_owned();
        }
        let count = u64::try_from(self.numbers.len()).unwrap_or(u64::MAX);
        let next = self.ids.first.saturating_add(count);
        self.numbers
            .entry(run.to_owned())
            .or_insert(next)
            .to_string()
    }
}

/// How much of what follows `before`, which starts with a digit, belongs to a
/// byte that is written as `%20` or `%e5`.
fn encoded(before: &str) -> usize {
    match before.as_bytes() {
        [.., b'%'] => 2,
        [.., b'%', letter] if letter.is_ascii_hexdigit() => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_the_same_number_wherever_it_is() {
        let ids = Ids::new(4..=5, 1001);
        let mut given = Given::new(&ids, vec!["7777"]);
        for (text, renumbered) in [
            ("/a/5555/b/44444", "/a/1001/b/1002"),
            ("44444 5555 333 666666", "1002 1001 333 666666"),
            ("7777", "7777"),
            ("%205555%2", "%201001%2"),
            ("%e2%805555%e55555", "%e2%801001%e51001"),
            ("%x5555", "%x1001"),
            ("%1é", "%1é"),
            ("8888", "1003"),
            ("none", "none"),
        ] {
            assert_eq!(given.renumbered(text), renumbered);
        }
    }
}
