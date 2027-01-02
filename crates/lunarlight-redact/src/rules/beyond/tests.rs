//! What the lines that are of no value cost.

use crate::redactor::Redactor;
use crate::testing::looks;

/// Most lines open nothing and are of nothing, and are read for no value that goes
/// on.
#[test]
fn a_line_that_opens_nothing_and_is_of_nothing_is_passed() {
    let redactor = Redactor::builder().build().unwrap();
    let text = "an ordinary line of a log\n".repeat(1_000);
    let work = looks(|| drop(redactor.text(&text)));
    assert!(work < 3 * text.len(), "{work}");
}
