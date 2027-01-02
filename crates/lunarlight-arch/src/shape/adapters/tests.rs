use super::*;
use crate::shape::findings as shape_findings;
use crate::shape::tests::{Scratch, TABLE};

fn found(name: &str, adapter: &str) -> Vec<String> {
    let scratch = Scratch::new("adapters");
    scratch.write(
        "crates/core/src/lib.rs",
        "#![deny(clippy::arithmetic_side_effects)]\n\
         lunarlight_port::port! { pub trait Kv { fn get(&self) -> u8; } }\n\
         lunarlight_port::port! { pub trait Sql { fn run(&self) -> u8; } }\n",
    );
    scratch.write(
        &format!("crates/{name}/src/lib.rs"),
        &format!("#![deny(clippy::arithmetic_side_effects)]\n{adapter}"),
    );
    let packages = vec![scratch.package("core"), scratch.package(name)];
    shape_findings(&TABLE, &scratch.workspace(packages))
        .expect("every file is read")
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn an_adapter_of_one_port_is_named_after_it() {
    let text = "pub struct Sqlite;\nimpl core::Sql for Sqlite {}\nimpl Current for Sqlite {}\n\
        pub struct BranchKv;\nimpl Kv for BranchKv {}\n\
        pub struct Deno;\nimpl Kv for Deno {}\nimpl Sql for Deno {}\n\
        pub struct Table;\nimpl Clone for Table {}\n\
        struct Hidden;\nimpl Kv for Hidden {}\n\
        port! { pub trait Function { fn run(&self) -> u8; } }\n\
        pub struct Served;\nimpl Function for Served {}\n";
    let told = [
        "crates/adapter/src/lib.rs:2: `Sqlite` carries out the port `Sql`; name it `<Host>Sql`, as every adapter of one port is named",
    ];
    assert_eq!(found("adapter", text), told);
    assert_eq!(
        found("backend", text),
        [told[0].replace("adapter/src", "backend/src")]
    );
}

#[test]
fn a_core_crate_names_what_carries_out_its_port_as_it_likes() {
    assert_eq!(
        found("kept", "pub struct Memory;\nimpl Kv for Memory {}\n"),
        Vec::<String>::new()
    );
}
