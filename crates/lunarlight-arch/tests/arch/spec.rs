//! SPEC.md and the files of its layers held to the table and to the tree.

use lunarlight_arch::spec;
use lunarlight_arch::table::{SPEC, TABLE};

use crate::held::{held, workspace};

/// SPEC 2.2's diagram, SPEC 2.3's table and each heading of a layer's file
/// name exactly the table's components, and say "(Rust only)" exactly where
/// no other language has a package.
#[test]
fn the_specification_names_every_component_and_says_which_have_twins() {
    let broken =
        spec::findings(&TABLE, &SPEC, &workspace()).expect("the specification can be read");
    held("the specification and the table differ", &broken);
}
