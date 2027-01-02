//! A plain message of Laravel: its segments, the condition of each, and
//! the segment a count takes.

use crate::{PluralForms, Span};

/// A plain message of Laravel, as `trans_choice` takes it apart: the
/// segments between its `|`, each with the condition it begins with.
///
/// Laravel takes the first segment whose condition holds the count. Where
/// none does, it takes the segment at the index its own rule for the
/// locale gives the count, among all the segments and not only those
/// without a condition, and the first segment where there is none at that
/// index. So in `{0} None|One|Many` the count 1 takes `None`, which is at
/// the index English has for it.
///
/// ```
/// use lunarlight_messageformat::laravel::{self, Choice, Condition};
///
/// let choice = Choice::parse("{0} None|[1,19] Some|[20,*] Many");
/// assert_eq!(choice.segments()[1].condition, Condition::Counts { first: 1, last: 19 });
/// let english = laravel::plural_forms("en");
/// assert_eq!([0, 7, 20].map(|count| choice.segment(count, &english)), [0, 1, 2]);
/// ```
///
/// Reference: `Illuminate\Translation\MessageSelector` of
/// <https://github.com/laravel/framework>.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    segments: Vec<Segment>,
}

/// A segment of a plain message.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Segment {
    /// The bytes it is written in, between two `|`.
    pub span: Span,
    /// The bytes of its text: what follows its condition, or all of it.
    /// Laravel trims the text of a segment it takes by its condition, and
    /// not of one it takes by its index.
    pub text: Span,
    /// What it begins with.
    pub condition: Condition,
}

/// What a segment begins with: which counts it is for.
///
/// A condition is a number or two between `{` and `}` or `[` and `]`,
/// either pair or one of each, with space only around what they hold. Laravel
/// compares a count with it as PHP compares a number with a text, so `1.0`
/// is 1, and `[0.5,2.5]` holds 1 and 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Condition {
    /// None: the segment is taken by its index.
    Bare,
    /// Each count from the first to the last: `{3}` is 3 to 3, `[2,4]` 2 to
    /// 4, `[5,*]` 5 to the largest, and `[*,5]` 0 to 5.
    Counts {
        /// The first.
        first: u64,
        /// The last.
        last: u64,
    },
    /// No count, though Laravel reads it: a number that is no whole one or
    /// below 0, such as `{1.5}` and `{-1}`, and a range that ends before it
    /// begins.
    NoCount,
    /// Something Laravel takes for a condition though PHP reads no number
    /// in it, and compares the count with it as a text: `{}`, `{*}`,
    /// `{1,2,3}`, `[1-3]`. It is read as holding no count, which is what
    /// PHP finds for all of these and not for `{,5}`.
    Unread,
}

impl Condition {
    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bare => "bare",
            Self::Counts { .. } => "counts",
            Self::NoCount => "no_count",
            Self::Unread => "unread",
        }
    }

    /// Whether it holds `count`.
    #[must_use]
    pub fn holds(self, count: u64) -> bool {
        matches!(self, Self::Counts { first, last } if (first..=last).contains(&count))
    }
}

/// What PHP's `\s` is without Unicode: a space, and a tab to a carriage
/// return.
pub(crate) fn space(character: char) -> bool {
    matches!(character, ' ' | '\t'..='\r')
}

/// What Laravel's pattern lets a condition hold. It names `|` too, which
/// ends the segment before the pattern sees it.
fn conditional(character: char) -> bool {
    character.is_ascii_digit() || matches!(character, '-' | '?' | '*' | ',' | '.')
}

/// A number of a condition, as it bounds a count.
#[derive(Clone, Copy)]
enum Number {
    /// Below 0.
    Below,
    /// Its whole part, and whether it is more than that.
    At(u64, bool),
    /// Past the largest count.
    Past,
}

/// The number `text` writes as PHP reads one of a condition's characters:
/// digits with at most one `.` among them, after at most one `-`.
fn number(text: &str) -> Option<Number> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let written = |digits: &str| digits.bytes().all(|digit| digit.is_ascii_digit());
    if !written(whole) || !written(fraction) || digits.len() == usize::from(digits.contains('.')) {
        return None;
    }
    let more = fraction.bytes().any(|digit| digit != b'0');
    // PHP reads `.5` as a half. Digits that are no number are too many.
    let whole = if whole.is_empty() { "0" } else { whole };
    let minus = digits.len() < text.len();
    Some(match whole.parse::<u64>() {
        // What is written `-0` is 0.
        Ok(0) if !more => Number::At(0, false),
        _ if minus => Number::Below,
        Ok(whole) => Number::At(whole, more),
        Err(_) => Number::Past,
    })
}

/// The first count that is not below `from`, where there is one.
fn least(from: Number) -> Option<u64> {
    match from {
        Number::Below => Some(0),
        Number::At(whole, more) => whole.checked_add(u64::from(more)),
        Number::Past => None,
    }
}

/// The last count that is not above `to`, where there is one.
fn most(to: Number) -> Option<u64> {
    match to {
        Number::Below => None,
        Number::At(whole, _) => Some(whole),
        Number::Past => Some(u64::MAX),
    }
}

/// What `condition`, the text between the brackets, says.
fn said(condition: &str) -> Condition {
    // A `*` is every count on its side. One number alone is both ends: it
    // holds its count where it is whole, and no count where it is not.
    let ends = match condition.split_once(',') {
        Some(("*", "*")) => Some((Number::Below, Number::Past)),
        Some((from, "*")) => number(from).map(|from| (from, Number::Past)),
        Some(("*", to)) => number(to).map(|to| (Number::Below, to)),
        Some((from, to)) => number(from).zip(number(to)),
        None => number(condition).map(|only| (only, only)),
    };
    let Some((from, to)) = ends else {
        return Condition::Unread;
    };
    match least(from).zip(most(to)) {
        Some((first, last)) if first <= last => Condition::Counts { first, last },
        _ => Condition::NoCount,
    }
}

/// The condition `part` begins with, and how many bytes it is written in
/// with the space before it: Laravel's pattern, a `{` or `[`, what a
/// condition may hold, and a `}` or `]`, with space before each. What does
/// not end so is text.
fn read(part: &str) -> (Condition, usize) {
    let opened = part.trim_start_matches(space).strip_prefix(['{', '[']);
    let Some(within) = opened.map(|opened| opened.trim_start_matches(space)) else {
        return (Condition::Bare, 0);
    };
    let rest = within.trim_start_matches(conditional);
    let Some(text) = rest.trim_start_matches(space).strip_prefix(['}', ']']) else {
        return (Condition::Bare, 0);
    };
    // Both are ends of `part`.
    let condition = within.len().saturating_sub(rest.len());
    let written = part.len().saturating_sub(text.len());
    (said(within.get(..condition).unwrap_or_default()), written)
}

impl Choice {
    /// Reads a plain message. Every text is one: a text without a `|` has
    /// one segment.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut segments = Vec::new();
        let mut start = 0_usize;
        for part in text.split('|') {
            let (condition, written) = read(part);
            // Each is within `text`.
            let end = start.saturating_add(part.len());
            segments.push(Segment {
                span: start..end,
                text: start.saturating_add(written)..end,
                condition,
            });
            start = end.saturating_add(1);
        }
        Self { segments }
    }

    /// The segments, in their order. There is at least one.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The index of the segment Laravel takes for `count`, with the `forms`
    /// of its locale, as [`plural_forms`](super::plural_forms) gives them:
    /// the first whose condition holds the count, or the one at the index
    /// of the count's form, or the first where there is none there.
    #[must_use]
    pub fn segment(&self, count: u64, forms: &PluralForms) -> usize {
        self.place(count, forms).unwrap_or(0)
    }

    /// The segment whose condition holds `count`, or the one at the index
    /// of its form, and none where the message has no segment there.
    pub(super) fn place(&self, count: u64, forms: &PluralForms) -> Option<usize> {
        let held = |segment: &Segment| segment.condition.holds(count);
        let at = |form: &usize| *form < self.segments.len();
        let held = self.segments.iter().position(held);
        held.or_else(|| Some(forms.form(count)).filter(at))
    }
}

#[cfg(test)]
mod tests;
