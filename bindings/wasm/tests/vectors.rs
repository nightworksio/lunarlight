//! The module of each engine built as a Worker carries it, held to its
//! budget and run through its engine's vectors in Node, as
//! `bindings/wasm/vectors.sh` does in CI's vectors tier. Its glue compiles
//! for wasm32 alone, so this is what tests a mutant of it: a mutant that
//! answers a vector otherwise, that grows past a budget or that does not
//! build fails it.

#[test]
#[ignore = "it needs node, pnpm with the TypeScript packages installed, wasm-opt and wasm-bindgen"]
#[expect(
    clippy::disallowed_types,
    reason = "node builds each engine's module and runs its vectors"
)]
fn every_engine_s_module_answers_its_vectors_within_its_budget() {
    lunarlight_testkit::conforms_in_node!("tests/vectors.mjs").unwrap();
}
