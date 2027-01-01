//! The source files of a package: which there are, and which of them are
//! test code.
//!
//! A rule that looks at shipped code alone, or at test code alone, asks for
//! the files here, each read and parsed once. Nothing is kept from one rule
//! to the next: each rule is a test of its own, and a test runs in a
//! process of its own.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use proc_macro2::{TokenStream, TokenTree};

use super::read;
use super::tokens::{Attribute, declared_module, trees};
use crate::workspace::{Package, ReadError, entries};

/// A source file of a package, read and parsed.
pub(crate) struct Parsed {
    /// Where it is.
    pub(crate) path: PathBuf,
    /// Its tokens, or none when it is not Rust: [`super::findings`] names
    /// such a file, and every other rule has nothing to hold over it.
    pub(crate) tokens: Vec<TokenTree>,
    /// Whether the package ships it: it is a file of its `src/`, or beside
    /// a crate root, and is no test code. An item under `#[cfg(test)]` in
    /// a shipped file is the caller's to pass over.
    pub(crate) shipped: bool,
}

/// What a file marks as test code beyond its own items.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Marks {
    /// The modules it declares as `#[cfg(test)] mod name;`, whose own files
    /// are test code.
    pub(super) modules: Vec<String>,
    /// Whether it opens with `#![cfg(test)]`, so all of it is test code.
    pub(super) wholly: bool,
}

impl Marks {
    /// Reads the file's own level alone: a module declared within an inline
    /// one names a file elsewhere, and is judged as shipped code.
    pub(super) fn of(tokens: &[TokenTree]) -> Self {
        let mut marks = Self::default();
        for attribute in (0..tokens.len()).filter_map(|at| Attribute::at(tokens, at)) {
            if let Some((code, _)) = attribute.tested(tokens) {
                if attribute.inner {
                    marks.wholly = true;
                } else {
                    marks.modules.extend(declared_module(code));
                }
            }
        }
        marks
    }
}

/// The files and directories of a package that are test code, by what its
/// files mark.
///
/// A file is test code when a file beside it declares it as
/// `#[cfg(test)] mod name;`, or when it opens with `#![cfg(test)]`, and so
/// is every file in the directory of its child modules.
#[derive(Default)]
pub(super) struct TestCode {
    files: Vec<PathBuf>,
    directories: Vec<PathBuf>,
}

impl TestCode {
    /// Takes in what the file at `path` marks: whether it is test code
    /// `wholly`, and the test `modules` it declares.
    pub(super) fn add(&mut self, path: &Path, wholly: bool, modules: &[String]) {
        let children = module_directory(path);
        for name in modules {
            self.files.push(children.join(format!("{name}.rs")));
            self.directories.push(children.join(name));
        }
        if wholly {
            self.files.push(path.to_path_buf());
            self.directories.push(children);
        }
    }

    /// Whether the file at `path` is test code.
    pub(super) fn holds(&self, path: &Path) -> bool {
        self.files.iter().any(|file| file == path)
            || self
                .directories
                .iter()
                .any(|directory| path.starts_with(directory))
    }
}

/// The directory the modules a file declares are looked for in.
fn module_directory(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or(Path::new(""));
    match file.file_stem().and_then(OsStr::to_str) {
        Some("lib" | "main" | "mod") | None => parent.to_path_buf(),
        Some(stem) => parent.join(stem),
    }
}

/// Every source file of a package, sorted: all of its `src/`, and for each
/// crate root the directory the root is in. A root that lies directly in
/// the package's directory is read alone, because its tests and its build
/// script lie there too. A root within `src/` reads files `src/` holds,
/// and each is kept once.
pub(super) fn sources(package: &Package) -> Result<Vec<PathBuf>, ReadError> {
    let src = package.directory.join("src");
    let mut paths = Vec::new();
    collect(&src, &mut paths)?;
    for root in &package.roots {
        match root.parent() {
            Some(beside) if beside != package.directory => collect(beside, &mut paths)?,
            _ => paths.push(root.clone()),
        }
    }
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// The files at `paths`, those of them among `sources` told apart from
/// test code.
fn parsed(paths: Vec<PathBuf>, sources: &[PathBuf]) -> Result<Vec<Parsed>, ReadError> {
    let mut files = Vec::new();
    let mut tests = TestCode::default();
    for path in paths {
        let tokens = read(&path)?
            .parse::<TokenStream>()
            .map(trees)
            .unwrap_or_default();
        let shipped = sources.contains(&path);
        if shipped {
            let marks = Marks::of(&tokens);
            tests.add(&path, marks.wholly, &marks.modules);
        }
        files.push(Parsed {
            path,
            tokens,
            shipped,
        });
    }
    for file in &mut files {
        file.shipped = file.shipped && !tests.holds(&file.path);
    }
    Ok(files)
}

/// The source files of a package that are not test code, as
/// [`super::judge`] tells the two apart.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub(crate) fn shipped(package: &Package) -> Result<Vec<Parsed>, ReadError> {
    let sources = sources(package)?;
    let mut files = parsed(sources.clone(), &sources)?;
    files.retain(|file| file.shipped);
    Ok(files)
}

/// Every `.rs` file of a package, sorted: what lies under its directory,
/// its tests, examples and benches among them, and a crate root outside it.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub(crate) fn all(package: &Package) -> Result<Vec<Parsed>, ReadError> {
    let mut paths = Vec::new();
    below(&package.directory, &mut paths)?;
    paths.extend(
        package
            .roots
            .iter()
            .filter(|root| !root.starts_with(&package.directory))
            .cloned(),
    );
    paths.sort();
    paths.dedup();
    parsed(paths, &sources(package)?)
}

/// Every `.rs` file under `directory`, which may not exist.
pub(crate) fn collect(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), ReadError> {
    if !directory.is_dir() {
        return Ok(());
    }
    for path in entries(directory)? {
        if path.is_dir() {
            collect(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

/// Every `.rs` file under `directory`, but in a `target/`, and in a
/// directory with a manifest of its own, which is a package to itself.
///
/// So is a project `moth new` writes, which a host's tests build from
/// `tests/starter/`: its manifest is kept there as `Cargo.toml.txt`, so
/// that cargo packs it with the host's crate. Its application is the same
/// file in the project of every host, as `moth new` writes it, and
/// `lunarlight-moth-cli`'s tests hold each copy to the one template, so no
/// copy drifts from another.
fn below(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), ReadError> {
    for path in entries(directory)? {
        if path.is_dir() {
            let apart = path.file_name().is_some_and(|name| name == "target")
                || path.join("Cargo.toml").is_file()
                || path.join("Cargo.toml.txt").is_file();
            if !apart {
                below(&path, files)?;
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
