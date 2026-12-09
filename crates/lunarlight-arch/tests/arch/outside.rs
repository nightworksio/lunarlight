//! What an implementation outside this repository is handed, held as it is
//! on disk: the vectors' numbers and names, which a reader in every language
//! reads alike.

use std::path::Path;

use lunarlight_arch::readers;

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
