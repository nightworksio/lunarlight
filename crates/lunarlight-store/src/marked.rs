//! A value kept in a store under a mark: the mark on a line of its own, and
//! the value after it. A key the caller did not write holds no mark, so a
//! reader tells its own values from any other.

use std::fmt::Display;
use std::str::FromStr;

/// `value` kept under `mark`: the mark, and `value` as it writes itself, a
/// line each.
#[must_use]
pub fn marked(mark: &str, value: impl Display) -> Vec<u8> {
    format!("{mark}\n{value}").into_bytes()
}

/// What `kept` holds under `mark`, read as a `T`, or `None` where it holds
/// no such mark, or no `T` after it.
#[must_use]
pub fn unmarked<T: FromStr>(mark: &str, kept: &[u8]) -> Option<T> {
    let text = std::str::from_utf8(kept).ok()?;
    text.strip_prefix(mark)?.strip_prefix('\n')?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_read_back_only_under_its_own_mark() {
        let kept = marked("mark 1", 42);
        assert_eq!(kept, b"mark 1\n42");
        assert_eq!(unmarked::<i64>("mark 1", &kept), Some(42));
        for other in [&b"mark 2\n42"[..], b"mark 142", b"mark 1\nforty", b"\xff"] {
            assert_eq!(unmarked::<i64>("mark 1", other), None, "{other:?}");
        }
    }
}
