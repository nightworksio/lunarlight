//! A `Cargo.toml` as the rules read it: through the kit's own TOML reader,
//! so a table, a key or a string is found however its author wrote it.

use lunarlight_toml::{Limits, Toml, Value};

/// The tables of a manifest that declare dependencies. Each may also be
/// written under `[target.<cfg>.…]`.
const TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// A manifest that was read.
pub(crate) struct Manifest {
    file: Toml,
}

impl Manifest {
    /// Reads the text of a manifest. `None` when it is not TOML: cargo
    /// refuses such a manifest before a rule is asked anything of it, so
    /// each rule takes it for one that says nothing.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let file = Toml::read(text, Limits::new()).ok()?;
        Some(Self { file })
    }

    /// Whether the manifest has the table at `path`, or one below it.
    pub(crate) fn has(&self, path: &[&str]) -> bool {
        self.file.keys(path).is_some()
    }

    /// Whether what is at `path` is `true`.
    pub(crate) fn sets(&self, path: &[&str]) -> bool {
        matches!(self.file.get(path), Some(Value::Bool(true)))
    }

    /// The text at `path`, with its line, where a text is there.
    pub(crate) fn text(&self, path: &[&str]) -> Option<(usize, String)> {
        match self.file.get(path)? {
            Value::Text(text) => Some((self.line(path), text)),
            _ => None,
        }
    }

    /// The line `path` is first written on, counted from one.
    pub(crate) fn line(&self, path: &[&str]) -> usize {
        self.file
            .span(path)
            .and_then(|span| self.file.text().get(..span.start))
            .map_or(1, |before| before.matches('\n').count() + 1)
    }

    /// The path of every dependency the package declares: in one of
    /// [`TABLES`], or in one of them under `[target.<cfg>]`. What
    /// `[workspace.dependencies]` declares is the workspace's, and what
    /// `[package.metadata]` holds is whatever its tool makes of it.
    pub(crate) fn dependencies(&self) -> Vec<Vec<String>> {
        let targets = self.below(&["target".to_owned()]);
        [Vec::new()]
            .iter()
            .chain(&targets)
            .flat_map(|of| {
                TABLES.map(|table| {
                    let path: Vec<String> = of.iter().cloned().chain([table.to_owned()]).collect();
                    self.below(&path)
                })
            })
            .flatten()
            .collect()
    }

    /// The path of everything directly in the table at `path`, or nothing
    /// where there is no table.
    pub(crate) fn below(&self, path: &[String]) -> Vec<Vec<String>> {
        self.file
            .keys(path)
            .unwrap_or_default()
            .into_iter()
            .map(|key| path.iter().cloned().chain([key]).collect())
            .collect()
    }
}

/// The path of `key` in the table at `path`.
pub(crate) fn within<'a>(path: &'a [String], key: &'a str) -> Vec<&'a str> {
    path.iter().map(String::as_str).chain([key]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Manifest {
        Manifest::read(text).expect("the fixture is TOML")
    }

    #[test]
    fn what_is_no_toml_is_no_manifest() {
        assert!(Manifest::read("[package\n").is_none());
    }

    #[test]
    fn a_table_is_found_however_it_is_written() {
        for text in [
            "[workspace]\n",
            "[workspace] # why\n",
            "[ workspace ]\n",
            "workspace = {}\n",
            "workspace.members = []\n",
            "[workspace.package]\n",
        ] {
            assert!(read(text).has(&["workspace"]), "{text}");
        }
        assert!(!read("workspace = 1\n").has(&["workspace"]));
    }

    #[test]
    fn a_value_is_read_with_the_line_it_is_on() {
        let manifest = read("# why\n[package]\nname = \"a\"\nversion.workspace = true\nx = 1\n");
        assert_eq!(
            manifest.text(&["package", "name"]),
            Some((3, "a".to_owned()))
        );
        assert_eq!(manifest.text(&["package", "x"]), None);
        assert_eq!(manifest.text(&["package", "gone"]), None);
        assert!(manifest.sets(&["package", "version", "workspace"]));
        assert!(!manifest.sets(&["package", "name"]));
        assert_eq!(manifest.line(&["package"]), 2);
        assert_eq!(manifest.line(&["gone"]), 1);
    }

    #[test]
    fn a_dependency_is_read_from_the_package_s_own_tables_alone() {
        let manifest = read(
            "dependencies.a = \"1\"\n\
             [dev-dependencies]\n\"b\" = \"1\"\n\
             [build-dependencies.c]\nversion = \"1\"\n\
             [target.'cfg(unix)'.dependencies]\nd = \"1\"\n\
             [target.dependencies]\ne = \"1\"\n\
             [workspace.dependencies]\nf = \"1\"\n\
             [package.metadata.dependencies]\ng = \"1\"\n",
        );
        let named: Vec<String> = manifest
            .dependencies()
            .iter()
            .map(|path| path.join("/"))
            .collect();
        assert_eq!(
            named,
            [
                "dependencies/a",
                "dev-dependencies/b",
                "build-dependencies/c",
                "target/cfg(unix)/dependencies/d",
            ]
        );
        assert_eq!(within(&["a".to_owned()], "b"), ["a", "b"]);
    }
}
