//! A regular expression, told by its delimiters or by what it is written
//! with. Nothing here runs one: each reader passes over the text once.

use crate::written::spaced;

/// The flags after the closing `/` that JavaScript and PCRE take.
pub(crate) const REGEX_FLAGS: &str = "ADJUXdgimsuvxy";

/// The characters a regular expression gives a meaning to.
pub(crate) const REGEX_META: &str = "\\^$.|?*+()[]{}";

/// The letters that name a class of characters after a backslash.
const CLASSES: &str = "dDwWsS";

/// How many constructs of a regular expression a text without delimiters
/// holds before it is called one. One alone is in prose often enough: a
/// sentence that ends in `...?`, a price that ends in `$`.
pub(crate) const REGEX_SIGNALS: usize = 2;

/// Whether `text` is a regular expression: `/…/flags` with a character of
/// [`REGEX_META`] between the slashes, or a text without white space that
/// holds [`REGEX_SIGNALS`] constructs or more.
pub(crate) fn is_regex(text: &str) -> bool {
    is_delimited(text) || (!spaced(text) && signals(text) >= REGEX_SIGNALS)
}

/// Whether `text` is `/body/flags`. The body runs to the last slash, so a
/// slash in it needs no escape to be read, and it holds a character with a
/// meaning: `/usr/bin/` without one is a path, which is asked before.
///
/// No flag and no slash has a meaning, so a character with one anywhere in
/// the text is in the body, and a text with one slash alone has none.
fn is_delimited(text: &str) -> bool {
    let flags = text.rsplit('/').next().unwrap_or_default();
    text.starts_with('/')
        && text
            .bytes()
            .any(|byte| REGEX_META.as_bytes().contains(&byte))
        && flags
            .bytes()
            .all(|byte| REGEX_FLAGS.as_bytes().contains(&byte))
}

/// What the count of constructs holds between two characters of a text.
#[derive(Default)]
struct Seen {
    /// The constructs counted.
    found: usize,
    /// Inside brackets, and whether they are negated or hold a range.
    inside: Option<bool>,
    /// Whether what was just read is what a quantifier follows.
    atom: bool,
    /// How many groups are open.
    groups: usize,
    /// Whether a `|` inside a group is counted.
    piped: bool,
}

/// How many constructs of a regular expression `text` holds:
///
/// - `^` first and `$` last;
/// - a backslash before a character of [`REGEX_META`] or a slash, or before
///   the letter of a class (`\d`) that no letter or digit follows, as one
///   follows the `\d` of `C:\data`;
/// - a class in brackets that is negated or holds a range, `[^"]`, `[a-z]`;
/// - a quantifier, `+`, `*`, `?` or `{2,3}`, after a class, a group, an
///   escape or a dot;
/// - a group that says what it is, `(?:`;
/// - a `|` inside a group, counted once.
///
/// What prose is written with counts nothing: brackets around a word, a
/// `+` after a letter, a `{0}`. The text is read a character at a time, so
/// an escape takes one character of any width.
pub(crate) fn signals(text: &str) -> usize {
    let units: Vec<char> = text.chars().collect();
    let mut seen = Seen::default();
    // A backslash takes the character after it as itself, and a quantifier
    // may follow that.
    let mut escaped = false;
    for (at, &unit) in units.iter().enumerate() {
        if escaped {
            escaped = false;
        } else if unit == '\\' {
            let construct = is_escape(&units, at.saturating_add(1));
            seen.found = seen.found.saturating_add(usize::from(construct));
            escaped = true;
            seen.atom = true;
        } else if seen.inside.is_none() {
            outside(&mut seen, unit, &units, at);
        } else {
            within(&mut seen, unit, &units, at);
        }
    }
    seen.found
}

/// Whether the backslash just before the character `at` of `units` is a
/// construct: one before a character with a meaning or a slash, or before
/// the letter of a class that no letter or digit follows.
pub(crate) fn is_escape(units: &[char], at: usize) -> bool {
    let next = units.get(at).copied();
    let after = units.get(at.saturating_add(1)).copied();
    let named = next.is_some_and(|letter| CLASSES.contains(letter))
        && !after.is_some_and(|follows| follows.is_ascii_alphanumeric());
    named || next.is_some_and(|mark| mark == '/' || REGEX_META.contains(mark))
}

/// Reads `unit`, the character `at` of `units`, inside brackets: a `]` ends
/// the class, which counts where it is negated or holds a range, and a `-`
/// between two letters or digits makes a range of it.
fn within(seen: &mut Seen, unit: char, units: &[char], at: usize) {
    if unit == ']' {
        seen.found = seen
            .found
            .saturating_add(usize::from(seen.inside == Some(true)));
        seen.inside = None;
        seen.atom = true;
    } else if is_range(unit, units, at) {
        seen.inside = Some(true);
    }
}

/// Whether `unit`, the character `at` of `units`, is a `-` that stands
/// between two letters or digits, as the one of a range does.
pub(crate) fn is_range(unit: char, units: &[char], at: usize) -> bool {
    let before = at.checked_sub(1).and_then(|before| units.get(before));
    let after = units.get(at.saturating_add(1));
    unit == '-'
        && before.is_some_and(char::is_ascii_alphanumeric)
        && after.is_some_and(char::is_ascii_alphanumeric)
}

/// Reads `unit`, the character `at` of `units`, outside brackets: counts it
/// where it is a construct, and keeps what the characters after it are read
/// by. Nothing asks what a quantifier follows before a class ends, and a
/// `?` after a `(` follows nothing.
fn outside(seen: &mut Seen, unit: char, units: &[char], at: usize) {
    let next = units.get(at.saturating_add(1)).copied();
    let alternates = unit == '|' && seen.groups > 0;
    let counted = is_anchor(unit, at == 0, next.is_none())
        || (seen.atom && is_quantifier(unit, units, at))
        || (unit == '(' && next == Some('?'))
        || (alternates && !seen.piped);
    seen.found = seen.found.saturating_add(usize::from(counted));
    seen.piped = seen.piped || alternates;
    seen.groups = depth(seen.groups, unit);
    seen.inside = (unit == '[').then_some(next == Some('^'));
    seen.atom = unit == '.' || unit == ')';
}

/// Whether `unit` is a `^` that is `first` in its text or a `$` that is
/// `last`.
pub(crate) fn is_anchor(unit: char, first: bool, last: bool) -> bool {
    (unit == '^' && first) || (unit == '$' && last)
}

/// Whether `unit`, the character `at` of `units`, is a quantifier: `+`,
/// `*`, `?`, or a `{` with bounds after it.
pub(crate) fn is_quantifier(unit: char, units: &[char], at: usize) -> bool {
    matches!(unit, '+' | '*' | '?') || (unit == '{' && bounds(units, at.saturating_add(1)))
}

/// How many groups are open after `unit` is read with `groups` open: never
/// fewer than none.
pub(crate) fn depth(groups: usize, unit: char) -> usize {
    match unit {
        '(' => groups.saturating_add(1),
        ')' => groups.saturating_sub(1),
        _ => groups,
    }
}

/// Whether the bounds of a quantifier stand from the character `at` of
/// `units`, just after a `{`: `2}`, `2,}` or `2,3}`.
pub(crate) fn bounds(units: &[char], at: usize) -> bool {
    let least = digits_from(units, at);
    let comma = at.saturating_add(least);
    let most = comma.saturating_add(usize::from(units.get(comma) == Some(&',')));
    let end = most.saturating_add(digits_from(units, most));
    least > 0 && units.get(end) == Some(&'}')
}

/// How many digits stand from the character `at` of `units`.
fn digits_from(units: &[char], at: usize) -> usize {
    units
        .iter()
        .skip(at)
        .take_while(|unit| unit.is_ascii_digit())
        .count()
}
