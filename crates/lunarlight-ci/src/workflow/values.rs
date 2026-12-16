//! A mapping of names to text that a workflow, a job or a step writes,
//! `env` and a step's `with`, and a number as the runner writes it as text.

/// A mapping of names to text: an `env` of a workflow, a job or a step, or
/// a step's `with`, the inputs of the action it runs
/// (<https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#env>,
/// `#jobsjob_idstepswith`).
///
/// The runner reads each value as text: a number, a boolean or a null as
/// the text it turns it into, so `3.10` is `3.1` and a value written as
/// nothing is empty. The whole mapping may be an expression, as the runner
/// takes one in place of any value an expression may stand for: text that
/// holds a `${{`. It is kept as text, and names nothing until the runner
/// evaluates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Values {
    line: usize,
    entries: Vec<Entry>,
    expression: Option<String>,
}

impl Values {
    pub(super) const fn of(line: usize, entries: Vec<Entry>, expression: Option<String>) -> Self {
        Self {
            line,
            entries,
            expression,
        }
    }

    /// The line it starts on, from one: its first key's, its anchor's
    /// where it has one, which is where an alias of it is too, or the
    /// expression's.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Each name with its value, in the order written; none where the
    /// whole is an expression.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The value of `name`, where it is written.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.value.as_str())
    }

    /// The expression the whole is written as, where it is one, as text.
    #[must_use]
    pub fn expression(&self) -> Option<&str> {
        self.expression.as_deref()
    }
}

/// A name of [`Values`], its value, and the line its name is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    name: String,
    value: String,
    line: usize,
}

impl Entry {
    pub(super) const fn of(name: String, value: String, line: usize) -> Self {
        Self { name, value, line }
    }

    /// The name, as written.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The value, as the runner reads it as text.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// The line the name is on, from one.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }
}

/// How many significant digits the runner writes a number with: it writes
/// one as text with .NET's `G15` format, in the invariant culture
/// (`NumberToken.ToString` in `actions/runner`).
const SIGNIFICANT: usize = 15;

/// The exponents a number is written without one at: from -5, left out,
/// to [`SIGNIFICANT`], left out, as `G15` writes it.
const FIXED: std::ops::Range<i32> = -4..15;

/// `value` as the runner writes it as text: at most fifteen significant
/// digits, with no zero after the last; with an exponent, `E+15` or
/// `E-05`, where it is at least 10¹⁵ or below 10⁻⁴; `Infinity`,
/// `-Infinity` and `NaN` for the values that are no number; and `-0` for
/// zero below zero.
pub(super) fn number(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        let sign = if value.is_sign_negative() { "-" } else { "" };
        return format!("{sign}Infinity");
    }
    // Rust writes the digits rounded to the precision asked, as .NET
    // does, and then the exponent of the first: `1.23450000000000e3`.
    let written = format!("{value:.*e}", SIGNIFICANT.saturating_sub(1));
    let (mantissa, exponent) = written.split_once('e').unwrap_or((&written, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let sign = if mantissa.starts_with('-') { "-" } else { "" };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    if digits.is_empty() {
        return format!("{sign}0");
    }
    if !FIXED.contains(&exponent) {
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        let exponent_sign = if exponent.is_negative() { '-' } else { '+' };
        let exponent = exponent.unsigned_abs();
        return format!("{sign}{first}{point}{rest}E{exponent_sign}{exponent:02}");
    }
    // At least 1: the digits before the point, padded with zeros where
    // there are fewer, and the rest after it.
    if let Ok(before) = usize::try_from(exponent) {
        let whole = before.saturating_add(1);
        if digits.len() <= whole {
            format!("{sign}{digits:0<whole$}")
        } else {
            let (whole, fraction) = digits.split_at(whole);
            format!("{sign}{whole}.{fraction}")
        }
    } else {
        // Below 1: as many zeros after the point as the exponent is below
        // -1, then the digits.
        let zeros =
            usize::try_from(exponent.unsigned_abs()).map_or(0, |shift| shift.saturating_sub(1));
        format!("{sign}0.{}{digits}", "0".repeat(zeros))
    }
}

/// `value`, an integer, as the runner writes it as text: it reads every
/// number as a double, so one of sixteen digits or more is written as
/// [`number`] writes the double nearest to it.
pub(super) fn integer(value: i64) -> String {
    let written = value.to_string();
    written.parse().map_or(written, number)
}

#[cfg(test)]
mod tests;
