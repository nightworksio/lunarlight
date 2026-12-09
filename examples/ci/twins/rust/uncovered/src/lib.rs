//! The one function of the project kit.yml holds the kit to, and one no test
//! runs.

/// The sum of `a` and `b`.
#[must_use]
pub fn add(a: i64, b: i64) -> i64 {
    a + b
}

/// What is left of `a` after `b`.
#[must_use]
pub fn subtract(a: i64, b: i64) -> i64 {
    a - b
}
