//! The files of a directory, walked one way by every rule.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::workspace::{NOT_OURS, ReadError, entries};

/// Every file under `directory` with this `extension`, in the order of
/// their paths.
///
/// # Errors
///
/// When `directory`, or one below it, cannot be read.
pub(crate) fn files(directory: &Path, extension: &str) -> Result<Vec<PathBuf>, ReadError> {
    let mut found = Vec::new();
    for path in entries(directory)? {
        if path.is_dir() {
            found.extend(files(&path, extension)?);
        } else if path.extension() == Some(OsStr::new(extension)) {
            found.push(path);
        }
    }
    Ok(found)
}

/// Every file under `directory` that is the repository's own, in the order
/// of their paths: none of what a build writes or a package manager
/// fetches, and none below a directory whose name starts with a dot, but
/// for `.docs`.
///
/// # Errors
///
/// When `directory`, or one below it, cannot be read.
pub(crate) fn ours(directory: &Path) -> Result<Vec<PathBuf>, ReadError> {
    let mut found = Vec::new();
    for path in entries(directory)? {
        if !path.is_dir() {
            found.push(path);
            continue;
        }
        let name = name(&path);
        let hidden = name.starts_with('.') && name != ".docs";
        if !hidden && !NOT_OURS.contains(&name.as_str()) {
            found.extend(ours(&path)?);
        }
    }
    Ok(found)
}

/// The last name of `path`, or nothing for one that has none.
pub(crate) fn name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `path` as it is written from `root`, with `/` between its parts on every
/// host. One that is not below `root` is written whole.
pub(crate) fn from(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .iter()
        .map(OsStr::to_string_lossy)
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_directory_s_files_are_found_by_their_extension_in_order() {
        let scratch = lunarlight_testkit::Scratch::new("lunarlight-arch-walk")
            .expect("the directory is made");
        for path in ["b.json", "a/c.json", "a/c.txt", "a.json", "json"] {
            scratch.write(path, "").expect("the file is written");
        }
        let found: Vec<String> = files(&scratch.join(""), "json")
            .expect("the directory is read")
            .iter()
            .map(|path| from(&scratch.join(""), path))
            .collect();
        assert_eq!(found, ["a/c.json", "a.json", "b.json"]);
        assert!(files(&scratch.join("gone"), "json").is_err());
    }

    #[test]
    fn what_is_fetched_built_or_hidden_is_not_the_repository_s_own() {
        let scratch = lunarlight_testkit::Scratch::new("lunarlight-arch-ours")
            .expect("the directory is made");
        for path in [
            ".docs/a.md",
            ".git/a",
            ".env",
            "a/node_modules/b.ts",
            "a/b.ts",
            "target/b.rs",
        ] {
            scratch.write(path, "").expect("the file is written");
        }
        let root = scratch.join("");
        let found: Vec<String> = ours(&root)
            .expect("the directory is read")
            .iter()
            .map(|path| from(&root, path))
            .collect();
        assert_eq!(found, [".docs/a.md", ".env", "a/b.ts"]);
    }

    #[test]
    fn a_path_is_named_by_its_last_part_and_written_from_its_root() {
        assert_eq!(name(Path::new("vectors/json")), "json");
        assert_eq!(name(Path::new("/")), "");
        assert_eq!(from(Path::new("a/b"), Path::new("a/b/c/d.rs")), "c/d.rs");
        assert_eq!(from(Path::new("x"), Path::new("a/d.rs")), "a/d.rs");
    }
}
