//! A value written one way only, as RFC 8785, the JSON Canonicalization
//! Scheme, writes it, so that two parties that hash or sign a value hash
//! and sign the same bytes.
//!
//! RFC 8785 writes a value as ECMAScript's `JSON.stringify` does: members
//! sorted by their keys' UTF-16 code units, no space, strings escaped only
//! where JSON must, and every number as ECMAScript writes the double it
//! reads as. A value whose canonical form would differ from what its author
//! meant has none: an object that has a key twice, a number past the
//! largest double, and, unless the caller asks otherwise, an integer that
//! no double holds.

use std::cmp::Ordering;
use std::fmt::Write as _;

use crate::{Document, Error, Kind, Node, Value};

/// The decimal places of a double from which ECMAScript writes it in
/// exponent form: `1e+21` and past it.
const WIDEST: i32 = 21;
/// The decimal places below which ECMAScript writes a fraction in exponent
/// form: `1e-7` and under it.
const NARROWEST: i32 = -6;

/// What becomes of a number written as an integer that the double it reads
/// as writes otherwise, such as `9007199254740993`, which reads as
/// `9007199254740992`.
///
/// RFC 8785 reads every number as a double, so such an integer is written
/// as another number. An identifier or an amount written as an integer is
/// rarely meant as a double, and changing it silently is a bug that a
/// signature then makes lasting, so by default it has no canonical form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Integers {
    /// Refused as [`Kind::Inexact`] where the canonical text would name
    /// another number. Its author can write it as a string instead.
    #[default]
    Exact,
    /// Read as the double nearest to it and written as that double, as
    /// RFC 8785 reads every number.
    Rounded,
}

impl Document<'_> {
    /// The document's value written as RFC 8785 writes it.
    ///
    /// # Errors
    ///
    /// [`Kind::Repeated`] for an object with a key more than once, since
    /// RFC 8785 asks for each key once and readers differ on which value of
    /// two they keep; [`Kind::Overflow`] for a number past the largest
    /// double; and [`Kind::Inexact`] for an integer that `integers`
    /// refuses. Each is at the value that has no canonical form.
    pub fn canonical(&self, integers: Integers) -> Result<String, Error> {
        self.root().canonical(integers)
    }
}

/// An array or object being written: what closes it, the children still to
/// write, last first, and whether one has been written.
struct Open<'a> {
    close: char,
    keyed: bool,
    rest: Vec<Node<'a>>,
    started: bool,
}

impl<'a> Node<'a> {
    /// The value written as RFC 8785 writes it, as if it were the whole
    /// document: a member of a signed object is signed on its own so.
    ///
    /// Nothing recurses: what is open is held in a list, so no depth of
    /// nesting overflows the stack.
    ///
    /// # Errors
    ///
    /// As [`Document::canonical`].
    pub fn canonical(&self, integers: Integers) -> Result<String, Error> {
        let mut out = String::new();
        let mut open: Vec<Open<'a>> = Vec::new();
        let mut next = Some(*self);
        loop {
            if let Some(node) = next.take() {
                match node.value() {
                    Value::Null => out.push_str("null"),
                    Value::Bool(flag) => out.push_str(if flag { "true" } else { "false" }),
                    Value::Number(raw) => out.push_str(&canonical_number(&node, raw, integers)?),
                    Value::String(text) => quote(&mut out, text),
                    Value::Array(array) => {
                        out.push('[');
                        let mut rest: Vec<Node<'a>> = array.items().collect();
                        rest.reverse();
                        open.push(Open {
                            close: ']',
                            keyed: false,
                            rest,
                            started: false,
                        });
                    }
                    Value::Object(object) => {
                        out.push('{');
                        open.push(Open {
                            close: '}',
                            keyed: true,
                            rest: sorted(object.members().collect())?,
                            started: false,
                        });
                    }
                }
            }
            let Some(top) = open.last_mut() else {
                return Ok(out);
            };
            if let Some(child) = top.rest.pop() {
                if top.started {
                    out.push(',');
                }
                top.started = true;
                if top.keyed {
                    quote(&mut out, child.name());
                    out.push(':');
                }
                next = Some(child);
            } else {
                out.push(top.close);
                open.pop();
            }
        }
    }
}

/// An object's `members` in the order RFC 8785 writes them, last first: by
/// their keys' UTF-16 code units, which is the order ECMAScript sorts
/// strings in and differs from the order of their bytes past U+FFFF.
fn sorted(mut members: Vec<Node<'_>>) -> Result<Vec<Node<'_>>, Error> {
    members.sort_by(|left, right| utf16_order(left.name(), right.name()));
    if let Some(repeated) = members.windows(2).find_map(|pair| match pair {
        [earlier, later] if earlier.name() == later.name() => Some(*later),
        _ => None,
    }) {
        let at = repeated
            .key()
            .map_or(repeated.span().start, |key| key.span().start);
        return Err(Error::new(Kind::Repeated, repeated.document_text(), at));
    }
    members.reverse();
    Ok(members)
}

/// How RFC 8785 orders two keys: by their UTF-16 code units.
pub(crate) fn utf16_order(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

/// `text` written as a JSON string, quotes included, as `JSON.stringify`
/// writes one and a canonical document writes its strings: the quote, the
/// backslash and the control characters escaped, those with a short escape
/// by it (`\b`, `\f`, `\n`, `\r`, `\t`) and the rest as `\u` with
/// lower-case hex. Every other character is written as it is, `/` and
/// U+2028 included.
///
/// A writer of a message, a frame or a claim that needs one string in JSON
/// takes it from here, so every language writes the same bytes.
///
/// ```
/// assert_eq!(lunarlight_json::quoted("a \"b\"\n"), r#""a \"b\"\n""#);
/// ```
#[must_use]
pub fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len().saturating_add(2));
    quote_into(&mut out, text);
    out
}

/// `text` written as [`quoted`] writes it, onto the end of `out`: for a
/// writer that holds a credential in a buffer it zeroes, and makes room for
/// it first so that no shorter copy is left behind when it grows.
pub fn quote_into(out: &mut String, text: &str) {
    quote(out, text);
}

/// The double `value` as ECMAScript's `Number.prototype.toString` writes
/// it, which is how `JSON.stringify` and RFC 8785 write a number: its
/// shortest digits that read back as it, in exponent form from `1e+21` up
/// and from `1e-7` down, and `0` for either zero. None for a value that is
/// no number or is infinite, which JSON writes no number for.
///
/// A writer of a format that every language must write alike, a number in
/// a telemetry export among them, takes it from here, so each writes the
/// digits a JavaScript host writes.
///
/// ```
/// use lunarlight_json::number;
///
/// assert_eq!(number(1.0).as_deref(), Some("1"));
/// assert_eq!(number(0.1).as_deref(), Some("0.1"));
/// assert_eq!(number(1e21).as_deref(), Some("1e+21"));
/// assert_eq!(number(1.5e-7).as_deref(), Some("1.5e-7"));
/// assert_eq!(number(f64::NAN), None);
/// ```
#[must_use]
pub fn number(value: f64) -> Option<String> {
    value.is_finite().then(|| Double::of(value).text())
}

/// `text` as a JSON string, escaped as `JSON.stringify` escapes it.
pub(crate) fn quote(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

/// The number `raw`, written at `node`, as ECMAScript writes the double it
/// reads as.
fn canonical_number(node: &Node<'_>, raw: &str, integers: Integers) -> Result<String, Error> {
    written(raw, integers).map_err(|kind| node.refused(kind))
}

/// The number `raw`, as JSON writes one, as ECMAScript writes the double
/// it reads as; the kind of refusal where it has no canonical form.
pub(crate) fn written(raw: &str, integers: Integers) -> Result<String, Kind> {
    // `raw` is a number JSON writes, which Rust reads every one of: one too
    // large to hold reads as infinite.
    let value: f64 = raw.parse().unwrap_or(f64::INFINITY);
    if !value.is_finite() {
        return Err(Kind::Overflow);
    }
    let double = Double::of(value);
    if integers == Integers::Exact && !raw.contains(['.', 'e', 'E']) && !double.names(raw) {
        return Err(Kind::Inexact);
    }
    Ok(double.text())
}

/// A finite double as its shortest decimal: the fewest significant digits
/// that read back as it, and where its decimal point is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Double {
    negative: bool,
    /// The significant digits, the first not zero but for zero itself.
    digits: String,
    /// How many places after the first digit the decimal point is, plus
    /// one: 1 for `1.5`, 3 for `150`, -1 for `0.015`.
    point: i32,
}

impl Double {
    /// Rust writes a double's shortest round-tripping digits, as ECMAScript
    /// does, so its exponent form is read for the digits and the place.
    fn of(value: f64) -> Self {
        let magnitude = value.abs();
        let scientific = format!("{magnitude:e}");
        let (mantissa, exponent) = scientific
            .split_once('e')
            .unwrap_or((scientific.as_str(), "0"));
        let mut double = Self {
            negative: value < 0.0,
            digits: mantissa.chars().filter(char::is_ascii_digit).collect(),
            point: exponent
                .parse::<i32>()
                .unwrap_or_default()
                .saturating_add(1),
        };
        double.break_tie(magnitude);
        double
    }

    /// Where the double lies exactly halfway between two decimals of its
    /// shortest length that both read back as it, ECMAScript writes the one
    /// whose last digit is even, and Rust may write the other: RFC 8785
    /// lists 1424953923781206.25, written `1424953923781206.2`.
    ///
    /// Only a last digit that is odd is changed, and only by one, down or
    /// up. A 9 taken up is a decimal of another length and place, which
    /// never reads back as the double.
    fn break_tie(&mut self, magnitude: f64) {
        let mut digits = self.digits.bytes().map(|digit| digit.saturating_sub(b'0'));
        let Some(last) = digits.next_back().filter(|last| last % 2 == 1) else {
            return;
        };
        // The digits are ASCII, so the one before the last ends on a
        // character's edge.
        let head = self
            .digits
            .get(..self.digits.len().saturating_sub(1))
            .unwrap_or_default();
        for (other, low) in [
            (last.saturating_sub(1), last.saturating_sub(1)),
            (last.saturating_add(1), last),
        ] {
            let candidate = format!("{head}{other}");
            let reads_back = format!("0.{candidate}e{}", self.point)
                .parse::<f64>()
                .is_ok_and(|read: f64| read.to_bits() == magnitude.to_bits());
            if reads_back && exactly(magnitude, &format!("{head}{low}5")) {
                self.digits = candidate;
                return;
            }
        }
    }

    /// Whether the integer `raw`, as JSON writes one, is the same decimal
    /// number: the canonical text then names what its author wrote, and a
    /// reader gets it back. Its sign is the double's, which it was read as,
    /// and the double of an integer is an integer, written in full as its
    /// digits and the zeros after them.
    fn names(&self, raw: &str) -> bool {
        let count = i32::try_from(self.digits.len()).unwrap_or(i32::MAX);
        let whole = format!("{}{}", self.digits, zeros(self.point.saturating_sub(count)));
        whole == raw.trim_start_matches('-')
    }

    /// As ECMAScript's `Number.prototype.toString` writes it: the digits
    /// with the point among them or zeros after them up to 10^21, `0.` and
    /// zeros before them down to 10^-6, and in exponent form past either.
    fn text(&self) -> String {
        let digits = self.digits.as_str();
        let point = self.point;
        let count = i32::try_from(digits.len()).unwrap_or(i32::MAX);
        let sign = if self.negative { "-" } else { "" };
        let placed = if count <= point && point <= WIDEST {
            format!("{digits}{}", zeros(point.saturating_sub(count)))
        } else if 0 < point && point <= WIDEST {
            let at = usize::try_from(point).unwrap_or_default();
            let (whole, fraction) = digits.split_at_checked(at).unwrap_or((digits, ""));
            format!("{whole}.{fraction}")
        } else if NARROWEST < point && point <= 0 {
            format!("0.{}{digits}", zeros(point.saturating_neg()))
        } else {
            let (head, tail) = digits.split_at_checked(1).unwrap_or((digits, ""));
            let fraction = if tail.is_empty() {
                String::new()
            } else {
                format!(".{tail}")
            };
            format!("{head}{fraction}e{:+}", point.saturating_sub(1))
        };
        format!("{sign}{placed}")
    }
}

/// Whether the significant digits of `magnitude` are exactly `digits`. A
/// double's decimal expansion has at most 767 significant digits, so 800
/// show all of it. A double that reads back from a decimal of the same
/// place has its point where that decimal has it, so the place is not
/// compared.
fn exactly(magnitude: f64, digits: &str) -> bool {
    let exact = format!("{magnitude:.800e}");
    let mantissa = exact
        .split_once('e')
        .map_or(exact.as_str(), |(mantissa, _)| mantissa);
    let expanded: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    expanded.trim_end_matches('0') == digits
}

fn zeros(count: i32) -> String {
    "0".repeat(usize::try_from(count).unwrap_or_default())
}

impl Node<'_> {
    /// The text of the document the value is in.
    fn document_text(&self) -> &str {
        self.document().text()
    }

    /// The refusal `kind` of the value, at where it begins in its document.
    pub(crate) fn refused(&self, kind: Kind) -> Error {
        Error::new(kind, self.document_text(), self.span().start)
    }
}

#[cfg(test)]
mod tests;
