//! The guard on a cell a spreadsheet would run as a formula.

use std::borrow::Cow;

/// The signs a spreadsheet starts a formula with: `=`, `+`, `-` and `@`,
/// and their full-width forms, which a spreadsheet in an East Asian locale
/// reads as the same signs.
pub const SIGNS: [char; 8] = [
    '=', '+', '-', '@', '\u{FF1D}', '\u{FF0B}', '\u{FF0D}', '\u{FF20}',
];

/// What a spreadsheet passes over before it looks for a sign: spaces, tabs
/// and line ends.
const SKIPPED: [char; 4] = [' ', '\t', '\r', '\n'];

/// What a cell is guarded with: a spreadsheet shows a cell that starts with
/// it as text, and runs nothing in it.
const GUARD: char = '\'';

/// The decimal signs of a plain number: the point, and the comma of the
/// locales whose spreadsheets a file cut at `;` is written for.
const DECIMAL_SIGNS: [char; 2] = ['.', ','];

/// Whether `cell` is a plain decimal number and nothing else: an optional
/// `+` or `-`, digits, and optionally one decimal sign, a `.` or a `,`, and
/// digits, with no exponent and no space. A spreadsheet reads it as a
/// number, or where its decimal sign is the other one as text, and runs
/// nothing either way; guarded it would be text in every locale, so a
/// column of amounts would no longer add up.
fn number(cell: &str) -> bool {
    let unsigned = cell.strip_prefix(['+', '-']).unwrap_or(cell);
    let (whole, fraction) = unsigned
        .split_once(DECIMAL_SIGNS)
        .map_or((unsigned, None), |(whole, fraction)| {
            (whole, Some(fraction))
        });
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    digits(whole) && fraction.is_none_or(digits)
}

/// Whether a spreadsheet would run `cell`: it starts with a tab or a
/// carriage return, which OWASP counts among the dangerous starts, or with
/// a sign after what a spreadsheet passes over, and it is no plain number.
fn formula(cell: &str) -> bool {
    let starts =
        cell.starts_with(['\t', '\r']) || cell.trim_start_matches(SKIPPED).starts_with(SIGNS);
    starts && !number(cell)
}

/// Whether `cell` is guarded when written: a formula, or a formula with
/// `'`s before it. A cell of the second kind is guarded too, so that the
/// guard is one that can be taken off again: a reader takes one `'` off
/// exactly the cells that start with `'`s before a formula, and finds
/// every cell as it was written.
fn guards(cell: &str) -> bool {
    formula(cell.trim_start_matches(GUARD))
}

/// `cell` as it is written so that no spreadsheet runs it: with a `'`
/// before it where it would run as a formula, as OWASP advises, and as it
/// is otherwise.
///
/// A cell is guarded where it starts with a tab or a carriage return, or
/// where its first sign after spaces, tabs and line ends is one of
/// [`SIGNS`], unless it is a plain decimal number: an optional sign,
/// digits, and optionally one `.` or `,` and digits, as `-5`, `+5.5` and
/// `-12,50` are, which a spreadsheet reads as a number and runs nothing. A
/// cell that starts with `'`s before such a cell is guarded too, so
/// [`unguarded`] gives back every cell this was handed.
///
/// ```
/// use lunarlight_csv::guarded;
///
/// assert_eq!(guarded("=HYPERLINK(\"x\")"), "'=HYPERLINK(\"x\")");
/// assert_eq!(guarded("  @SUM(A1)"), "'  @SUM(A1)");
/// assert_eq!(guarded("'=1"), "''=1");
/// assert_eq!(guarded("-5.50"), "-5.50");
/// assert_eq!(guarded("-12,50"), "-12,50");
/// assert_eq!(guarded("-1,000.50"), "'-1,000.50");
/// assert_eq!(guarded("-5e3"), "'-5e3");
/// assert_eq!(guarded("Café"), "Café");
/// assert_eq!(guarded("'tis"), "'tis");
/// ```
#[must_use]
pub fn guarded(cell: &str) -> Cow<'_, str> {
    if guards(cell) {
        let mut written = String::with_capacity(cell.len().saturating_add(1));
        written.push(GUARD);
        written.push_str(cell);
        Cow::Owned(written)
    } else {
        Cow::Borrowed(cell)
    }
}

/// `cell` as it was before [`guarded`] guarded it: without the one `'` a
/// guard puts before a formula, and as it is otherwise.
///
/// Only a `'` before a cell that is guarded is taken off, so a cell that
/// starts with `'` for its own sake, as `'tis` does, reads as written.
///
/// ```
/// use lunarlight_csv::{guarded, unguarded};
///
/// assert_eq!(unguarded("'=1+1"), "=1+1");
/// assert_eq!(unguarded("''=1"), "'=1");
/// assert_eq!(unguarded("'tis"), "'tis");
/// for cell in ["=1", "'=1", "-5", "\tx", "a"] {
///     assert_eq!(unguarded(&guarded(cell)), cell);
/// }
/// ```
#[must_use]
pub fn unguarded(cell: &str) -> &str {
    match cell.strip_prefix(GUARD) {
        Some(rest) if guards(rest) => rest,
        _ => cell,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_that_starts_with_a_sign_is_guarded() {
        for sign in SIGNS {
            let cell = format!("{sign}1+1");
            assert_eq!(guarded(&cell), format!("'{cell}"), "{sign}");
        }
        for cell in ["=", "+", "-", "@", "@user", "＝1", "－5"] {
            assert_eq!(guarded(cell), format!("'{cell}"));
        }
    }

    #[test]
    fn a_plain_decimal_number_is_written_as_it_is() {
        for cell in [
            "-5",
            "+5.5",
            "-0",
            "+00.10",
            "-123456789.987654321",
            "-12,50",
            "+0,5",
        ] {
            assert!(
                matches!(guarded(cell), Cow::Borrowed(same) if same == cell),
                "{cell}"
            );
            assert_eq!(unguarded(cell), cell);
        }
        // Anything more is a formula a spreadsheet may run.
        for cell in [
            "-5e3",
            "- 5",
            "-5+1",
            "-.5",
            "-5.",
            "-5.5.5",
            " -5",
            "-5 ",
            "+-5",
            "-٥",
            "-5\n",
            "-1,2,3",
            "-1,000.50",
            "-1.000,50",
            "-,5",
            "-5,",
            "-5;5",
        ] {
            assert_eq!(guarded(cell), format!("'{cell}"), "{cell:?}");
        }
        // A number with a `'` before it is the cell's own text.
        assert_eq!(guarded("'-5"), "'-5");
        assert_eq!(unguarded("'-5"), "'-5");
    }

    #[test]
    fn a_sign_after_spaces_tabs_and_line_ends_is_guarded_too() {
        for cell in [" =1", "\t=1", "\r\n=1", "\n@a", "  \t -1"] {
            assert_eq!(guarded(cell), format!("'{cell}"), "{cell:?}");
        }
    }

    #[test]
    fn a_cell_that_starts_with_a_tab_or_a_carriage_return_is_guarded() {
        for cell in ["\tx", "\rx", "\t", "\r"] {
            assert_eq!(guarded(cell), format!("'{cell}"), "{cell:?}");
        }
        // A line feed or a space alone starts nothing.
        for cell in ["\nx", " x", "\n", " ", ""] {
            assert_eq!(guarded(cell), cell, "{cell:?}");
        }
    }

    #[test]
    fn every_other_cell_is_written_as_it_is() {
        for cell in ["Café", "1+1", "a=b", "'tis", "''", "x-1", "\u{A0}=1", "–1"] {
            assert!(
                matches!(guarded(cell), Cow::Borrowed(same) if same == cell),
                "{cell:?}"
            );
        }
    }

    #[test]
    fn apostrophes_before_a_formula_are_guarded_so_the_guard_comes_off_again() {
        assert_eq!(guarded("'=1"), "''=1");
        assert_eq!(guarded("''' +1"), "'''' +1");
        assert_eq!(unguarded("''=1"), "'=1");
        assert_eq!(unguarded("'''' +1"), "''' +1");
    }

    #[test]
    fn only_a_guard_comes_off() {
        for cell in ["'tis", "'", "''", "=1", "a", "", "' x"] {
            assert_eq!(unguarded(cell), cell, "{cell:?}");
        }
        assert_eq!(unguarded("'=1"), "=1");
        assert_eq!(unguarded("'\tx"), "\tx");
    }

    #[test]
    fn every_cell_reads_back_as_it_was_written() {
        let pieces = [
            "", "'", "=", " ", "\t", "\r", "\n", "a", "-", "＠", "5", ".",
        ];
        for first in pieces {
            for second in pieces {
                for third in pieces {
                    let cell = format!("{first}{second}{third}");
                    assert_eq!(unguarded(&guarded(&cell)), cell, "{cell:?}");
                }
            }
        }
    }
}
