//! Writes the page of an error index, and refuses a code that was removed or
//! reused. `lunarlight_problem::index::filter` says how it is used.

#![forbid(unsafe_code)]

use std::io::{self, IsTerminal, Read};
use std::process::ExitCode;

use lunarlight_problem::index::filter;

fn main() -> ExitCode {
    let input = io::stdin();
    // A terminal has no index to give. Reading none of it says how the filter
    // is used, where reading it would wait for ever.
    let most = if input.is_terminal() { 0 } else { u64::MAX };
    ExitCode::from(filter(
        &mut input.take(most),
        &mut io::stdout(),
        &mut io::stderr(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_how_it_is_used_where_it_is_given_nothing() {
        // The suite runs a test with nothing on its standard input.
        assert_eq!(main(), ExitCode::from(2));
    }
}
