//! The rules of this workspace are those of the main one, as the rules
//! every workspace under `standalone/` shares say.

#[path = "../../rules.rs"]
mod rules;

#[test]
fn the_lints_and_the_package_are_those_of_the_main_workspace() {
    rules::lints_and_package(include_str!("../Cargo.toml"));
}

#[test]
fn a_dependency_must_be_what_it_must_be_in_the_main_workspace() {
    rules::dependencies(include_str!("../deny.toml"));
}
