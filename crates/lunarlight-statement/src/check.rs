//! Whether a statement adds up to the balances it states.
//!
//! A statement says what the account held before, what happened, and what
//! it held after. If the first two do not give the third, something was
//! left out or read wrong, and the place to find out is here, before the
//! entries are booked anywhere. The check corrects nothing: it states the
//! difference and leaves both balances and every entry as the file wrote
//! them.

use lunarlight_said::Message;
use serde::Serialize;

use crate::messages;
use crate::model::Statement;
use crate::money::Money;

/// A statement whose opening balance and entries do not give its closing
/// balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Unbalanced {
    pub(crate) difference: Money,
}

impl Unbalanced {
    fn message(&self) -> Message<'static> {
        let currency = self.difference.currency().to_string();
        messages::unbalanced(self.difference.minor(), &currency).into_owned()
    }
}

lunarlight_said::says!(Unbalanced);

impl std::error::Error for Unbalanced {}

impl Unbalanced {
    /// The name of this failure, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unbalanced"
    }

    /// The closing balance less the opening balance and the entries: what
    /// would have to be added to the entries for the statement to add up.
    #[must_use]
    pub const fn difference(&self) -> Money {
        self.difference
    }
}

/// Why a statement could not be checked against itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unchecked {
    /// The file states no opening balance.
    NoOpening,
    /// The file states no closing balance, or one that could not be read.
    NoClosing,
    /// The two balances, or an entry and the balances, are in different
    /// currencies. Minor units of two currencies do not add.
    Currencies,
    /// The difference is past [`Money::MOST_MINOR`], which no real
    /// statement's is.
    OutOfRange,
}

/// A statement that does not contradict itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// The opening balance and the entries give the closing balance.
    Balanced,
    /// There was nothing to check against, and this says what was missing.
    Unchecked(Unchecked),
}

impl Statement {
    /// Checks that the opening balance plus what every entry
    /// [moved](crate::Entry::moved) the account by is the closing balance.
    ///
    /// # Errors
    ///
    /// [`Unbalanced`], with the difference, when it is not.
    pub fn check(&self) -> Result<Verdict, Unbalanced> {
        let Some(opening) = self.opening else {
            return Ok(Verdict::Unchecked(Unchecked::NoOpening));
        };
        let Some(closing) = self.closing else {
            return Ok(Verdict::Unchecked(Unchecked::NoClosing));
        };
        let currency = opening.amount.currency();
        let moved = self.entries.iter().map(crate::model::Entry::moved);
        let mut net: i128 = 0;
        for amount in moved.chain([closing.amount.negated(), opening.amount]) {
            if amount.currency() != currency {
                return Ok(Verdict::Unchecked(Unchecked::Currencies));
            }
            net = net.saturating_add(i128::from(amount.minor()));
        }
        // `net` is opening + entries - closing, and no file under the entry
        // limit can take an i128 anywhere near its range, so neither the
        // sum nor its negation saturates.
        match i64::try_from(net.saturating_neg())
            .ok()
            .and_then(|minor| Money::new(minor, currency))
        {
            None => Ok(Verdict::Unchecked(Unchecked::OutOfRange)),
            Some(difference) if difference.minor() == 0 => Ok(Verdict::Balanced),
            Some(difference) => Err(Unbalanced { difference }),
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::Date;

    use super::*;
    use crate::model::{Balance, Entry};
    use crate::testing::money;

    fn day() -> Date {
        Date::new(2026, 3, 2).unwrap()
    }

    fn balance(minor: i64, code: &str) -> Balance {
        Balance {
            amount: money(minor, code),
            date: day(),
        }
    }

    fn statement(opening: i64, moves: &[i64], closing: i64) -> Statement {
        Statement {
            opening: Some(balance(opening, "EUR")),
            closing: Some(balance(closing, "EUR")),
            entries: moves
                .iter()
                .map(|minor| Entry::new(day(), money(*minor, "EUR")))
                .collect(),
            ..Statement::default()
        }
    }

    #[test]
    fn a_statement_that_adds_up_is_balanced() {
        assert_eq!(
            statement(100_000, &[-700, 250], 99_550).check(),
            Ok(Verdict::Balanced)
        );
        assert_eq!(statement(0, &[], 0).check(), Ok(Verdict::Balanced));
        assert_eq!(statement(-500, &[500], 0).check(), Ok(Verdict::Balanced));
    }

    #[test]
    fn a_statement_that_does_not_add_up_states_the_difference_and_its_sign() {
        let short = statement(100_000, &[-700], 99_200).check().unwrap_err();
        assert_eq!(short.difference(), money(-100, "EUR"));
        let over = statement(100_000, &[-700], 99_301).check().unwrap_err();
        assert_eq!(over.difference(), money(1, "EUR"));
        assert_eq!(over.kind(), "unbalanced");
        assert_eq!(
            short.to_string(),
            "the statement closes -100 minor units of EUR away from its opening balance and entries"
        );
        // How far it is off is the account's, which no JSON holds.
        assert_eq!(
            lunarlight_said::Says::said(&short).json(),
            r#"{"id":"statement.unbalanced","arguments":{"difference":null,"currency":"EUR"}}"#
        );
        let error: Box<dyn std::error::Error> = Box::new(short);
        assert!(error.to_string().starts_with("the statement closes"));
    }

    #[test]
    fn a_statement_without_one_of_its_balances_is_not_checked() {
        let mut none = statement(1, &[], 2);
        none.opening = None;
        assert_eq!(none.check(), Ok(Verdict::Unchecked(Unchecked::NoOpening)));
        let mut open = statement(1, &[], 2);
        open.closing = None;
        assert_eq!(open.check(), Ok(Verdict::Unchecked(Unchecked::NoClosing)));
    }

    #[test]
    fn balances_or_entries_in_two_currencies_are_not_added() {
        let mut two = statement(1, &[], 1);
        two.closing = Some(balance(1, "USD"));
        assert_eq!(two.check(), Ok(Verdict::Unchecked(Unchecked::Currencies)));
        let mut foreign = statement(1000, &[], 900);
        foreign.entries.push(Entry::new(day(), money(-100, "USD")));
        assert_eq!(
            foreign.check(),
            Ok(Verdict::Unchecked(Unchecked::Currencies))
        );
    }

    #[test]
    fn an_entry_counts_for_what_the_account_moved_by() {
        let mut converted = statement(100_000, &[], 90_750);
        let mut entry = Entry::new(day(), money(-10_000, "USD"));
        entry.settled = Some(money(-9250, "EUR"));
        converted.entries.push(entry);
        assert_eq!(converted.check(), Ok(Verdict::Balanced));
    }

    #[test]
    fn a_difference_no_amount_can_hold_is_not_a_verdict() {
        let far = statement(-Money::MOST_MINOR, &[], Money::MOST_MINOR);
        assert_eq!(far.check(), Ok(Verdict::Unchecked(Unchecked::OutOfRange)));
    }

    #[test]
    fn a_verdict_serialises_in_snake_case() {
        let unchecked = Verdict::Unchecked(Unchecked::NoClosing);
        assert_eq!(serde_json::to_value(Verdict::Balanced).unwrap(), "balanced");
        assert_eq!(
            serde_json::to_value(unchecked).unwrap(),
            serde_json::json!({ "unchecked": "no_closing" })
        );
        assert_eq!(
            serde_json::to_value(Unbalanced {
                difference: money(-100, "EUR")
            })
            .unwrap(),
            serde_json::json!({ "difference": { "minor": -100, "currency": "EUR" } })
        );
    }
}
