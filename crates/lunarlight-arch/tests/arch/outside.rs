//! What an implementation outside this repository is handed, held as it is
//! on disk: the table of components in `vectors/README.md`, beside the
//! vectors, the Rust runners and the schemas of each component, and the
//! vectors' numbers and names, which a reader in every language reads alike.

use std::path::Path;

use lunarlight_arch::table::TABLE;
use lunarlight_arch::{kinds, readers};

/// AGENTS.md rule 4, for an implementation outside this repository: the
/// README names every component with vectors and every kind of case each
/// asks, each kind is one a Rust runner tells apart, and each component's
/// schema says the same.
#[test]
fn the_table_of_components_names_every_component_and_kind() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let broken = kinds::check(&TABLE, &root).expect("the table and the vectors can be read");
    assert!(
        broken.is_empty(),
        "the table of components in vectors/README.md does not say what the vectors are:\n  {}\n",
        broken.join("\n  ")
    );
}

/// AGENTS.md rule 4, for a reader in any language: no vector holds a number
/// one language reads otherwise than another, or a name one runner passes
/// over and another reads.
#[test]
fn every_vector_is_read_alike_in_every_language() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let broken = readers::check(&root).expect("the vectors can be read");
    assert!(
        broken.is_empty(),
        "these vectors are not read alike in every language:\n  {}\n",
        broken.join("\n  ")
    );
}
