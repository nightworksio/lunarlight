//! An attribute's value, and the types RFC 8216 §4.2 reads it as.
//!
//! The type of a value is the attribute's, not the value's: `6` is a
//! decimal integer to one attribute, a decimal floating-point number to
//! another, and an enumerated string to a third. So a value is kept as it
//! is written, and read as a type only when the caller, who knows the
//! attribute, asks for that type.

use std::fmt;

/// The most digits a decimal integer has (RFC 8216 §4.2): 2⁶⁴ − 1 has 20.
pub(crate) const MOST_DIGITS: usize = 20;

/// One attribute's value: its text once its variables are replaced, and
/// whether it was quoted.
///
/// A value may be an address with a token in it, so its `Debug` says
/// whether it is quoted and how long it is, and never what it says.
#[derive(Clone, PartialEq, Eq)]
pub struct Value {
    text: String,
    quoted: bool,
}

impl Value {
    /// The value `written` as an attribute list holds it: a quoted string
    /// with its quotes, or an unquoted string with no quote, comma, space
    /// or tab in it. `None` where it is neither, or empty.
    ///
    /// Nothing is replaced: a reference to a variable stays as it is
    /// written.
    ///
    /// ```
    /// use lunarlight_hls::Value;
    ///
    /// let resolution = Value::new("1280x720").unwrap();
    /// assert_eq!(resolution.as_resolution(), Some((1280, 720)));
    /// assert_eq!(Value::new("\"a,b\"").unwrap().as_list(), Some(vec!["a", "b"]));
    /// assert_eq!(Value::new("a b"), None);
    /// ```
    #[must_use]
    pub fn new(written: &str) -> Option<Self> {
        if let Some(inside) = written
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
        {
            return (!inside.contains(['"', '\r', '\n'])).then(|| Self::quoted(inside.to_owned()));
        }
        (!written.is_empty() && !written.contains(['"', ',', ' ', '\t', '\r', '\n']))
            .then(|| Self::unquoted(written.to_owned()))
    }

    pub(crate) const fn quoted(text: String) -> Self {
        Self { text, quoted: true }
    }

    pub(crate) const fn unquoted(text: String) -> Self {
        Self {
            text,
            quoted: false,
        }
    }

    /// The value's text, without its quotes where it was quoted.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the value was a quoted string.
    #[must_use]
    pub const fn is_quoted(&self) -> bool {
        self.quoted
    }

    /// The value as written in an attribute list: its text, quoted where
    /// it was.
    #[must_use]
    pub fn written(&self) -> String {
        if self.quoted {
            format!("\"{}\"", self.text)
        } else {
            self.text.clone()
        }
    }

    /// The text of a quoted string.
    #[must_use]
    pub fn as_quoted(&self) -> Option<&str> {
        self.quoted.then_some(self.text.as_str())
    }

    /// The items of an enumerated-string-list: a quoted string of items
    /// parted by commas.
    #[must_use]
    pub fn as_list(&self) -> Option<Vec<&str>> {
        self.as_quoted().map(|text| text.split(',').collect())
    }

    /// An unquoted string, which an enumerated string is.
    #[must_use]
    pub fn as_enumerated(&self) -> Option<&str> {
        (!self.quoted).then_some(self.text.as_str())
    }

    /// A decimal integer: 1 to 20 digits, at most 2⁶⁴ − 1.
    #[must_use]
    pub fn as_integer(&self) -> Option<u64> {
        self.as_enumerated().and_then(integer)
    }

    /// The digits of a hexadecimal sequence, after its `0x` or `0X`.
    ///
    /// RFC 8216 writes the digits in capitals. Small letters are read too:
    /// they say the same bytes, and initialisation vectors are written in
    /// them often enough that a reader refusing them refuses real streams.
    #[must_use]
    pub fn as_hex(&self) -> Option<&str> {
        let text = self.as_enumerated()?;
        let digits = text
            .strip_prefix("0x")
            .or_else(|| text.strip_prefix("0X"))?;
        (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then_some(digits)
    }

    /// The bytes of a hexadecimal sequence. An odd number of digits is read
    /// as if a `0` stood before them, as the number it writes.
    #[must_use]
    pub fn as_hex_bytes(&self) -> Option<Vec<u8>> {
        let digits = self.as_hex()?;
        let mut nibbles: Vec<u8> = Vec::with_capacity(digits.len().saturating_add(1));
        if !digits.len().is_multiple_of(2) {
            nibbles.push(0);
        }
        nibbles.extend(digits.bytes().filter_map(nibble));
        // Every digit is a hexadecimal one and their number is even, so
        // each chunk is a whole byte. The high nibble shifted leaves the
        // low four bits clear, so adding the low one joins the two.
        Some(
            nibbles
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[high, low]| high.wrapping_shl(4).wrapping_add(low))
                .collect(),
        )
    }

    /// A decimal floating-point number: digits with at most one `.` among
    /// them, and at least one digit.
    #[must_use]
    pub fn as_float(&self) -> Option<f64> {
        self.as_enumerated().and_then(float)
    }

    /// A signed decimal floating-point number: a decimal floating-point
    /// number, with a `-` before it where it is negative.
    #[must_use]
    pub fn as_signed_float(&self) -> Option<f64> {
        let text = self.as_enumerated()?;
        match text.strip_prefix('-') {
            Some(magnitude) => float(magnitude).map(|number| -number),
            None => float(text),
        }
    }

    /// A decimal resolution: two decimal integers parted by a small `x`,
    /// the width and then the height.
    #[must_use]
    pub fn as_resolution(&self) -> Option<(u64, u64)> {
        let (width, height) = self.as_enumerated()?.split_once('x')?;
        Some((integer(width)?, integer(height)?))
    }
}

/// Whether it is quoted, and how long it is.
impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Value")
            .field("quoted", &self.quoted)
            .field("len", &self.text.len())
            .finish()
    }
}

/// `text` as a decimal integer of RFC 8216 §4.2.
pub(crate) fn integer(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.len() <= MOST_DIGITS;
    if !digits || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `text` as a decimal floating-point number of RFC 8216 §4.2. Only
/// digits and at most one `.` are let through to the parse, which refuses
/// the two of them that hold no digit: the empty text and `.` alone.
pub(crate) fn float(text: &str) -> Option<f64> {
    let digits = text.bytes().filter(u8::is_ascii_digit).count();
    let points = text.bytes().filter(|byte| *byte == b'.').count();
    let written = points <= 1 && digits.saturating_add(points) == text.len();
    if !written {
        return None;
    }
    text.parse().ok()
}

/// The value of one hexadecimal digit.
const fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit.wrapping_sub(b'0')),
        b'a'..=b'f' => Some(digit.wrapping_sub(b'a').wrapping_add(10)),
        b'A'..=b'F' => Some(digit.wrapping_sub(b'A').wrapping_add(10)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
