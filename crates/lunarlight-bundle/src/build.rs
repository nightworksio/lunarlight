//! The steps of a build, one after another.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::assemble::{Assembled, Parts, assemble};
use crate::failed::{Failed, Step};
use crate::options::Options;
use crate::output;
use crate::pins::Pins;
use crate::programs::{Programs, run};

/// The target of a crate for the browser.
const TARGET: &str = "wasm32-unknown-unknown";

/// How cargo builds a module that is downloaded: small, and as one.
///
/// Nothing is stripped: wasm-bindgen reads the features the module uses from
/// a section that stripping takes away, and leaves out the names itself.
const PROFILE: [(&str, &str); 5] = [
    ("CARGO_PROFILE_RELEASE_OPT_LEVEL", "z"),
    ("CARGO_PROFILE_RELEASE_LTO", "true"),
    ("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1"),
    ("CARGO_PROFILE_RELEASE_DEBUG", "false"),
    ("CARGO_PROFILE_RELEASE_STRIP", "false"),
];

/// How wasm-opt shrinks a module: the passes that make the packed one
/// smallest, as `-Oz` leaves what packs worse, and the features rustc builds
/// for the target with, so that it reaches for none a browser may lack.
const SHRINKING: [&str; 9] = [
    "-O1",
    "--duplicate-function-elimination",
    "--remove-unused-module-elements",
    "--enable-bulk-memory",
    "--enable-multivalue",
    "--enable-mutable-globals",
    "--enable-nontrapping-float-to-int",
    "--enable-reference-types",
    "--enable-sign-ext",
];

/// Builds the app `options` ask for with `programs`, and writes its files,
/// where `cargo_home` is the directory cargo keeps what it fetched in.
///
/// # Errors
///
/// [`Failed`], by the step that did. Nothing is written but by the last
/// step, below the directory asked for.
pub fn build(
    options: &Options,
    programs: &Programs,
    cargo_home: &Path,
) -> Result<Assembled, Failed> {
    let handed = Handed::read(options)?;
    let pins = match &options.pins {
        Some(file) => Pins::read(&text(Step::Options, file)?)?,
        None => Pins::own()?,
    };
    let bind = programs.tool("wasm-bindgen", &pins.wasm_bindgen)?;
    let shrink = programs.tool("wasm-opt", &pins.wasm_opt)?;

    let compiled = compile(options, programs, cargo_home)?;
    let work = compiled.with_extension("bundle");
    let bound = bound(options, &bind, &compiled, &work)?;
    let module = shrunk(&shrink, &bound, &work)?;
    let parts = Parts {
        name: options.name.clone(),
        under: options.under.clone(),
        module,
        glue: text(Step::Bind, &work.join(format!("{}.js", options.name)))?,
        snippets: snippets(&work)?,
        page: handed.page,
        hashed: handed.hashed,
        named: handed.named,
    };
    let made = assemble(&parts)?;
    held_to(options.budget, &made)?;
    output::write(&options.out, &made)?;
    Ok(made)
}

/// The files the options name, read before anything is built: a name that is
/// wrong is told at once, and not after the crate compiled.
struct Handed {
    page: String,
    hashed: BTreeMap<String, Vec<u8>>,
    named: BTreeMap<String, Vec<u8>>,
}

impl Handed {
    fn read(options: &Options) -> Result<Self, Failed> {
        let all = |files: &BTreeMap<String, PathBuf>| {
            let files = files.iter();
            files
                .map(|(path, file)| Ok((path.clone(), bytes(Step::Options, file)?)))
                .collect::<Result<BTreeMap<_, _>, Failed>>()
        };
        Ok(Self {
            page: text(Step::Options, &options.page)?,
            hashed: all(&options.assets)?,
            named: all(&options.files)?,
        })
    }
}

/// What `file` holds.
fn bytes(step: Step, file: &Path) -> Result<Vec<u8>, Failed> {
    std::fs::read(file).map_err(|error| unread(step, file, &error))
}

/// That `path` cannot be read at `step`, for `error`.
fn unread(step: Step, path: &Path, error: &std::io::Error) -> Failed {
    Failed::at(
        step,
        format!("`{}` cannot be read: {error}", path.display()),
    )
}

/// What `file` holds, a text.
fn text(step: Step, file: &Path) -> Result<String, Failed> {
    String::from_utf8(bytes(step, file)?)
        .map_err(|_| Failed::at(step, format!("`{}` is no text in UTF-8", file.display())))
}

/// A line of what cargo says of what it builds.
#[derive(Deserialize)]
struct Said {
    reason: String,
    #[serde(default)]
    target: Option<Target>,
    #[serde(default)]
    filenames: Vec<PathBuf>,
}

/// A target of a crate: its library, or one of its binaries.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Target {
    name: String,
    #[serde(default)]
    kind: Vec<String>,
}

impl Target {
    /// Whether cargo says it is of `kind`.
    fn is(&self, kind: &str) -> bool {
        self.kind.iter().any(|it| it == kind)
    }

    /// Whether it is a library that is built for other crates alone.
    fn is_library(&self) -> bool {
        let kinds = ["lib", "rlib", "dylib", "staticlib", "proc-macro"];
        kinds.iter().any(|kind| self.is(kind))
    }
}

/// What cargo says of a workspace.
#[derive(Deserialize)]
struct Workspace {
    packages: Vec<Package>,
}

/// A crate of a workspace.
#[derive(Deserialize)]
struct Package {
    name: String,
    targets: Vec<Target>,
}

/// The target `options` ask for, of the workspace of which cargo `said` what
/// is in it; or in plain words why there is none, which cargo tells only as
/// it builds, and of a library that makes no module not at all.
fn asked_for(said: &str, options: &Options) -> Result<Target, String> {
    let workspace: Workspace = serde_json::from_str(said)
        .map_err(|error| format!("what cargo says of the workspace is not read: {error}"))?;
    let package = &options.package;
    let mut packages = workspace.packages.into_iter();
    let targets = packages
        .find(|it| it.name == *package)
        .ok_or_else(|| format!("the workspace has no crate `{package}`"))?
        .targets;
    let found = targets.iter().find(|target| match &options.binary {
        Some(name) => target.is("bin") && target.name == *name,
        None => target.is("cdylib"),
    });
    if let Some(found) = found {
        return Ok(found.clone());
    }
    let why = match &options.binary {
        Some(name) => format!("`{package}` has no binary `{name}`"),
        None if targets.iter().any(Target::is_library) => {
            format!("the library of `{package}` is no `cdylib`")
        }
        None => format!("`{package}` has no library"),
    };
    let binaries = targets.iter().filter(|target| target.is("bin"));
    let binaries: Vec<String> = binaries.map(|it| format!("`{}`", it.name)).collect();
    Err(if binaries.is_empty() {
        why
    } else {
        format!(
            "{why}, and --bin names a binary of it: {}",
            binaries.join(", ")
        )
    })
}

/// The module cargo compiles the crate to.
///
/// A path that a panic names is written from a neutral root, so the module
/// names neither the machine nor whoever built it, and is the same wherever
/// it is built.
fn compile(options: &Options, programs: &Programs, cargo_home: &Path) -> Result<PathBuf, Failed> {
    let failed = |why: String| Failed::at(Step::Compile, why);
    let directory = options.directory.canonicalize().map_err(|error| {
        failed(format!(
            "`{}` is no directory: {error}",
            options.directory.display()
        ))
    })?;
    let cargo = programs.find(Step::Compile, "cargo")?;
    let asked = ["metadata", "--no-deps", "--locked", "--format-version", "1"];
    let said = run(
        Step::Compile,
        &cargo,
        &asked.map(OsStr::new),
        &directory,
        &[],
    )?;
    let target = asked_for(&said, options).map_err(failed)?;
    let rustc = programs.find(Step::Compile, "rustc")?;
    let asked = [OsStr::new("--print"), OsStr::new("sysroot")];
    let sysroot = run(Step::Compile, &rustc, &asked, &directory, &[])?;
    let mut flags = OsString::new();
    for (from, to) in [
        (cargo_home.as_os_str(), "=/cargo"),
        (OsStr::new(sysroot.trim_end()), "=/rust"),
        (directory.as_os_str(), "=/app"),
    ] {
        if !flags.is_empty() {
            flags.push("\u{1f}");
        }
        flags.push("--remap-path-prefix=");
        flags.push(from);
        flags.push(to);
    }
    let mut variables: Vec<(&str, OsString)> =
        PROFILE.map(|(name, value)| (name, value.into())).to_vec();
    variables.push(("CARGO_ENCODED_RUSTFLAGS", flags));

    let mut arguments = vec![
        "build",
        "--locked",
        "--release",
        "--target",
        TARGET,
        "--package",
        &options.package,
        "--message-format",
        "json-render-diagnostics",
    ];
    match &options.binary {
        Some(name) => arguments.extend(["--bin", name]),
        None => arguments.push("--lib"),
    }
    if !options.features.is_empty() {
        arguments.extend(["--features", &options.features]);
    }
    let arguments: Vec<&OsStr> = arguments.iter().map(OsStr::new).collect();
    let said = run(Step::Compile, &cargo, &arguments, &directory, &variables)?;
    module(&said, &target)
        .ok_or_else(|| failed(format!("cargo built no module of `{}`", options.package)))
}

/// The module of `target` among what cargo `said` it built. A binary and the
/// library it uses may have one name, and each a module of its own.
fn module(said: &str, target: &Target) -> Option<PathBuf> {
    let lines = said
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok());
    let built = lines.filter(|said: &Said| {
        said.reason == "compiler-artifact" && said.target.as_ref() == Some(target)
    });
    built
        .flat_map(|said| said.filenames)
        .find(|file| file.extension() == Some(OsStr::new("wasm")))
}

/// The module `bind` writes of `compiled` into `work`, a directory of this
/// command's own beside it, with its glue.
fn bound(options: &Options, bind: &Path, compiled: &Path, work: &Path) -> Result<PathBuf, Failed> {
    let failed = |error: std::io::Error| {
        Failed::at(
            Step::Bind,
            format!("`{}` cannot be made: {error}", work.display()),
        )
    };
    if work.is_dir() {
        std::fs::remove_dir_all(work).map_err(failed)?;
    }
    std::fs::create_dir_all(work).map_err(failed)?;
    let arguments = [
        OsStr::new("--target"),
        OsStr::new("web"),
        OsStr::new("--no-typescript"),
        OsStr::new("--remove-name-section"),
        OsStr::new("--remove-producers-section"),
        OsStr::new("--out-dir"),
        work.as_os_str(),
        OsStr::new("--out-name"),
        OsStr::new(&options.name),
        compiled.as_os_str(),
    ];
    run(Step::Bind, bind, &arguments, work, &[])?;
    Ok(work.join(format!("{}_bg.wasm", options.name)))
}

/// The module `bound`, shrunk by `shrink`.
fn shrunk(shrink: &Path, bound: &Path, work: &Path) -> Result<Vec<u8>, Failed> {
    let file = work.join("shrunk.wasm");
    let mut arguments: Vec<&OsStr> = SHRINKING.iter().map(OsStr::new).collect();
    arguments.extend([bound.as_os_str(), OsStr::new("-o"), file.as_os_str()]);
    run(Step::Shrink, shrink, &arguments, work, &[])?;
    bytes(Step::Shrink, &file)
}

/// Each snippet wasm-bindgen wrote into `work`, by the path the glue imports
/// it by: `snippets/<crate>/<file>`.
fn snippets(work: &Path) -> Result<BTreeMap<String, Vec<u8>>, Failed> {
    let mut snippets = BTreeMap::new();
    let mut open = vec![(work.join("snippets"), "snippets".to_owned())];
    // Each directory is read once, and none of wasm-bindgen's leads back.
    while let Some((directory, path)) = open.pop() {
        if !directory.is_dir() {
            continue;
        }
        let failed = |error: std::io::Error| unread(Step::Bind, &directory, &error);
        for entry in std::fs::read_dir(&directory).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let path = format!("{path}/{}", entry.file_name().to_string_lossy());
            if entry.file_type().map_err(failed)?.is_dir() {
                open.push((entry.path(), path));
            } else {
                snippets.insert(path, bytes(Step::Bind, &entry.path())?);
            }
        }
    }
    Ok(snippets)
}

/// Holds what a visitor downloads of the module of `made` to `budget`.
fn held_to(budget: Option<usize>, made: &Assembled) -> Result<(), Failed> {
    let downloaded = made.downloaded();
    match budget {
        Some(most) if downloaded > most => {
            let over = downloaded.saturating_sub(most);
            let why = format!(
                "a visitor downloads {downloaded} bytes of the module, {over} more than the {most} it may take"
            );
            Err(Failed::at(Step::Budget, why))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(name: &str, kinds: &[&str]) -> Target {
        Target {
            name: name.to_owned(),
            kind: kinds.iter().map(|kind| (*kind).to_owned()).collect(),
        }
    }

    #[test]
    fn the_module_is_the_one_of_the_target_asked_for() {
        let said = concat!(
            "not JSON\n",
            r#"{"reason":"compiler-artifact","target":{"name":"other","kind":["cdylib"]},"filenames":["/t/other.wasm"]}"#,
            "\n",
            r#"{"reason":"build-script-executed","package_id":"x"}"#,
            "\n",
            r#"{"reason":"compiler-message","target":{"name":"notes","kind":["cdylib"]},"filenames":["/t/no.wasm"]}"#,
            "\n",
            r#"{"reason":"compiler-artifact","target":{"name":"notes","kind":["cdylib"]},"filenames":["/t/libnotes.rlib","/t/deps/notes.wasm"]}"#,
            "\n",
            r#"{"reason":"compiler-artifact","target":{"name":"notes","kind":["bin"]},"filenames":["/t/notes.wasm"]}"#,
            "\n",
            r#"{"reason":"build-finished","success":true}"#,
        );
        let of = |name: &str, kind: &str| module(said, &target(name, &[kind]));
        assert_eq!(of("notes", "cdylib"), Some("/t/deps/notes.wasm".into()));
        assert_eq!(of("notes", "bin"), Some("/t/notes.wasm".into()));
        assert_eq!(of("none", "bin"), None);
    }

    #[test]
    fn a_target_the_crate_has_not_is_refused_in_plain_words() {
        let said = r#"{"packages": [
            {"name": "other", "targets": [{"name": "page", "kind": ["bin"]}]},
            {"name": "both", "targets": [
                {"name": "both", "kind": ["cdylib", "rlib"]},
                {"name": "both", "kind": ["bin"]},
                {"name": "more", "kind": ["bin"]}
            ]},
            {"name": "library", "targets": [
                {"name": "library", "kind": ["lib"]},
                {"name": "build-script-build", "kind": ["custom-build"]}
            ]},
            {"name": "binary", "targets": [{"name": "page", "kind": ["bin"]}]},
            {"name": "beside", "targets": [
                {"name": "beside", "kind": ["rlib"]},
                {"name": "page", "kind": ["bin"]}
            ]}
        ]}"#;
        let asked = |package: &str, binary: Option<&str>| {
            let options = Options {
                package: package.to_owned(),
                binary: binary.map(str::to_owned),
                ..Options::default()
            };
            asked_for(said, &options)
        };
        assert_eq!(asked("both", None), Ok(target("both", &["cdylib", "rlib"])));
        assert_eq!(asked("both", Some("both")), Ok(target("both", &["bin"])));
        assert_eq!(asked("both", Some("more")), Ok(target("more", &["bin"])));
        for (package, binary, why) in [
            ("none", None, "the workspace has no crate `none`"),
            ("library", None, "the library of `library` is no `cdylib`"),
            (
                "library",
                Some("library"),
                "`library` has no binary `library`",
            ),
            (
                "binary",
                None,
                "`binary` has no library, and --bin names a binary of it: `page`",
            ),
            (
                "beside",
                None,
                "the library of `beside` is no `cdylib`, and --bin names a binary of it: `page`",
            ),
            (
                "both",
                Some("page"),
                "`both` has no binary `page`, and --bin names a binary of it: `both`, `more`",
            ),
        ] {
            assert_eq!(asked(package, binary), Err(why.to_owned()));
        }
        let unread = asked_for("{}", &Options::default()).unwrap_err();
        let begins = "what cargo says of the workspace is not read: ";
        assert!(unread.starts_with(begins), "{unread}");
    }

    #[test]
    fn each_kind_of_a_library_for_other_crates_is_one() {
        for kind in ["lib", "rlib", "dylib", "staticlib", "proc-macro"] {
            assert!(target("a", &[kind]).is_library(), "{kind}");
        }
        for kind in ["bin", "example", "test", "bench", "custom-build"] {
            assert!(!target("a", &[kind]).is_library(), "{kind}");
        }
    }

    #[test]
    fn a_budget_is_passed_by_a_byte_and_met_by_none() {
        let made = assemble(&Parts {
            name: "a".to_owned(),
            module: b"\0asm\x01\0\0\0".to_vec(),
            glue: "'a_bg.wasm'".to_owned(),
            page: "<script src=\"/a.js\"></script>".to_owned(),
            ..Parts::default()
        });
        let made = made.unwrap();
        assert_eq!(held_to(None, &made), Ok(()));
        assert_eq!(held_to(Some(8), &made), Ok(()));
        let failed = held_to(Some(7), &made).unwrap_err();
        assert_eq!(failed.step(), Step::Budget);
        assert_eq!(
            failed.why(),
            "a visitor downloads 8 bytes of the module, 1 more than the 7 it may take"
        );
    }
}
