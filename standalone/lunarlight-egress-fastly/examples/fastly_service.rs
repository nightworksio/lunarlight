//! The suite of every host that connects by itself, as a Compute program that
//! runs it against the service its argument names and writes what it says.
//! `tests/viceroy.mjs` runs it in Viceroy.

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
#[path = "../../../crates/lunarlight-egress/tests/hosted/suite.rs"]
mod suite;

fn main() {
    #[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
    run();
}

/// Runs the suite against the service, the one argument that is a URL, and
/// writes what it says. No executor runs in a Compute program: Fastly
/// answers each call before the program runs on, so what the suite does is
/// over by the time it is polled once.
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
fn run() {
    use std::io::Write as _;

    let service = std::env::args()
        .find(|argument| argument.starts_with("http://"))
        .unwrap_or_default();
    let suite = suite::conformance(lunarlight_egress_fastly::client, &service);
    let said = lunarlight_testkit::answered(suite).unwrap_or_else(|waiting| waiting.to_string());
    // What was not written fails the script that reads it, as no line of it
    // says the suite conforms.
    let _ = std::io::stdout().write_all(said.as_bytes());
}
