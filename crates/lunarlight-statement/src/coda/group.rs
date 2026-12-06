//! A movement of a CODA statement and the records that are parts of it.

use crate::model::Entry;
use crate::text::{collapse, stated};

/// The types of structured communication that carry a Belgian payment
/// reference.
const PAYMENT_REFERENCE: [&str; 2] = ["101", "102"];

/// The type of structured communication that carries a creditor reference
/// of ISO 11649.
const CREDITOR_REFERENCE: &str = "100";

/// A movement being put together from its records.
pub(super) struct Movement {
    pub(super) entry: Entry,
    /// The sequence and the detail number, which every record of the
    /// movement repeats.
    pub(super) numbers: String,
    /// The first digit of the transaction code: what kind of amount this
    /// is beside the records around it.
    pub(super) kind: char,
    pub(super) structured: bool,
    pub(super) communication: String,
    pub(super) information: String,
    /// How many records after this one are parts of it.
    pub(super) details: usize,
}

impl Movement {
    /// The entry, with its communication read now that all of it is here.
    fn entry(mut self) -> Entry {
        let communication = self.communication.trim_end();
        if self.structured {
            let (kind, rest) = communication
                .split_at_checked(3)
                .unwrap_or((communication, ""));
            let digits: String = rest.chars().take(12).collect();
            let numbered = digits.len() == 12 && digits.bytes().all(|digit| digit.is_ascii_digit());
            if PAYMENT_REFERENCE.contains(&kind) && numbered {
                let (first, rest) = digits.split_at_checked(3).unwrap_or_default();
                let (second, third) = rest.split_at_checked(4).unwrap_or_default();
                self.entry.remittance = Some(format!("+++{first}/{second}/{third}+++"));
            }
            if kind == CREDITOR_REFERENCE && rest.starts_with("RF") {
                self.entry.remittance = stated(rest);
            }
            self.entry.note("structured_type", kind);
            self.entry.note("structured_communication", rest);
        } else {
            self.entry.remittance = stated(&collapse(communication));
        }
        self.entry.note("information", &collapse(&self.information));
        if self.details > 0 {
            self.entry.note("details", &self.details.to_string());
        }
        self.entry
    }
}

/// The record with detail number `0000`, which is what moved the account,
/// and the records after it that are parts of it.
pub(super) struct Group {
    pub(super) total: Movement,
    pub(super) parts: Vec<Movement>,
}

impl Group {
    /// The record the next `2.2`, `2.3` or `3` adds to.
    pub(super) fn last(&mut self) -> &mut Movement {
        self.parts.last_mut().unwrap_or(&mut self.total)
    }

    /// The entries of this group: the transactions a total gathers where
    /// they add up to it, and otherwise the total itself.
    pub(super) fn entries(mut self) -> Vec<Entry> {
        let count = self.parts.len();
        let whole = i128::from(self.total.entry.amount.minor());
        let gathered = transactions(self.total.kind, self.parts).filter(|made| {
            let sum: i128 = made
                .iter()
                .map(|movement| i128::from(movement.entry.amount.minor()))
                .sum();
            sum == whole
        });
        let booked = gathered.unwrap_or_else(|| {
            self.total.details = count;
            vec![self.total]
        });
        booked.into_iter().map(Movement::entry).collect()
    }
}

/// The transactions a total of type `total` gathers, or `None` where the
/// records after it are not the ones the standard puts after such a total.
///
/// A `1` is detailed by `5`, and a `2` by `6` and `7`. A `9` details the
/// `7` before it, so it is counted on that `7` and is no transaction.
fn transactions(total: char, parts: Vec<Movement>) -> Option<Vec<Movement>> {
    let own: &[char] = match total {
        '1' => &['5'],
        '2' => &['6', '7'],
        _ => return None,
    };
    // A total with nothing after it gathers nothing that could be booked
    // in its place.
    parts.first()?;
    let mut made: Vec<Movement> = Vec::new();
    for part in parts {
        if own.contains(&part.kind) {
            made.push(part);
        } else {
            let detailed = made
                .last_mut()
                .filter(|last| part.kind == '9' && last.kind == '7')?;
            // No more details than the file has records.
            detailed.details = detailed.details.saturating_add(1);
        }
    }
    Some(made)
}
