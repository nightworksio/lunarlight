//! The lines of a file: how many it has within its bounds.

use lunarlight_lines::{Ends, split};

use crate::{Error, Kind, Limits};

/// Holds `text` to `limits`: its bytes, and every line of it that holds a
/// byte, its line end among them. A line ends at `\n`, a `\r` before
/// which is part of the line end, and a text that ends in a line end has
/// no empty line after it.
///
/// # Errors
///
/// [`Kind::TooLarge`] for a text longer than `limits` allow, and
/// [`Kind::TooManyLines`] at the first line past them.
pub(crate) fn bounded(text: &str, limits: Limits) -> Result<(), Error> {
    if text.len() > limits.most_bytes() {
        let kind = Kind::TooLarge {
            limit: limits.most_bytes(),
        };
        return Err(Error::new(kind, text, limits.most_bytes()));
    }
    let mut held = split(text, Ends::Newline).filter(|line| !line.whole.is_empty());
    match held.nth(limits.most_lines()) {
        Some(line) => {
            let kind = Kind::TooManyLines {
                limit: limits.most_lines(),
            };
            Err(Error::new(kind, text, line.whole.start))
        }
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_past_a_bound_is_refused_where_it_passes() {
        let refused = bounded("abc", Limits::new().bytes(2)).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.at()),
            (Kind::TooLarge { limit: 2 }, Some(2))
        );
        // A text of as many bytes as the bound is within it.
        assert!(bounded("abc", Limits::new().bytes(3)).is_ok());
        assert!(bounded("abc", Limits::new().bytes(4)).is_ok());
        assert!(bounded("", Limits::new().bytes(0)).is_ok());
        let refused = bounded("a\nb\nc\n", Limits::new().lines(2)).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.at(), refused.line()),
            (Kind::TooManyLines { limit: 2 }, Some(4), Some(3))
        );
        assert!(bounded("a\nb\n", Limits::new().lines(2)).is_ok());
        assert!(bounded("a\nb", Limits::new().lines(2)).is_ok());
        assert!(bounded("a\r\nb\rc\n\nd", Limits::new().lines(4)).is_ok());
        assert!(bounded("a\r\nb\rc\n\nd", Limits::new().lines(3)).is_err());
        assert!(bounded("", Limits::new().lines(0)).is_ok());
    }
}
