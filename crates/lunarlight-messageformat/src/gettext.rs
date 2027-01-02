//! gettext's `Plural-Forms`: which of a PO file's `msgstr[n]` goes with a
//! count, and which CLDR category each of them is.

mod error;
mod expression;
mod mapping;

pub use error::{
    EvaluationError, NotACount, PluralFormsError, PluralFormsErrorKind, PluralFormsExpected,
};
pub use mapping::{FormFinding, FormMapping};

use std::fmt;

use error::Fault;
pub(crate) use expression::common;
use expression::{Node, Operator, Parser};

/// What is written around an expression, with a number of forms in it.
const FRAME: &str = "nplurals=1; plural=;";

/// What separates the parts of a header, as gettext passes over them.
const BLANKS: [char; 2] = [' ', '\t'];

/// The place `bytes` after `at` in a text. Both are within the text, which
/// is no longer than memory, so the sum never reaches `usize::MAX`.
fn plus(at: usize, bytes: usize) -> usize {
    at.saturating_add(bytes)
}

/// How many bytes at the start of `text` are `wanted`. What is left after
/// them is a part of the text, so the difference is never below 0.
fn leading(text: &str, wanted: impl FnMut(char) -> bool) -> usize {
    text.len()
        .saturating_sub(text.trim_start_matches(wanted).len())
}

/// Whether the character is a blank.
fn blank(c: char) -> bool {
    BLANKS.contains(&c)
}

/// The `Plural-Forms` of a PO file: how many forms a message has, and the C
/// expression that says which of them goes with the count `n`.
///
/// It is read as GNU gettext reads it, and evaluated as gettext evaluates
/// it, so that a count chooses here the form it chooses in a program that
/// uses the compiled catalog. Where gettext would read something else than
/// the writer meant, it is refused instead, with its place: a field gettext
/// would not find, such as `nplurals = 3` with a space before the `=`, or a
/// number too large to hold.
///
/// ```
/// use lunarlight_messageformat::PluralForms;
///
/// let polish = PluralForms::parse(
///     "nplurals=3; plural=n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<12 || n%100>14) ? 1 : 2;",
/// )?;
/// assert_eq!(polish.nplurals(), 3);
/// assert_eq!([1, 22, 25].map(|count| polish.form(count)), [0, 1, 2]);
///
/// let broken = PluralForms::parse("nplurals=2; plural=n != ;").unwrap_err();
/// assert_eq!(broken.kind(), "syntax_error");
/// assert_eq!((broken.place().line(), broken.span()), (1, 24..24));
/// # Ok::<(), lunarlight_messageformat::PluralFormsError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PluralForms {
    nplurals: usize,
    plural: Node,
}

impl PluralForms {
    /// The longest value that is read, in bytes: the room the largest
    /// expression takes as it is written, so that what is read from a text
    /// without a space is written as a text that is read too.
    ///
    /// No node is written in more than 20 bytes, the digits of the largest
    /// number, and `nplurals=N; plural=` with the `;` at the end is 20 more.
    pub const MOST_BYTES: usize = FRAME.len() + Node::MOST_WIDTH * Self::MOST_NODES;

    /// The most nodes an expression may have: each `n`, number and operator
    /// is one, and a parenthesis none.
    pub const MOST_NODES: usize = 256;

    /// The most parentheses, `!` and `?` that may be open at once while an
    /// expression is read. A `(` is open until its `)`, a `!` until its
    /// operand is read, and a `?` until its last branch is.
    pub const MOST_DEPTH: usize = 32;

    /// The most forms there may be: one for each category of CLDR, which no
    /// language's header goes beyond.
    pub const MOST_FORMS: usize = 6;

    /// How deep a node may be and still be evaluated, the root being 1 deep:
    /// gettext's own limit, `EVAL_MAXDEPTH`, which keeps its evaluation from
    /// running out of stack. A parenthesis is no node, as in gettext.
    pub const EVALUATED_DEPTH: usize = 100;

    /// Reads the value of a `Plural-Forms` field, such as
    /// `nplurals=2; plural=(n != 1);`.
    ///
    /// It has the fields `nplurals` and `plural`, in either order, each with
    /// a `;` after it, which may be left out after the last. A field's name
    /// is followed by `=` at once: gettext looks for `nplurals=` and
    /// `plural=`, and would find neither in `nplurals = 2`. Space and tab
    /// may stand anywhere else. `nplurals` is a decimal number from 1 to
    /// [`MOST_FORMS`](Self::MOST_FORMS).
    ///
    /// # Errors
    ///
    /// The first thing that is wrong, from the left, with its place in
    /// `value`.
    pub fn parse(value: &str) -> Result<Self, PluralFormsError> {
        Self::read(value, 0).map_err(|fault| fault.placed(value))
    }

    /// Reads the `Plural-Forms` of a PO file's header: the `msgstr` of the
    /// entry whose `msgid` is empty, with its escapes undone, one `Name:
    /// value` field to a line. The name is matched without regard to case.
    ///
    /// A header without the field has none: gettext then takes
    /// [`PluralForms::default`].
    ///
    /// # Errors
    ///
    /// What [`parse`](Self::parse) finds wrong with the value, and a second
    /// `Plural-Forms` field, with their places in `header`.
    pub fn from_header(header: &str) -> Result<Option<Self>, PluralFormsError> {
        Self::header(header).map_err(|fault| fault.placed(header))
    }

    /// Reads the `Plural-Forms` of `header`, if it has one.
    fn header(header: &str) -> Result<Option<Self>, Fault> {
        let mut found = None;
        let mut start = 0;
        for line in header.split('\n') {
            let at = start;
            start = plus(plus(at, line.len()), 1);
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let name_at = plus(at, leading(name, blank));
            let trimmed = name.trim_matches(BLANKS);
            if !trimmed.eq_ignore_ascii_case("Plural-Forms") {
                continue;
            }
            if found.is_some() {
                return Err(Fault {
                    reason: PluralFormsErrorKind::DuplicateField,
                    span: name_at..plus(name_at, trimmed.len()),
                });
            }
            let value_at = plus(plus(at, name.len()), 1);
            found = Some(Self::read(value, value_at)?);
        }
        Ok(found)
    }

    /// Reads `value`, which begins at `base` in what the caller gave.
    fn read(value: &str, base: usize) -> Result<Self, Fault> {
        if value.len() > Self::MOST_BYTES {
            return Err(Fault {
                reason: PluralFormsErrorKind::TooLong,
                span: base..plus(base, value.len()),
            });
        }
        let mut fields = Fields::default();
        let mut start = base;
        for field in value.split(';') {
            fields.read(field, start)?;
            start = plus(plus(start, field.len()), 1);
        }
        let end = plus(base, value.len());
        let missing = |kind| Fault {
            reason: kind,
            span: end..end,
        };
        let nplurals = fields
            .nplurals
            .ok_or_else(|| missing(PluralFormsErrorKind::MissingNplurals))?;
        let plural = fields
            .plural
            .ok_or_else(|| missing(PluralFormsErrorKind::MissingPlural))?;
        Ok(Self { nplurals, plural })
    }

    /// The count `text` writes, for a caller that is handed a count as text,
    /// such as a language whose integers are narrower than 64 bits: a whole
    /// number from 0 to `u64::MAX`, in decimal digits alone.
    ///
    /// A sign, a space, a fraction or an exponent is refused rather than
    /// read past, so that a count is never taken for another, and every
    /// language refuses the same texts in the same words.
    ///
    /// ```
    /// use lunarlight_messageformat::PluralForms;
    ///
    /// assert_eq!(PluralForms::count("18446744073709551615"), Ok(u64::MAX));
    /// let refused = PluralForms::count("+1").unwrap_err();
    /// assert_eq!(
    ///     refused.to_string(),
    ///     r#""+1" is no count: a count is a whole number from 0 to 18446744073709551615, in decimal"#
    /// );
    /// ```
    ///
    /// # Errors
    ///
    /// [`NotACount`] where `text` is anything else, or a number past
    /// `u64::MAX`.
    pub fn count(text: &str) -> Result<u64, NotACount> {
        text.parse()
            .ok()
            .filter(|_| text.bytes().all(|digit| digit.is_ascii_digit()))
            .ok_or_else(|| NotACount {
                text: text.to_owned(),
            })
    }

    /// How many forms a message has: its `msgstr[0]` to `msgstr[n - 1]`.
    #[must_use]
    pub fn nplurals(&self) -> usize {
        self.nplurals
    }

    /// The value of the expression for `count`, which gettext takes as the
    /// form when it is below [`nplurals`](Self::nplurals).
    ///
    /// The arithmetic is that of 64-bit unsigned numbers, gettext's
    /// `unsigned long` where it is 64 bits wide, as on Linux and macOS: every
    /// count fits, and `n - 1` of 0 wraps around to the largest number, as it
    /// does in C. `||`, `&&` and a choice evaluate only what they need, as in
    /// C.
    ///
    /// # Errors
    ///
    /// A division or a remainder by zero, and a node more than
    /// [`EVALUATED_DEPTH`](Self::EVALUATED_DEPTH) deep, where they are
    /// reached.
    pub fn evaluate(&self, count: u64) -> Result<u64, EvaluationError> {
        self.plural.value(count, Self::EVALUATED_DEPTH)
    }

    /// How the form of a count goes on for ever: a period, and the count
    /// from which the form of a count is that of the count a period on.
    /// None for an expression whose shape does not say, such as one that
    /// takes the count as a value.
    pub(crate) fn turns(&self) -> Option<(u64, u64)> {
        self.plural.turns()
    }

    /// The form that goes with `count`, as gettext chooses it: the value of
    /// the expression, or the first form where it has none or it is not
    /// below [`nplurals`](Self::nplurals).
    ///
    /// GNU gettext's `ngettext` does just this. The C library's copy of it in
    /// glibc stops the program with `SIGFPE` on a division by zero instead,
    /// and has no limit to how deep it evaluates.
    #[must_use]
    pub fn form(&self, count: u64) -> usize {
        self.evaluate(count)
            .ok()
            .and_then(|value| usize::try_from(value).ok())
            .filter(|form| *form < self.nplurals)
            .unwrap_or(0)
    }
}

/// What gettext takes a catalog without `Plural-Forms` to have:
/// `nplurals=2; plural=n != 1;`, which is English's, and that of the other
/// languages whose one form is for 1 alone.
impl Default for PluralForms {
    fn default() -> Self {
        Self {
            nplurals: 2,
            plural: Node::Binary(
                Box::new(Node::N),
                Operator::NotEqual,
                Box::new(Node::Number(1)),
            ),
        }
    }
}

/// The value of the field, with a space after each `;`, and the expression
/// with a space on each side of an operator, the parentheses C needs and no
/// others. It reads back as the same: it has the nodes of what was read, no
/// parenthesis that was not there, and at most
/// [`MOST_BYTES`](PluralForms::MOST_BYTES) bytes.
impl fmt::Display for PluralForms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "nplurals={}; plural={};", self.nplurals, self.plural)
    }
}

/// The fields that were read.
#[derive(Default)]
struct Fields {
    nplurals: Option<usize>,
    plural: Option<Node>,
}

impl Fields {
    /// Reads the field between two `;`, which begins at `base`.
    fn read(&mut self, field: &str, base: usize) -> Result<(), Fault> {
        let error = |kind, start: usize, end: usize| Fault {
            reason: kind,
            span: plus(base, start)..plus(base, end),
        };
        let expected = |expected, at: usize| {
            let width = field
                .get(at..)
                .and_then(|rest| rest.chars().next())
                .map_or(0, char::len_utf8);
            error(
                PluralFormsErrorKind::Syntax { expected },
                at,
                plus(at, width),
            )
        };
        let start = leading(field, blank);
        let rest = field.get(start..).unwrap_or_default();
        if rest.is_empty() {
            return Ok(());
        }
        let end = plus(start, leading(rest, |c| c != '=' && !blank(c)));
        if end == start {
            return Err(expected(PluralFormsExpected::FieldName, start));
        }
        if field.get(end..).is_none_or(|rest| !rest.starts_with('=')) {
            return Err(expected(PluralFormsExpected::Equals, end));
        }
        let name = field.get(start..end).unwrap_or_default();
        let duplicate = match name {
            "nplurals" => self.nplurals.is_some(),
            "plural" => self.plural.is_some(),
            _ => return Err(error(PluralFormsErrorKind::UnknownField, start, end)),
        };
        if duplicate {
            return Err(error(PluralFormsErrorKind::DuplicateField, start, end));
        }
        let equals = plus(end, 1);
        let value = field.get(equals..).unwrap_or_default();
        if name == "plural" {
            self.plural = Some(Parser::read(value, plus(base, equals))?);
            return Ok(());
        }
        let first = plus(equals, leading(value, blank));
        let digits = field.get(first..).unwrap_or_default();
        let last = plus(first, leading(digits, |c| c.is_ascii_digit()));
        if last == first {
            return Err(expected(PluralFormsExpected::Number, first));
        }
        let after = field.get(last..).unwrap_or_default();
        let end = plus(last, leading(after, blank));
        if end < field.len() {
            return Err(expected(PluralFormsExpected::Semicolon, end));
        }
        let forms = field
            .get(first..last)
            .and_then(|digits| digits.parse().ok())
            .filter(|forms| (1..=PluralForms::MOST_FORMS).contains(forms))
            .ok_or_else(|| error(PluralFormsErrorKind::FormsOutOfRange, first, last))?;
        self.nplurals = Some(forms);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
