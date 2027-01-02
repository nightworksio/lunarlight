//! The module of each engine built as a Worker carries it, held to its
//! budget and run through its engine's vectors in Node, as
//! `bindings/wasm/vectors.sh` does in CI's vectors tier. Its glue compiles
//! for wasm32 alone, so this is what tests a mutant of it: a mutant that
//! answers a vector otherwise, that grows past a budget or that does not
//! build fails it.

use std::time::Duration;

/// How long it may say nothing: each build names the crates it compiles.
const SILENT: Duration = Duration::from_mins(2);

/// How long it may run: it builds a module for each engine, from nothing where
/// a mutant's tree is new, which takes a slow runner past four minutes.
const WHOLE: Duration = Duration::from_mins(10);

#[test]
#[ignore = "it needs node, pnpm with the TypeScript packages installed, wasm-opt and wasm-bindgen"]
#[expect(
    clippy::disallowed_types,
    reason = "node builds each engine's module and runs its vectors"
)]
fn every_engine_s_module_answers_its_vectors_within_its_budget() {
    lunarlight_testkit::conforms_in_node!(within(SILENT, WHOLE), "tests/vectors.mjs").unwrap();
}
