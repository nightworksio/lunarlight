//! The command's arguments.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::assemble::is_below;
use crate::failed::{Failed, Step};

/// What the command says of itself.
pub(crate) const USAGE: &str = "\
Makes a crate for the browser into the files that are served.

usage: lunarlight-bundle --package <crate> --page <file> --out <directory> [options]

  --package <crate>       the crate, over wasm-bindgen: a library that is a
                          cdylib, or a binary
  --page <file>           the page, which loads the app's script `/<name>.js`
  --out <directory>       where the files and their list are written
  --bin <name>            the binary of the crate that is the app (its library)
  --name <name>           what the app is called (the crate's name)
  --under <path>          the directory the app's scripts and its module are
                          served from, such as /assets/ (beside the page)
  --asset [<path>=]<file> a file named by its hash, which the page, a
                          stylesheet or a script names by its path; may be
                          repeated
  --file [<path>=]<file>  a file that keeps its name; may be repeated
  --features <list>       the crate's features, as cargo takes them
  --budget <bytes>        the most a visitor may download of the module
  --directory <directory> the workspace the crate is in (this one)
  --pins <file>           other pins of wasm-bindgen and wasm-opt, as JSON
  --tools <directory>     where a tool that is downloaded is kept
  --only-downloaded       take each tool only as downloaded and held to its
                          pin's SHA-256, never one on the PATH
";

/// What a build is asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Options {
    /// The crate.
    pub package: String,
    /// The binary of the crate that is the app: its library where none is
    /// said.
    pub binary: Option<String>,
    /// The file of the page.
    pub page: PathBuf,
    /// Where the files are written.
    pub out: PathBuf,
    /// What the app is called: its crate's name where it is empty.
    pub name: String,
    /// The directory the app's scripts and its module are served from, with
    /// no `/` around it: beside the page where it is empty.
    pub under: String,
    /// The file of each path that is named by its hash.
    pub assets: BTreeMap<String, PathBuf>,
    /// The file of each path that keeps its name.
    pub files: BTreeMap<String, PathBuf>,
    /// The crate's features, as cargo takes them; its default ones where it
    /// is empty.
    pub features: String,
    /// The most bytes a visitor may download of the module.
    pub budget: Option<usize>,
    /// The workspace the crate is in.
    pub directory: PathBuf,
    /// The file of other pins.
    pub pins: Option<PathBuf>,
    /// Where a tool that is downloaded is kept.
    pub tools: Option<PathBuf>,
    /// Whether each tool is taken only as downloaded and held to its pin's
    /// SHA-256, and never from the PATH, where it is taken on what it says
    /// its version is.
    pub only_downloaded: bool,
}

impl Options {
    /// The options `arguments` say, or nothing where they ask for help.
    ///
    /// # Errors
    ///
    /// [`Step::Options`] where one is none, lacks its value, is said twice
    /// where it may be once, or is needed and not there.
    pub fn read(arguments: &[String]) -> Result<Option<Self>, Failed> {
        let failed = |why: String| Failed::at(Step::Options, why);
        let mut options = Self {
            directory: PathBuf::from("."),
            ..Self::default()
        };
        let mut said: Vec<&str> = Vec::new();
        let mut arguments = arguments.iter();
        while let Some(name) = arguments.next() {
            let name = name.as_str();
            if matches!(name, "--help" | "-h") {
                return Ok(None);
            }
            if name == "--only-downloaded" {
                if options.only_downloaded {
                    return Err(failed(format!("`{name}` is said twice")));
                }
                options.only_downloaded = true;
                continue;
            }
            let value = arguments.next();
            let value = value.ok_or_else(|| failed(format!("`{name}` lacks its value")))?;
            if said.contains(&name) && !matches!(name, "--asset" | "--file") {
                return Err(failed(format!("`{name}` is said twice")));
            }
            said.push(name);
            match name {
                "--package" => options.package.clone_from(value),
                "--page" => options.page = value.into(),
                "--out" => options.out = value.into(),
                "--bin" => options.binary = Some(value.clone()),
                "--name" => options.name.clone_from(value),
                "--under" => value.trim_matches('/').clone_into(&mut options.under),
                "--features" => options.features.clone_from(value),
                "--directory" => options.directory = value.into(),
                "--pins" => options.pins = Some(value.into()),
                "--tools" => options.tools = Some(value.into()),
                "--budget" => {
                    let bytes = value.parse();
                    let bytes =
                        bytes.map_err(|_| failed(format!("`{value}` is no number of bytes")))?;
                    options.budget = Some(bytes);
                }
                "--asset" | "--file" => {
                    let (path, file) = placed(value);
                    let files = if name == "--asset" {
                        &mut options.assets
                    } else {
                        &mut options.files
                    };
                    if files.insert(path.clone(), file).is_some() {
                        return Err(failed(format!("`{path}` is said twice")));
                    }
                }
                other => return Err(failed(format!("`{other}` is no option"))),
            }
        }
        for needed in ["--package", "--page", "--out"] {
            if !said.contains(&needed) {
                return Err(failed(format!("`{needed}` is not said")));
            }
        }
        if options.name.is_empty() {
            options.name = options.package.replace('-', "_");
        }
        // Files are written by it before the app is checked.
        if options.name.contains('/') || !is_below(&options.name) {
            let why = format!(
                "`{}` is no name of an app: say one with --name",
                options.name
            );
            return Err(failed(why));
        }
        if !options.under.is_empty() && !is_below(&options.under) {
            let why = format!("`{}` is no path of a directory of an app", options.under);
            return Err(failed(why));
        }
        Ok(Some(options))
    }
}

/// The path from the root and the file `value` names: `<path>=<file>`, or a
/// file alone, whose path is its name.
fn placed(value: &str) -> (String, PathBuf) {
    let (path, file) = value.split_once('=').unwrap_or_else(|| {
        let name = value.rsplit_once(['/', '\\']);
        (name.map_or(value, |(_, name)| name), value)
    });
    (format!("/{}", path.trim_start_matches('/')), file.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(arguments: &[&str]) -> Result<Option<Options>, String> {
        let arguments: Vec<String> = arguments.iter().map(|it| (*it).to_owned()).collect();
        Options::read(&arguments).map_err(|failed| {
            assert_eq!(failed.step(), Step::Options);
            failed.why().to_owned()
        })
    }

    const LEAST: [&str; 6] = [
        "--package",
        "notes-page",
        "--page",
        "a.html",
        "--out",
        "dist",
    ];

    fn beside(more: &[&str]) -> Result<Option<Options>, String> {
        read(&[&LEAST, more].concat())
    }

    #[test]
    fn what_is_needed_is_enough_and_an_app_has_its_crate_s_name() {
        let options = read(&LEAST).unwrap().unwrap();
        let expected = Options {
            package: "notes-page".to_owned(),
            page: "a.html".into(),
            out: "dist".into(),
            name: "notes_page".to_owned(),
            directory: ".".into(),
            ..Options::default()
        };
        assert_eq!(options, expected);
        for needed in ["--package", "--page", "--out"] {
            let at = LEAST.iter().position(|it| *it == needed).unwrap();
            let mut without = LEAST.to_vec();
            without.drain(at..=at + 1);
            assert_eq!(read(&without), Err(format!("`{needed}` is not said")));
        }
    }

    #[test]
    fn each_option_is_read() {
        let options = beside(&[
            "--name",
            "notes",
            "--bin",
            "page",
            "--under",
            "/static/app/",
            "--asset",
            "web/style.css",
            "--asset",
            "/img/a.png=web/b.png",
            "--file",
            "robots.txt=web/r.txt",
            "--features",
            "a,b",
            "--budget",
            "300",
            "--directory",
            "ws",
            "--pins",
            "p.json",
            "--tools",
            "t",
            "--only-downloaded",
        ]);
        let options = options.unwrap().unwrap();
        assert_eq!(
            (options.name.as_str(), options.features.as_str()),
            ("notes", "a,b")
        );
        assert_eq!(options.under, "static/app");
        assert_eq!(options.binary.as_deref(), Some("page"));
        let files = |files: &BTreeMap<String, PathBuf>| {
            let files = files.iter();
            files
                .map(|(path, file)| format!("{path}={}", file.display()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            files(&options.assets),
            ["/img/a.png=web/b.png", "/style.css=web/style.css"]
        );
        assert_eq!(files(&options.files), ["/robots.txt=web/r.txt"]);
        assert_eq!(
            (options.budget, options.directory),
            (Some(300), "ws".into())
        );
        assert_eq!(
            (options.pins, options.tools),
            (Some("p.json".into()), Some("t".into()))
        );
        assert!(options.only_downloaded);
    }

    #[test]
    fn an_argument_that_is_wrong_is_named() {
        for (more, why) in [
            (&["--name"][..], "`--name` lacks its value"),
            (&["--out", "b"][..], "`--out` is said twice"),
            (&["--budget", "1k"][..], "`1k` is no number of bytes"),
            (&["--file", "a", "--file", "b/a"][..], "`/a` is said twice"),
            (&["--colour", "a"][..], "`--colour` is no option"),
            (
                &["--only-downloaded", "--only-downloaded"][..],
                "`--only-downloaded` is said twice",
            ),
        ] {
            assert_eq!(beside(more), Err(why.to_owned()));
        }
        for name in ["../notes", "a/b", "/notes", ".notes", "a b"] {
            let why = format!("`{name}` is no name of an app: say one with --name");
            assert_eq!(beside(&["--name", name]), Err(why));
        }
        for under in ["a//b", "../a", ".a", "a b"] {
            let why = format!("`{under}` is no path of a directory of an app");
            assert_eq!(beside(&["--under", under]), Err(why));
        }
        let root = beside(&["--under", "/"]).unwrap().unwrap();
        assert_eq!(root.under, "");
        for help in ["--help", "-h"] {
            assert_eq!(beside(&[help]), Ok(None));
            assert_eq!(read(&[help]), Ok(None));
        }
        assert!(USAGE.contains("--budget"));
        assert!(USAGE.contains("--only-downloaded"));
    }
}
