//! One version, wherever one is written by hand.
//!
//! Every crate of the root workspace takes its version from
//! `[workspace.package]`, and an engine answers it when a package of
//! another language asks which engine it has reached. What cargo cannot
//! hand on is written by hand: the manifests of the other workspaces, the
//! `package.json` and `composer.json` files, the constant a TypeScript
//! package holds the engine's answer against, and the version of the PHP
//! extension a Composer package requires, whose stubs describe that
//! release of it. A release that misses one of them turns that package's
//! hand-off off, or has the stubs describe another extension than the one
//! loaded, and nothing fails.
//! [`stated`] finds every such place, and [`check`] names each that says
//! another version than the root's.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::workspace::{NOT_OURS, ReadError, entries};

/// One place a version is written by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stated {
    /// The file, as written from the root.
    pub file: String,
    /// The line, counted from one.
    pub line: usize,
    /// The version written there.
    pub version: String,
}

/// The version `[workspace.package]` of a root manifest gives every crate.
#[must_use]
pub fn of_workspace(manifest: &str) -> Option<&str> {
    in_manifest(manifest)
        .into_iter()
        .find(|(_, table, _)| *table == "workspace.package")
        .map(|(_, _, version)| version)
}

/// Every version a manifest writes for a package: the `version` of
/// `[package]` and of `[workspace.package]`, each with its line and its
/// table. `version.workspace = true` writes none.
fn in_manifest(manifest: &str) -> Vec<(usize, &str, &str)> {
    let mut table = "";
    let mut found = Vec::new();
    for (index, line) in manifest.lines().enumerate() {
        let line = line.split('#').next().unwrap_or(line).trim();
        if let Some(header) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            table = header.trim();
            continue;
        }
        let version = line
            .split_once('=')
            .filter(|(key, _)| key.trim() == "version")
            .and_then(|(_, value)| quoted(value));
        if let Some(version) = version
            && matches!(table, "package" | "workspace.package")
        {
            found.push((index + 1, table, version));
        }
    }
    found
}

/// The text between the quotes that `text` opens with, single or double.
fn quoted(text: &str) -> Option<&str> {
    let text = text.trim_start();
    let quote = text
        .chars()
        .next()
        .filter(|quote| matches!(quote, '"' | '\''))?;
    let rest = text.get(1..)?;
    rest.split_once(quote).map(|(inside, _)| inside)
}

/// The version a `package.json` or a `composer.json` states at its top, with
/// the line it is on. A file that is not JSON states none.
fn in_json(text: &str) -> Option<(usize, String)> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let version = value.get("version")?.as_str()?.to_owned();
    let line = text
        .lines()
        .position(|line| line.trim_start().starts_with("\"version\""))
        .map_or(1, |index| index + 1);
    Some((line, version))
}

/// The name PHP loads an extension under, as a `composer.json` of type
/// `php-ext` gives it in `php-ext.extension-name`: an extension this
/// repository builds. Any other file names none.
fn extension_built(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    if value.get("type")?.as_str()? != "php-ext" {
        return None;
    }
    let name = value.get("php-ext")?.get("extension-name")?.as_str()?;
    Some(name.to_owned())
}

/// Every version a `composer.json` requires of an extension in `built`, as
/// `"ext-<name>": "1.2.3"` in its `require`, with the line each is on. A
/// requirement of any other extension, as `ext-json`, is not ours to hold.
fn of_extensions(text: &str, built: &BTreeSet<String>) -> Vec<(usize, String)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let Some(required) = value.get("require").and_then(serde_json::Value::as_object) else {
        return Vec::new();
    };
    required
        .iter()
        .filter(|(key, _)| {
            key.strip_prefix("ext-")
                .is_some_and(|name| built.contains(name))
        })
        .filter_map(|(key, version)| {
            let version = version.as_str()?.to_owned();
            let named = format!("\"{key}\"");
            let line = text
                .lines()
                .position(|line| line.trim_start().starts_with(&named))
                .map_or(1, |index| index + 1);
            Some((line, version))
        })
        .collect()
}

/// Every engine version a TypeScript source holds: a constant named
/// `VERSION` whose value is a string, as `const VERSION = '1.2.3'` writes
/// it. A constant whose value is a number is the version of a file format,
/// and is not one of these.
fn in_source(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let (before, after) = line.split_once("VERSION")?;
            let declared = before.trim_end().ends_with("const");
            let version = quoted(after.trim_start().strip_prefix('=')?)?;
            declared.then_some((index + 1, version))
        })
        .collect()
}

/// Every place under `root` a version is written by hand, in the order of
/// their paths: in a `Cargo.toml`, a `package.json`, a `composer.json`, its
/// requirement of an extension a `composer.json` of type `php-ext` builds,
/// and a `.ts` source. A directory whose name starts with a dot is not
/// looked in, nor is one a build writes or a package manager fills.
///
/// # Errors
///
/// When a directory or a file cannot be read.
pub fn stated(root: &Path) -> Result<Vec<Stated>, ReadError> {
    let mut files = Vec::new();
    for path in entries(root)? {
        walk(&path, &mut files)?;
    }
    let mut read = Vec::new();
    for path in files {
        let name = path.file_name().and_then(OsStr::to_str);
        let extension = path.extension().and_then(OsStr::to_str);
        let kind = match (name, extension) {
            (Some("Cargo.toml"), _) => Kind::Manifest,
            (Some("package.json"), _) => Kind::Json,
            (Some("composer.json"), _) => Kind::Composer,
            (_, Some("ts")) => Kind::Source,
            _ => continue,
        };
        let text = std::fs::read_to_string(&path).map_err(|source| ReadError::Io {
            path: path.clone(),
            source,
        })?;
        read.push((path, kind, text));
    }
    let built: BTreeSet<String> = read
        .iter()
        .filter(|(_, kind, _)| matches!(kind, Kind::Composer))
        .filter_map(|(_, _, text)| extension_built(text))
        .collect();
    let mut found = Vec::new();
    for (path, kind, text) in read {
        let file = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let at = |line: usize, version: &str| Stated {
            file: file.clone(),
            line,
            version: version.to_owned(),
        };
        match kind {
            Kind::Manifest => found.extend(
                in_manifest(&text)
                    .into_iter()
                    .map(|(line, _, version)| at(line, version)),
            ),
            Kind::Json => found.extend(in_json(&text).map(|(line, version)| at(line, &version))),
            Kind::Composer => {
                let mut stated: Vec<(usize, String)> = in_json(&text).into_iter().collect();
                stated.extend(of_extensions(&text, &built));
                stated.sort();
                found.extend(stated.iter().map(|(line, version)| at(*line, version)));
            }
            Kind::Source => found.extend(
                in_source(&text)
                    .into_iter()
                    .map(|(line, version)| at(line, version)),
            ),
        }
    }
    Ok(found)
}

/// What a file that may state a version is.
enum Kind {
    /// A `Cargo.toml`.
    Manifest,
    /// A `package.json`.
    Json,
    /// A `composer.json`, which may require an extension built here too.
    Composer,
    /// A TypeScript source.
    Source,
}

/// Every file at or under `path` that is the repository's own.
fn walk(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), ReadError> {
    if !path.is_dir() {
        files.push(path.to_path_buf());
        return Ok(());
    }
    let name = path.file_name().and_then(OsStr::to_str);
    if name.is_none_or(|name| name.starts_with('.') || NOT_OURS.contains(&name)) {
        return Ok(());
    }
    for inner in entries(path)? {
        walk(&inner, files)?;
    }
    Ok(())
}

/// Every place under `root` that states another version than
/// `[workspace.package]` of the root manifest, one sentence for each, and
/// one for a root manifest that gives no version.
///
/// # Errors
///
/// When a directory or a file cannot be read.
pub fn check(root: &Path) -> Result<Vec<String>, ReadError> {
    let manifest = root.join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest).map_err(|source| ReadError::Io {
        path: manifest,
        source,
    })?;
    let Some(version) = of_workspace(&text) else {
        return Ok(vec![
            "Cargo.toml gives no version in [workspace.package], which every other version is held to".to_owned(),
        ]);
    };
    Ok(stated(root)?
        .into_iter()
        .filter(|stated| stated.version != version)
        .map(|stated| {
            format!(
                "{}:{}: says version {}, and [workspace.package] of the root Cargo.toml says {version}; write {version}",
                stated.file, stated.line, stated.version
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_states_the_version_of_its_package_and_of_its_workspace() {
        let manifest = "[workspace.package]\nversion = \"1.2.3\" # Why.\nedition = \"2024\"\n\n[package]\nname = \"a\"\nversion = '0.1.0'\n\n[dependencies]\nserde = { version = \"1\" }\nversion = \"9\"\n\n[package.metadata]\nversion = \"8\"\n";
        assert_eq!(
            in_manifest(manifest),
            [(2, "workspace.package", "1.2.3"), (7, "package", "0.1.0")]
        );
        assert_eq!(of_workspace(manifest), Some("1.2.3"));
        let inherits = "[package]\nversion.workspace = true\n# version = \"3\"\nversion = 3\nversion = \"open\n";
        assert_eq!(in_manifest(inherits), []);
        assert_eq!(of_workspace("[package]\nversion = \"1\"\n"), None);
    }

    #[test]
    fn a_json_file_states_the_version_at_its_top_with_its_line() {
        let json = "{\n  \"name\": \"a\",\n  \"version\": \"1.2.3\",\n  \"nested\": { \"version\": \"9\" }\n}\n";
        assert_eq!(in_json(json), Some((3, "1.2.3".to_owned())));
        assert_eq!(in_json("{\"version\":\"2\"}"), Some((1, "2".to_owned())));
        assert_eq!(
            in_json("{ \"name\": \"a\", \"nested\": { \"version\": \"9\" } }"),
            None
        );
        assert_eq!(in_json("{ \"version\": 3 }"), None);
        assert_eq!(in_json("not json"), None);
    }

    #[test]
    fn a_composer_package_of_type_php_ext_names_the_extension_built() {
        let ext = r#"{ "type": "php-ext", "php-ext": { "extension-name": "a" } }"#;
        assert_eq!(extension_built(ext), Some("a".to_owned()));
        for other in [
            r#"{ "type": "library", "php-ext": { "extension-name": "a" } }"#,
            r#"{ "php-ext": { "extension-name": "a" } }"#,
            r#"{ "type": "php-ext" }"#,
            r#"{ "type": "php-ext", "php-ext": {} }"#,
            r#"{ "type": "php-ext", "php-ext": { "extension-name": 1 } }"#,
            r#"{ "type": 1 }"#,
            "not json",
        ] {
            assert_eq!(extension_built(other), None, "{other}");
        }
    }

    #[test]
    fn a_composer_package_states_the_version_it_requires_of_an_extension_built_here() {
        let built: BTreeSet<String> = ["a".to_owned()].into();
        let json = "{\n  \"name\": \"x/ext-a\",\n  \"require\": {\n    \"php\": \"^8.4\",\n    \"ext-json\": \"*\",\n    \"ext-a\": \"1.2.3\"\n  }\n}\n";
        assert_eq!(of_extensions(json, &built), [(6, "1.2.3".to_owned())]);
        assert_eq!(
            of_extensions("{\"require\":{\"ext-a\":\"2\"}}", &built),
            [(1, "2".to_owned())]
        );
        assert_eq!(of_extensions(json, &BTreeSet::new()), []);
        for nothing in [
            "{ \"require\": { \"ext-a\": 1 } }",
            "{ \"require-dev\": { \"ext-a\": \"1\" } }",
            "{ \"require\": [] }",
            "{ \"require\": { \"a\": \"1\" } }",
            "not json",
        ] {
            assert_eq!(of_extensions(nothing, &built), [], "{nothing}");
        }
    }

    #[test]
    fn a_source_states_the_version_its_string_constant_holds() {
        let ts = "export const VERSION = \"0.4.0\";\nexport const VERSION = 1;\nconst only = `version ${VERSION} only`;\nif (version !== VERSION) {}\nconst MY_VERSION_NAME = 'x';\nlet VERSION = '9';\nconst VERSION: string;\n";
        assert_eq!(in_source(ts), [(1, "0.4.0")]);
        assert_eq!(in_source("const  VERSION='2';"), [(1, "2")]);
        assert_eq!(in_source("public const string VERSION = '2';"), []);
    }

    #[test]
    fn only_text_in_quotes_is_a_version() {
        assert_eq!(quoted(" \"1\" "), Some("1"));
        assert_eq!(quoted("'1';"), Some("1"));
        assert_eq!(quoted("\"1'"), None);
        assert_eq!(quoted("1"), None);
        assert_eq!(quoted(""), None);
    }
}
