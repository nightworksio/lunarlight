//! The client in Rust that `tests/clients.rs` compiles is the one the
//! generator writes of the round trips' contract.
//!
//! The files under `tests/clients/rust/` are generated, and never written
//! by hand. This test holds them to the generator, and writes them anew
//! where testkit's switch asks:
//!
//! ```text
//! LUNARLIGHT_REFRESH_GOLDEN=1 cargo test -p lunarlight-moth-contract --test clients_written
//! ```
//!
//! It is a test of its own, which does not compile those files, so that
//! it writes them where they are stale and the test that compiles them
//! does not build.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use lunarlight_moth_contract::{Client, Language};
use lunarlight_testkit::golden::REFRESH;

/// The contract the round trips call, and its types.
#[path = "clients/notes.rs"]
mod described;

/// Each file under `directory`, by its path from it with `under` before
/// it, into `files`.
#[expect(
    clippy::disallowed_methods,
    reason = "the client compiled is a directory of the repository"
)]
fn kept(directory: &Path, under: &str, files: &mut BTreeMap<String, String>) -> io::Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let name = format!("{under}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            kept(&entry.path(), &format!("{name}/"), files)?;
        } else {
            files.insert(name, std::fs::read_to_string(entry.path())?);
        }
    }
    Ok(())
}

/// Writes `written` as the files under `directory`, and takes out each
/// file of `stale` that is none of them.
#[expect(
    clippy::disallowed_methods,
    reason = "the client compiled is a directory of the repository"
)]
fn refresh(
    directory: &Path,
    written: &BTreeMap<String, String>,
    stale: &BTreeMap<String, String>,
) -> io::Result<()> {
    for gone in stale.keys().filter(|path| !written.contains_key(*path)) {
        std::fs::remove_file(directory.join(gone))?;
    }
    for (path, text) in written {
        let file = directory.join(path);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(file, text)?;
    }
    Ok(())
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "testkit's switch of the environment asks for the files to be written"
)]
fn the_rust_client_compiled_beside_is_the_one_written() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/clients/rust");
    let files = Client::new(Language::Rust)
        .files(&described::notes().unwrap())
        .unwrap();
    let written: BTreeMap<String, String> = files
        .into_iter()
        .map(|file| (file.path, file.text))
        .collect();
    let mut held = BTreeMap::new();
    kept(&directory, "", &mut held).unwrap();
    // CI never sets the switch: a check that writes passes whatever the
    // generator gives.
    if std::env::var_os(REFRESH).is_some_and(|asked| asked == "1") {
        refresh(&directory, &written, &held).unwrap();
        return;
    }
    let anew =
        format!("Run the test with {REFRESH}=1 to write it, and read the change in the diff.");
    let paths = |files: &BTreeMap<String, String>| files.keys().cloned().collect::<Vec<String>>();
    assert_eq!(paths(&held), paths(&written), "{anew}");
    for (path, text) in &written {
        assert!(
            held.get(path) == Some(text),
            "{path} is not what the generator writes. {anew}"
        );
    }
}
