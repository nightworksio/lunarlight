//! What a plain scalar is, by the core schema of YAML 1.2.
//!
//! A scalar written without quotes is a null, a boolean, an integer or a
//! float where it is spelled as the core schema spells one, and text
//! otherwise. The spellings are few and exact, and they are all there are:
//! `yes`, `no`, `on`, `off`, `y` and `n` are text, as are `1_000`, `1:30`,
//! `2001-12-14` and `-0x1f`, whatever YAML 1.1 made of them.

pub(crate) mod yaml11;

/// What a plain scalar is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Plain {
    /// `null`, `Null`, `NULL`, `~`, or nothing at all.
    Null,
    /// `true`, `True`, `TRUE`, `false`, `False` or `FALSE`.
    Bool(bool),
    /// Decimal digits with an optional sign, `0o` and octal digits, or
    /// `0x` and hexadecimal digits.
    Integer(i64),
    /// Digits with a point, an exponent or both, `.inf` with an optional
    /// sign, or `.nan`.
    Float(f64),
    /// Anything else, which is the text it is written as.
    Text,
}

/// An integer is spelled as the core schema spells one, and 64 bits do not
/// hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Overflow;

/// What the plain scalar `text` is.
///
/// A decimal integer is every digit of it: `017` is seventeen, and `0o17`
/// fifteen. A float is the double nearest to what is written, so `1e999`
/// is infinity, as it is to every reader of doubles.
pub(crate) fn plain(text: &str) -> Result<Plain, Overflow> {
    Ok(match text {
        "" | "~" | "null" | "Null" | "NULL" => Plain::Null,
        "true" | "True" | "TRUE" => Plain::Bool(true),
        "false" | "False" | "FALSE" => Plain::Bool(false),
        ".nan" | ".NaN" | ".NAN" => Plain::Float(f64::NAN),
        _ => return number(text),
    })
}

/// What `text` is where it is no word of the schema: a number, or text.
fn number(text: &str) -> Result<Plain, Overflow> {
    // The two bases the schema adds take no sign.
    for (prefix, radix) in [("0o", 8), ("0x", 16)] {
        if let Some(digits) = text.strip_prefix(prefix)
            && all(digits, |digit| digit.is_digit(radix))
        {
            return i64::from_str_radix(digits, radix)
                .map(Plain::Integer)
                .map_err(|_| Overflow);
        }
    }
    let negative = text.starts_with('-');
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    if matches!(unsigned, ".inf" | ".Inf" | ".INF") {
        let infinity = if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        return Ok(Plain::Float(infinity));
    }
    if digits(unsigned) {
        return text.parse().map(Plain::Integer).map_err(|_| Overflow);
    }
    if float(unsigned) {
        // The spelling is one Rust reads too, sign included.
        return Ok(text.parse().map_or(Plain::Text, Plain::Float));
    }
    Ok(Plain::Text)
}

/// Whether `text` is at least one character, and each is one `is` accepts.
fn all(text: &str, is: impl Fn(char) -> bool) -> bool {
    !text.is_empty() && text.chars().all(is)
}

/// Whether `text` is at least one decimal digit, and nothing else.
fn digits(text: &str) -> bool {
    all(text, |digit| digit.is_ascii_digit())
}

/// Whether `unsigned` is a float as the schema spells one, after its sign:
/// `.5`, `5.`, `5.5`, each with or without an exponent, or `5e3`. An
/// exponent is `e` or `E`, an optional sign, and digits.
fn float(unsigned: &str) -> bool {
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (unsigned, None),
    };
    let mantissa = match mantissa.split_once('.') {
        Some(("", fraction)) => digits(fraction),
        Some((whole, fraction)) => digits(whole) && (fraction.is_empty() || digits(fraction)),
        None => digits(mantissa),
    };
    let exponent = exponent
        .is_none_or(|exponent| digits(exponent.strip_prefix(['-', '+']).unwrap_or(exponent)));
    mantissa && exponent
}

#[cfg(test)]
mod tests;
