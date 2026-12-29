//! Each crate that keeps a catalog of its messages, held to it: no fault in
//! any language, and the code beside it the code it is written as. The
//! catalogs are held to one another too: one English text is said one way in
//! each language, whichever crate says it.

use std::fs;
use std::path::{Path, PathBuf};

use lunarlight_catalog::{Catalog, Limits, SETTINGS};

use crate::held::{held, root};

/// The files of the catalog in `directory`, each its name and its text, in
/// the order of their names.
fn files(directory: &Path) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = fs::read_dir(directory)
        .expect("the catalog can be listed")
        .map(|entry| {
            let path = entry.expect("the catalog can be listed").path();
            let name = path.file_name().expect("a file has a name");
            let text = fs::read_to_string(&path).expect("the catalog can be read");
            (name.to_string_lossy().into_owned(), text)
        })
        .collect();
    files.sort();
    files
}

/// What is wrong with the catalog of the crate in `home`, and with the code
/// kept beside it, each sentence naming the crate.
fn broken(home: &Path) -> Vec<String> {
    let files = files(&home.join("messages"));
    let crate_name = home.file_name().expect("a crate has a name");
    let named = |what: String| format!("{}: {what}", crate_name.to_string_lossy());
    let files = files
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()));
    let catalog = match Catalog::read(files, Limits::new()) {
        Ok(catalog) => catalog,
        Err(error) => return vec![named(error.with_path().to_string())],
    };
    let written = match catalog.code() {
        Ok(written) => written,
        Err(found) => return found.iter().map(|one| named(one.to_string())).collect(),
    };
    written
        .iter()
        .filter(|code| fs::read_to_string(home.join(code.file())).ok().as_deref() != Some(code.text()))
        .map(|code| {
            named(format!(
                "{} is not what its messages are written as; run `lunarlight-check messages --write`",
                code.file()
            ))
        })
        .collect()
}

/// The directory of each crate that has a catalog.
fn homes() -> Vec<PathBuf> {
    let mut homes: Vec<_> = fs::read_dir(root().join("crates"))
        .expect("the crates can be listed")
        .map(|entry| entry.expect("the crates can be listed").path())
        .filter(|home| home.join("messages").join(SETTINGS).is_file())
        .collect();
    homes.sort();
    homes
}

/// Every text a crate says is in its catalog, whose code is written and
/// never edited: a fault in a catalog, or a file that says another thing,
/// fails here.
#[test]
fn every_crate_s_messages_have_no_fault_and_are_the_code_beside_them() {
    let homes = homes();
    assert_ne!(homes, Vec::<PathBuf>::new());
    let broken: Vec<String> = homes.iter().flat_map(|home| broken(home)).collect();
    held("a crate's messages are not whole", &broken);
}

/// A person reads one sentence for one thing, whichever crate said it: a
/// translation that differs from another of the same English fails here, but
/// for a pair a catalog keeps apart and says why.
#[test]
fn one_english_text_is_said_one_way_in_every_catalog() {
    // A catalog that cannot be read fails the test above, by its crate.
    let catalogs: Vec<Catalog> = homes()
        .iter()
        .filter_map(|home| {
            let files = files(&home.join("messages"));
            let files = files
                .iter()
                .map(|(name, text)| (name.as_str(), text.as_str()));
            Catalog::read(files, Limits::new()).ok()
        })
        .collect();
    assert!(!catalogs.is_empty());
    let catalogs: Vec<&Catalog> = catalogs.iter().collect();
    let found: Vec<String> = lunarlight_catalog::agreed(&catalogs)
        .iter()
        .map(ToString::to_string)
        .collect();
    held("one English text is said two ways", &found);
}
