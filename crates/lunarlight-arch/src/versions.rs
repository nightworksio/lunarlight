//! One version, wherever one is written by hand.
//!
//! Every crate of the root workspace takes its version from
//! `[workspace.package]`, and an engine answers it when a package of
//! another language asks which engine it has reached. What cargo cannot
//! hand on is written by hand: the manifests of the other workspaces, the
//! `package.json`, `composer.json` and `pyproject.toml` files, the constant
//! a TypeScript, a Python, a Go or a Swift package holds the engine's answer against, the
//! version of the PHP extension a Composer package requires, or resolves
//! against as its platform's, whose stubs describe that release of it, and the version of a Python package of
//! ours another one requires. A release that misses one of them turns that package's
//! hand-off off, or has the stubs describe another extension than the one
//! loaded, and nothing fails. Each manifest asks for a crate of ours by its
//! path at a version too, which crates.io holds the dependency to, and cargo
//! refuses a crate whose version is not the one it is asked for at: the root's
//! `[workspace.dependencies]`, and each workspace of its own under
//! `standalone/`, which cannot take them. And a page that says how a package
//! is installed names a version where its language asks for one, as a
//! project written to start from does in its manifest, so a reader of one
//! release would be told to take another.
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
/// `[package]` and of `[workspace.package]`, and the one each dependency
/// written by its path on a line of a dependency table asks for, each with
/// its line and its table. `version.workspace = true` writes none, nor
/// does a dependency on a registry's crate, which is not ours to hold.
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
        let asked = line
            .split_once('=')
            .filter(|_| of_dependencies(table))
            .and_then(|(_, value)| by_path(value));
        found.extend(asked.map(|version| (index + 1, table, version)));
    }
    found
}

/// Whether a table of a manifest lists dependencies: those of a package,
/// of its tests, of its build script, of a target or of its workspace.
fn of_dependencies(table: &str) -> bool {
    let kind = table
        .strip_prefix("target.")
        .and_then(|rest| rest.rsplit_once('.'))
        .map_or(table, |(_, kind)| kind);
    matches!(
        kind,
        "dependencies" | "dev-dependencies" | "build-dependencies"
    ) || table == "workspace.dependencies"
}

/// The version an inline table such as `{ path = "a", version = "1.2.3" }`
/// asks for a crate at, where it names the crate by its path too.
fn by_path(value: &str) -> Option<&str> {
    let inner = value.trim().strip_prefix('{')?;
    let entries = top_level(inner);
    let given = |wanted: &str| {
        entries.iter().find_map(|entry| {
            entry
                .split_once('=')
                .filter(|(key, _)| key.trim() == wanted)
                .and_then(|(_, value)| quoted(value))
        })
    };
    given("path").and(given("version"))
}

/// The entries of an inline table's text after its `{`, apart at each
/// comma outside a string, an array or a table within it, up to its `}`.
fn top_level(inner: &str) -> Vec<&str> {
    let mut entries = Vec::new();
    let mut depth = 0_usize;
    let mut quote = None;
    let mut start = 0;
    for (at, symbol) in inner.char_indices() {
        match (quote, symbol) {
            (Some(open), _) if symbol == open => quote = None,
            (None, '"' | '\'') => quote = Some(symbol),
            (None, '[' | '{') => depth += 1,
            (None, ',' | '}') if depth == 0 => {
                entries.extend(inner.get(start..at));
                start = at + 1;
                if symbol == '}' {
                    return entries;
                }
            }
            (None, ']' | '}') => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    entries
}

/// Every version a `pyproject.toml` writes by hand, in the order of its
/// lines: the `version` of `[project]`, and each `lunarlight-<name>==<version>`
/// it requires, which pins a package of ours to the release it was written
/// beside. A requirement of any other package is not ours to hold.
fn in_pyproject(text: &str) -> Vec<(usize, &str)> {
    let mut table = "";
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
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
            .filter(|(key, _)| table == "project" && key.trim() == "version")
            .and_then(|(_, value)| quoted(value));
        found.extend(version.map(|version| (index + 1, version)));
        found.extend(
            line.split('"')
                .skip(1)
                .step_by(2)
                .filter_map(pinned)
                .map(|version| (index + 1, version)),
        );
    }
    found
}

/// The version a requirement such as `lunarlight-redact==1.2.3` pins a
/// package of ours to.
fn pinned(requirement: &str) -> Option<&str> {
    let (name, version) = requirement.strip_prefix("lunarlight-")?.split_once("==")?;
    names_ours(name.trim_end()).then_some(version.trim())
}

/// Whether `name` is the rest of a package's name after `lunarlight-`.
fn names_ours(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

/// Every version a page or a manifest kept as text asks for a package of
/// ours at, each on a line of its own. What starts with no digit is a place
/// a version is written into, as `{{version}}` is, and not one.
fn in_text(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let version = by_cargo(line)
                .or_else(|| by_gradle(line))
                .or_else(|| by_swiftpm(line))?;
            version
                .starts_with(|first: char| first.is_ascii_digit())
                .then_some((index + 1, version))
        })
        .collect()
}

/// The version of `lunarlight-redact = "1.2.3"`, a line of a manifest.
fn by_cargo(line: &str) -> Option<&str> {
    let (name, version) = line.strip_prefix("lunarlight-")?.split_once('=')?;
    names_ours(name.trim_end())
        .then(|| quoted(version))
        .flatten()
}

/// The version of `io.nightworks.lunarlight:lunarlight-redact:1.2.3`, the
/// coordinates of a package on Maven Central.
fn by_gradle(line: &str) -> Option<&str> {
    let (_, package) = line.split_once("io.nightworks.lunarlight:lunarlight-")?;
    let (name, version) = package.split_once(':')?;
    let ends = |symbol: char| !(symbol.is_ascii_alphanumeric() || matches!(symbol, '.' | '-'));
    names_ours(name)
        .then(|| version.split(ends).next())
        .flatten()
}

/// The version of `.package(url: "…/lunarlight-swift", from: "1.2.3")`, which
/// may be asked for up to the next minor too.
fn by_swiftpm(line: &str) -> Option<&str> {
    let (_, asked) = line.split_once("/lunarlight-swift\"")?;
    quoted(asked.split_once("from:")?.1)
}

/// Every engine version a Python module holds: a name `VERSION` bound at
/// its top to a string, as `VERSION: Final = "1.2.3"` writes it.
fn in_python(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let rest = line.strip_prefix("VERSION")?.trim_start();
            let value = match rest.strip_prefix(':') {
                Some(annotated) => annotated.split_once('=')?.1,
                None => rest.strip_prefix('=')?,
            };
            quoted(value).map(|version| (index + 1, version))
        })
        .collect()
}

/// Every engine version a Go source holds: a constant `Version` declared
/// at its top to a string, as `const Version = "1.2.3"` writes it. A
/// constant inside a block or a function is not the module's.
fn in_go(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let rest = line.strip_prefix("const Version")?.trim_start();
            quoted(rest.strip_prefix('=')?).map(|version| (index + 1, version))
        })
        .collect()
}

/// Every engine version a Swift source holds: a public constant `version`
/// declared at its top to a string, as `public let version = "1.2.3"` writes
/// it. One inside a type or a function is indented, and is not the
/// package's.
fn in_swift(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let rest = line.strip_prefix("public let version")?.trim_start();
            quoted(rest.strip_prefix('=')?).map(|version| (index + 1, version))
        })
        .collect()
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

/// Every version a `composer.json` writes of an extension in `built`, with
/// the line each is on: what its `require` asks for, as `"ext-<name>":
/// "1.2.3"`, and what its `config.platform` says the extension is, which
/// Composer resolves against in place of the one loaded. A pin of any
/// other extension, as `ext-json`, is not ours to hold.
fn of_extensions(text: &str, built: &BTreeSet<String>) -> Vec<(usize, String)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let lines = key_lines(text);
    let required = value.get("require");
    let platform = value
        .get("config")
        .and_then(|config| config.get("platform"));
    [
        (&["require"][..], required),
        (&["config", "platform"][..], platform),
    ]
    .into_iter()
    .filter_map(|(section, table)| Some((section, table?.as_object()?)))
    .flat_map(|(section, table)| {
        let lines = &lines;
        table
            .iter()
            .filter(|(key, _)| {
                key.strip_prefix("ext-")
                    .is_some_and(|name| built.contains(name))
            })
            .filter_map(move |(key, version)| {
                let line = lines
                    .iter()
                    .rev()
                    .find(|(path, _)| {
                        path.split_last().is_some_and(|(last, before)| {
                            last == key && before.iter().eq(section.iter())
                        })
                    })
                    .map_or(1, |(_, line)| *line);
                Some((line, version.as_str()?.to_owned()))
            })
    })
    .collect()
}

/// Each key of a JSON document with the line it is written on, by the
/// keys that lead to it from the top, an array's members under `[]`.
/// `serde_json` keeps a value and not where it was written, so this follows
/// the text's brackets and strings, each string read by `serde_json`, so a
/// key written with an escape is the key it reads as. Of a key written
/// twice in one object `serde_json` keeps the last, which is listed last.
fn key_lines(text: &str) -> Vec<(Vec<String>, usize)> {
    // Each open container: whether it is an object, and the key of the
    // member it is reading.
    let mut open: Vec<(bool, String)> = Vec::new();
    let mut found = Vec::new();
    let mut line = 1;
    let mut wants_key = false;
    let mut chars = text.char_indices();
    while let Some((at, symbol)) = chars.next() {
        match symbol {
            '\n' => line += 1,
            '{' | '[' => {
                wants_key = symbol == '{';
                open.push((wants_key, "[]".to_owned()));
            }
            '}' | ']' => {
                open.pop();
                wants_key = false;
            }
            ',' => wants_key = open.last().is_some_and(|(object, _)| *object),
            '"' => {
                let mut escaped = false;
                let end = chars
                    .by_ref()
                    .find(|(_, next)| {
                        let closes = *next == '"' && !escaped;
                        escaped = *next == '\\' && !escaped;
                        closes
                    })
                    .map_or(text.len(), |(end, _)| end + 1);
                let read = text
                    .get(at..end)
                    .and_then(|quoted| serde_json::from_str::<String>(quoted).ok());
                if let (true, Some(key), Some((_, member))) = (wants_key, read, open.last_mut()) {
                    *member = key;
                    found.push((open.iter().map(|(_, key)| key.clone()).collect(), line));
                    wants_key = false;
                }
            }
            _ => {}
        }
    }
    found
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
/// a `pyproject.toml`, a `.ts`, a `.py`, a `.go` or a `.swift` source, and
/// what a page or a `Cargo.toml.txt`, the manifest of a project to start
/// from, asks for a package of ours at. A directory whose name starts with a
/// dot is not looked in but for `.docs`, nor is one a build writes or a
/// package manager fills.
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
            (Some("pyproject.toml"), _) => Kind::Pyproject,
            (Some("Cargo.toml.txt"), _) | (_, Some("md")) => Kind::Text,
            (_, Some("ts")) => Kind::Source,
            (_, Some("py")) => Kind::Python,
            (_, Some("go")) => Kind::Go,
            (_, Some("swift")) => Kind::Swift,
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
            Kind::Pyproject => found.extend(
                in_pyproject(&text)
                    .into_iter()
                    .map(|(line, version)| at(line, version)),
            ),
            Kind::Python => found.extend(
                in_python(&text)
                    .into_iter()
                    .map(|(line, version)| at(line, version)),
            ),
            Kind::Go => found.extend(
                in_go(&text)
                    .into_iter()
                    .map(|(line, version)| at(line, version)),
            ),
            Kind::Swift => found.extend(
                in_swift(&text)
                    .into_iter()
                    .map(|(line, version)| at(line, version)),
            ),
            Kind::Text => found.extend(
                in_text(&text)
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
    /// A `pyproject.toml`.
    Pyproject,
    /// A Python source.
    Python,
    /// A Go source.
    Go,
    /// A Swift source.
    Swift,
    /// A page, or a manifest kept as text.
    Text,
}

/// Every file at or under `path` that is the repository's own.
fn walk(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), ReadError> {
    if !path.is_dir() {
        files.push(path.to_path_buf());
        return Ok(());
    }
    let name = path.file_name().and_then(OsStr::to_str);
    let hidden = |name: &str| name.starts_with('.') && name != ".docs";
    if name.is_none_or(|name| hidden(name) || NOT_OURS.contains(&name)) {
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
        let dependencies = concat!(
            "[workspace.dependencies]\n",
            "a = { path = \"crates/a\", version = \"1.2.3\" }\n",
            "b = { features = [\"x,y\", '{', \"}\"], version = '1.2.4', path = \"b\" } # Why.\n",
            "c = { path = \"crates/c\" }\nserde = { version = \"1\" }\nd = { path = \"d\", version = 1 }\n",
            "[dependencies]\ne = { path = \"e\", version = \"1.2.5\", optional = true }\n",
            "[dev-dependencies]\nf = { path = \"f\", version = \"1.2.6\" }\n",
            "[build-dependencies]\ng = { path = \"g\", version = \"1.2.7\" }\n",
            "[target.'cfg(any(unix, feature = \"a.b\"))'.dev-dependencies]\nh = { path = \"h\", version = \"1.2.8\" }\n",
            "[target.wasm32-wasip2.dependencies]\ni = { path = \"i\", version = \"1.2.9\" }\n",
            "[a]\nj = { path = \"j\", version = \"9\" }\n",
            "[target.x.y]\nk = { path = \"k\", version = \"9\" }\n",
            "[dependencies.l]\npath = \"l\"\n",
            "[dependencies]\nm = { pathless = \"m\", version = \"9\" }\nn = { version = \"9\" , x = { path = \"n\" } }\n",
            "q = { path = \"q\", x = { a = \"b\" }, version = \"1.3.0\" }\n",
            "o = { path = \"o\" }, version = \"9\" }\np = { path = \"p\", version = \"9\"\n",
        );
        assert_eq!(
            in_manifest(dependencies),
            [
                (2, "workspace.dependencies", "1.2.3"),
                (3, "workspace.dependencies", "1.2.4"),
                (8, "dependencies", "1.2.5"),
                (10, "dev-dependencies", "1.2.6"),
                (12, "build-dependencies", "1.2.7"),
                (
                    14,
                    "target.'cfg(any(unix, feature = \"a.b\"))'.dev-dependencies",
                    "1.2.8"
                ),
                (16, "target.wasm32-wasip2.dependencies", "1.2.9"),
                (26, "dependencies", "1.3.0"),
            ]
        );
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
    fn a_version_is_found_on_its_line_however_its_object_is_written() {
        let built: BTreeSet<String> = ["a".to_owned()].into();
        let json = concat!(
            "{\n",
            "  \"description\": \"a \\\"{\\\" in \\\"require\\\"\",\n",
            "  \"extra\": { \"require\": { \"ext-a\": \"9\" } },\n",
            "  \"require\": { \"php\": \"^8.4\", \"ext-a\": \"1.2.3\" },\n",
            "  \"config\": { \"platform\": [1, {\"ext-a\": \"8\"}],\n",
            "    \"platform\": {\n",
            "      \"ext-\\u0061\": \"1.2.4\" } }\n",
            "}\n",
        );
        assert_eq!(
            of_extensions(json, &built),
            [(4, "1.2.3".to_owned()), (7, "1.2.4".to_owned())]
        );
        assert_eq!(
            key_lines("{\"a\": [{\"b\": 1}],\n\"a\": {\"b\": 2}}"),
            [
                (vec!["a".to_owned()], 1),
                (vec!["a".to_owned(), "[]".to_owned(), "b".to_owned()], 1),
                (vec!["a".to_owned()], 2),
                (vec!["a".to_owned(), "b".to_owned()], 2),
            ]
        );
    }

    #[test]
    fn a_composer_package_states_the_version_its_platform_says_an_extension_built_here_is() {
        let built: BTreeSet<String> = ["a".to_owned()].into();
        let json = "{\n  \"require\": {\n    \"ext-a\": \"1.2.3\"\n  },\n  \"config\": {\n    \"platform\": {\n      \"php\": \"8.4.1\",\n      \"ext-json\": \"1\",\n      \"ext-a\": \"1.2.4\"\n    }\n  }\n}\n";
        assert_eq!(
            of_extensions(json, &built),
            [(3, "1.2.3".to_owned()), (9, "1.2.4".to_owned())]
        );
        for nothing in [
            "{ \"config\": { \"platform\": { \"ext-b\": \"1\" } } }",
            "{ \"config\": { \"platform\": [] } }",
            "{ \"config\": { \"sort-packages\": true } }",
            "{ \"platform\": { \"ext-a\": \"1\" } }",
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
    fn a_pyproject_states_its_version_and_each_package_of_ours_it_pins() {
        let pyproject = "[build-system]\nrequires = [\"hatchling>=1.27,<2\"]\nversion = \"9\"\n\n[project]\nname = \"lunarlight-a\"\nversion = \"1.2.3\" # Why.\ndependencies = [\"lunarlight-native==1.2.3\", \"lunarlight-secret == 1.2.4\"]\n\n[dependency-groups]\ntest = [\"pytest==9.2.0\", \"lunarlight-b==1.2.5\"]\n";
        assert_eq!(
            in_pyproject(pyproject),
            [(7, "1.2.3"), (8, "1.2.3"), (8, "1.2.4"), (11, "1.2.5")]
        );
        for nothing in [
            "[tool.uv]\nversion = \"1\"\n",
            "[project]\nversion = 1\ndependencies = [\"lunarlight->=1\", \"lunarlight-==1\", \"lunarlight-a>=1\"]\n",
            "[project]\n# version = \"1\"\nx = \"lunarlight-a.b==1\"\n",
        ] {
            assert_eq!(in_pyproject(nothing), [], "{nothing}");
        }
    }

    #[test]
    fn a_python_module_states_the_version_its_top_binds() {
        let py = "VERSION: Final = \"0.4.0\"\nVERSION = '0.4.1'\n    VERSION = \"9\"\nVERSIONS = \"9\"\nVERSION == \"9\"\nVERSION: Final = 1\nrequire(\"a\", VERSION)\nVERSION: str\n";
        assert_eq!(in_python(py), [(1, "0.4.0"), (2, "0.4.1")]);
    }

    #[test]
    fn a_go_source_states_the_version_its_top_constant_holds() {
        let go = "package a\n\nconst Version = \"0.4.0\"\nconst Versions = \"9\"\n\tconst Version = \"9\"\nconst Version string = \"9\"\nconst Version = 1\nvar Version = \"9\"\n";
        assert_eq!(in_go(go), [(3, "0.4.0")]);
        assert_eq!(in_go("const Version=\"2\""), [(1, "2")]);
    }

    #[test]
    fn a_swift_source_states_the_version_its_top_public_constant_holds() {
        let swift = "import A\n\npublic let version = \"0.4.0\"\npublic let versions = \"9\"\n    public let version = \"9\"\npublic let version: String = \"9\"\npublic let version = 1\nlet version = \"9\"\npublic var version = \"9\"\n";
        assert_eq!(in_swift(swift), [(3, "0.4.0")]);
        assert_eq!(in_swift("public let version=\"2\""), [(1, "2")]);
    }

    #[test]
    fn a_text_states_each_version_it_asks_for_a_package_of_ours_at() {
        let text = concat!(
            "lunarlight-redact = \"1.2.3\"\n",
            "lunarlight-moth-tokio='1.2.4' # Why.\n",
            "implementation(\"io.nightworks.lunarlight:lunarlight-redact:1.2.5\")\n",
            "`io.nightworks.lunarlight:lunarlight-moth-x:1.2.6-rc.1`, as\n",
            ".package(url: \"https://a.example/lunarlight-swift\", from: \"1.2.7\")\n",
            "    .package(url: \"b/lunarlight-swift\", .upToNextMinor(from: \"1.2.8\"))\n",
            "io.nightworks.lunarlight:lunarlight-a:1.2.9\n",
        );
        assert_eq!(
            in_text(text),
            [
                (1, "1.2.3"),
                (2, "1.2.4"),
                (3, "1.2.5"),
                (4, "1.2.6-rc.1"),
                (5, "1.2.7"),
                (6, "1.2.8"),
                (7, "1.2.9"),
            ]
        );
        for nothing in [
            "lunarlight-redact = \"{{version}}\"",
            "lunarlight-redact = { version = \"1\" }",
            "lunarlight-redact = 1",
            "lunarlight- = \"1\"",
            "lunarlight-a.b = \"1\"",
            " lunarlight-a = \"1\"",
            "serde = \"1\"",
            "io.nightworks.lunarlight:lunarlight-<component>:1",
            "io.nightworks.lunarlight:lunarlight-redact",
            "io.nightworks.lunarlight:lunarlight-redact:<version>",
            "io.nightworks.lunarlight:lunarlight-redact:",
            "io.example:lunarlight-redact:1",
            ".package(url: \"b/lunarlight-swift\", exact: \"1\")",
            ".package(url: \"b/another-swift\", from: \"1\")",
            ".package(url: \"b/lunarlight-swift\", from: version)",
            "",
        ] {
            assert_eq!(in_text(nothing), [], "{nothing}");
        }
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
