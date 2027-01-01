//! `moth new`: a small, complete project, written into a directory of its
//! own.

use std::ffi::OsString;
use std::fmt;

use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgMatches, Command};
use lunarlight_files::{Below, Files, FilesError, Kept, Names};
use lunarlight_redact::Redactor;

use crate::cli::{failure, told};
use crate::outcome::Outcome;

/// The most bytes a project's name holds: the longest name a registry of
/// crates takes.
pub const MOST_NAME_BYTES: usize = 64;

/// The names no project takes, each as a crate is named in Rust, with `_`
/// for `-`: a word of Rust's, which no crate is named by; a crate every
/// program is built with; a directory cargo builds into; and each crate
/// the project of any host depends on, which it would hide from itself.
const TAKEN: &[&str] = &[
    "abstract",
    "alloc",
    "as",
    "async",
    "await",
    "become",
    "box",
    "break",
    "build",
    "const",
    "continue",
    "core",
    "crate",
    "deps",
    "do",
    "dyn",
    "else",
    "enum",
    "examples",
    "extern",
    "false",
    "final",
    "fn",
    "for",
    "gen",
    "http",
    "if",
    "impl",
    "in",
    "incremental",
    "let",
    "loop",
    "lunarlight_contract",
    "lunarlight_egress",
    "lunarlight_moth",
    "lunarlight_moth_contract",
    "lunarlight_moth_fastly",
    "lunarlight_moth_lambda",
    "lunarlight_moth_spin",
    "lunarlight_moth_tokio",
    "lunarlight_moth_workers",
    "lunarlight_secret",
    "lunarlight_store",
    "macro",
    "match",
    "mod",
    "move",
    "mut",
    "override",
    "priv",
    "proc_macro",
    "pub",
    "ref",
    "return",
    "self",
    "serde",
    "serde_json",
    "static",
    "std",
    "struct",
    "super",
    "test",
    "tokio",
    "trait",
    "true",
    "try",
    "type",
    "typeof",
    "unsafe",
    "unsized",
    "use",
    "virtual",
    "where",
    "while",
    "yield",
];

/// Where a template asks for the project's name, as its directory and its
/// package are named.
const NAME: &str = "{{name}}";

/// Where a template asks for the project's name as Rust names its crate,
/// with `_` for `-`.
const CRATE: &str = "{{crate}}";

/// Where a template asks for the version of Lunarlight's crates.
const VERSION: &str = "{{version}}";

/// The version a project takes each crate of Lunarlight's at: this crate's
/// own, as a release puts every crate out at one.
const RELEASE: &str = env!("CARGO_PKG_VERSION");

/// The application, which is the same file on every host: what a host
/// gives it is `src/host.rs`, which differs.
const LIBRARY: &str = include_str!("starter/shared/lib.rs.txt");

/// The application's tests, which run it natively over a store in memory
/// whatever its host.
const TESTS: &str = include_str!("starter/shared/api.rs.txt");

/// The contract the application is released with, the same on every host.
const CONTRACT: &str = include_str!("starter/shared/openapi.json.txt");

/// The project for a native process: each file, by its path below the
/// project's directory, and its template. They are in the order of their
/// paths, and a template is kept as text beside this module, none named as
/// the file it becomes, so that no tool reads one as a file of this crate.
const TOKIO: &[(&str, &str)] = &[
    (".gitignore", include_str!("starter/tokio/gitignore.txt")),
    ("Cargo.toml", include_str!("starter/tokio/Cargo.toml.txt")),
    ("README.md", include_str!("starter/tokio/README.md.txt")),
    ("openapi.json", CONTRACT),
    ("src/host.rs", include_str!("starter/tokio/host.rs.txt")),
    ("src/lib.rs", LIBRARY),
    ("src/main.rs", include_str!("starter/tokio/main.rs.txt")),
    ("tests/api.rs", TESTS),
];

/// The project for Cloudflare Workers, as [`TOKIO`] is laid out. Its
/// `worker.js` is the main module `lunarlight-moth-workers` ships, as that
/// crate holds it.
const WORKERS: &[(&str, &str)] = &[
    (".gitignore", include_str!("starter/workers/gitignore.txt")),
    ("Cargo.toml", include_str!("starter/workers/Cargo.toml.txt")),
    ("README.md", include_str!("starter/workers/README.md.txt")),
    ("openapi.json", CONTRACT),
    ("src/host.rs", include_str!("starter/workers/host.rs.txt")),
    ("src/lib.rs", LIBRARY),
    ("tests/api.rs", TESTS),
    (
        "worker.js",
        include_str!("../../lunarlight-moth-workers/worker.js"),
    ),
    (
        "wrangler.toml",
        include_str!("starter/workers/wrangler.toml.txt"),
    ),
];

/// The project for Spin, as [`TOKIO`] is laid out.
const SPIN: &[(&str, &str)] = &[
    (".gitignore", include_str!("starter/spin/gitignore.txt")),
    ("Cargo.toml", include_str!("starter/spin/Cargo.toml.txt")),
    ("README.md", include_str!("starter/spin/README.md.txt")),
    ("openapi.json", CONTRACT),
    ("spin.toml", include_str!("starter/spin/spin.toml.txt")),
    ("src/host.rs", include_str!("starter/spin/host.rs.txt")),
    ("src/lib.rs", LIBRARY),
    ("tests/api.rs", TESTS),
];

/// The project for AWS Lambda, as [`TOKIO`] is laid out.
const LAMBDA: &[(&str, &str)] = &[
    (".gitignore", include_str!("starter/lambda/gitignore.txt")),
    ("Cargo.toml", include_str!("starter/lambda/Cargo.toml.txt")),
    ("README.md", include_str!("starter/lambda/README.md.txt")),
    ("openapi.json", CONTRACT),
    ("src/host.rs", include_str!("starter/lambda/host.rs.txt")),
    ("src/lib.rs", LIBRARY),
    ("src/main.rs", include_str!("starter/lambda/main.rs.txt")),
    ("tests/api.rs", TESTS),
];

/// The project for Fastly Compute, as [`TOKIO`] is laid out.
const FASTLY: &[(&str, &str)] = &[
    (".gitignore", include_str!("starter/fastly/gitignore.txt")),
    ("Cargo.toml", include_str!("starter/fastly/Cargo.toml.txt")),
    ("README.md", include_str!("starter/fastly/README.md.txt")),
    (
        "fastly.toml",
        include_str!("starter/fastly/fastly.toml.txt"),
    ),
    ("openapi.json", CONTRACT),
    ("src/host.rs", include_str!("starter/fastly/host.rs.txt")),
    ("src/lib.rs", LIBRARY),
    ("src/main.rs", include_str!("starter/fastly/main.rs.txt")),
    ("tests/api.rs", TESTS),
];

/// The host a project is written for: what serves its application. The
/// application is the same on each, and what the host gives it beside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum StarterHost {
    /// A native process, served by `lunarlight-moth-tokio`, its store in
    /// SQLite or Postgres.
    #[default]
    Tokio,
    /// Cloudflare Workers, served by `lunarlight-moth-workers`, its store
    /// in D1.
    Workers,
    /// Spin, served by `lunarlight-moth-spin`, its store a key-value store
    /// of Spin's.
    Spin,
    /// AWS Lambda, served by `lunarlight-moth-lambda`, its store in
    /// `DynamoDB`.
    Lambda,
    /// Fastly Compute, served by `lunarlight-moth-fastly`, its store in a
    /// Fastly KV store.
    Fastly,
}

impl StarterHost {
    /// Every host a project is written for, the default first.
    pub const ALL: &[Self] = &[
        Self::Tokio,
        Self::Workers,
        Self::Spin,
        Self::Lambda,
        Self::Fastly,
    ];

    /// The host's name, as `--host` takes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tokio => "tokio",
            Self::Workers => "workers",
            Self::Spin => "spin",
            Self::Lambda => "lambda",
            Self::Fastly => "fastly",
        }
    }

    /// The host named `name`, where there is one.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|host| host.name() == name)
    }

    /// Each file of the host's project, by its path, and its template.
    const fn templates(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Tokio => TOKIO,
            Self::Workers => WORKERS,
            Self::Spin => SPIN,
            Self::Lambda => LAMBDA,
            Self::Fastly => FASTLY,
        }
    }
}

/// A project to write: its name and each of its files.
///
/// Every path is the project's name and a path below it, read as a path
/// every file system takes, so nothing is written beside the project's own
/// directory, and the project can be checked in and unpacked on any
/// platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Starter {
    name: String,
    files: Vec<(Below, String)>,
}

impl Starter {
    /// The project named `name`, for `host`.
    ///
    /// The name is the project's directory and its crate at once, so it is
    /// held to both: `a` to `z` first, then `a` to `z`, `0` to `9`, `-`
    /// and `_`, at most [`MOST_NAME_BYTES`], no word of Rust's and no crate
    /// the project depends on, and no name Windows gives a device.
    ///
    /// # Errors
    ///
    /// [`StarterError`], which says what of the name is refused.
    pub fn new(name: &str, host: StarterHost) -> Result<Self, StarterError> {
        let package = named(name)?;
        let files = host
            .templates()
            .iter()
            .map(|(file, template)| {
                let unportable = |why| StarterError::Unportable {
                    name: name.to_owned(),
                    why,
                };
                let text = template
                    .replace(NAME, name)
                    .replace(CRATE, &package)
                    .replace(VERSION, RELEASE);
                Below::with(&format!("{name}/{file}"), Names::Portable)
                    .map(|path| (path, text))
                    .map_err(unportable)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            name: name.to_owned(),
            files,
        })
    }

    /// The project's name: its directory's and its package's.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Each file of the project, in the order of their paths: where it is
    /// written, below the directory the project's own is made in, and its
    /// text.
    #[must_use]
    pub fn files(&self) -> &[(Below, String)] {
        &self.files
    }

    /// Writes each file through `files`, whose root is the directory the
    /// project's own is made in, for anybody to read
    /// ([`Kept::SHARED`]).
    ///
    /// `occupied` is whether the project's directory is there and holds
    /// something, which the caller says, as the port lists no directory:
    /// nothing is written into one that does, so no file of somebody's is
    /// written over.
    ///
    /// # Errors
    ///
    /// [`StarterError::Occupied`] where `occupied`, with nothing written,
    /// and [`StarterError::Unwritten`] where a file is refused: those
    /// before it are written, and none after it.
    pub fn write<F: Files>(
        &self,
        files: &F,
        occupied: bool,
    ) -> impl Future<Output = Result<(), StarterError>> + Send {
        let refused = occupied.then(|| StarterError::Occupied {
            name: self.name.clone(),
        });
        async move {
            if let Some(refused) = refused {
                return Err(refused);
            }
            for (path, text) in &self.files {
                let written = files.write(path, text.clone().into_bytes(), Kept::SHARED);
                written.await.map_err(StarterError::Unwritten)?;
            }
            Ok(())
        }
    }
}

/// `name` as Rust names its crate, with `_` for `-`, where it is a name a
/// crate and a directory both take but for a device's, which the path it
/// is read into refuses.
fn named(name: &str) -> Result<String, StarterError> {
    let Some(first) = name.bytes().next() else {
        return Err(StarterError::Empty);
    };
    // Its length is said and the name is not, which may be as long as a
    // command line.
    if name.len() > MOST_NAME_BYTES {
        return Err(StarterError::Long { bytes: name.len() });
    }
    if !first.is_ascii_lowercase() {
        return Err(StarterError::Start {
            name: name.to_owned(),
        });
    }
    let other = |byte: u8| {
        !(byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_')
    };
    if let Some(at) = name.bytes().position(other) {
        return Err(StarterError::Character {
            name: name.to_owned(),
            at,
        });
    }
    let package = name.replace('-', "_");
    if TAKEN.contains(&package.as_str()) {
        return Err(StarterError::Reserved {
            name: name.to_owned(),
        });
    }
    Ok(package)
}

/// Why a project is not written.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StarterError {
    /// The name is empty.
    Empty,
    /// The name is longer than [`MOST_NAME_BYTES`].
    Long {
        /// How many bytes it holds.
        bytes: usize,
    },
    /// The name does not start with one of `a` to `z`: a digit, a `.`, a
    /// `-` or a capital starts no crate's name.
    Start {
        /// The name.
        name: String,
    },
    /// The name holds something other than `a` to `z`, `0` to `9`, `-` and
    /// `_`: a separator, a space, a `.` or a capital, which a crate's name
    /// or a directory's on some platform does not hold.
    Character {
        /// The name.
        name: String,
        /// Which byte of it, from 0.
        at: usize,
    },
    /// The name is a word of Rust's, a crate every program is built with, a
    /// directory cargo builds into, or a crate the project depends on.
    Reserved {
        /// The name.
        name: String,
    },
    /// The name is one Windows gives a device, such as `con` or `com1`, so
    /// it names no directory there.
    Unportable {
        /// The name.
        name: String,
        /// What the path's reader said of it.
        why: lunarlight_files::Error,
    },
    /// The project's directory is there, and holds something.
    Occupied {
        /// The name.
        name: String,
    },
    /// A file of the project was refused, which the error names.
    Unwritten(FilesError),
}

impl StarterError {
    /// The kind of the error, in `snake_case`: the name a caller matches,
    /// whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Long { .. } => "long",
            Self::Start { .. } => "start",
            Self::Character { .. } => "character",
            Self::Reserved { .. } => "reserved",
            Self::Unportable { .. } => "unportable",
            Self::Occupied { .. } => "occupied",
            Self::Unwritten(_) => "unwritten",
        }
    }
}

/// A name is quoted as Rust writes a string, so that what it holds that a
/// terminal would act on is written out and not acted on.
impl fmt::Display for StarterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("a project is named, and the name is empty"),
            Self::Long { bytes } => write!(
                f,
                "the name is {bytes} bytes long, and a crate's name holds {MOST_NAME_BYTES} at most"
            ),
            Self::Start { name } => write!(
                f,
                "the name {name:?} does not start with one of `a` to `z`, as a crate's name does"
            ),
            Self::Character { name, at } => write!(
                f,
                "the name {name:?} holds, at byte {at}, something other than `a` to `z`, `0` to `9`, `-` and `_`"
            ),
            Self::Reserved { name } => write!(
                f,
                "the name {name:?} is a word of Rust's or of cargo's, or a crate the project depends on"
            ),
            Self::Unportable { name, .. } => {
                write!(f, "the name {name:?} names no directory on every platform")
            }
            Self::Occupied { name } => write!(
                f,
                "the directory {name:?} is there and holds something, and a project is written into a directory of its own"
            ),
            Self::Unwritten(_) => f.write_str("a file of the project is not written"),
        }
    }
}

impl std::error::Error for StarterError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unportable { why, .. } => Some(why),
            Self::Unwritten(refused) => Some(refused),
            _ => None,
        }
    }
}

/// The program `moth`, whose one command, `new NAME [--host HOST]`, writes
/// a project: the command `args` name, run, and what it came to.
///
/// `args` are the program's arguments, its own name first, as
/// `std::env::args_os` gives them, which the program's `main` reads, as a
/// component never does. `files` is the directory the project's own is
/// made in, and `occupied` says whether a directory of that name is there
/// and holds something. It is asked of a name that is a project's alone,
/// so it is handed no path that leaves the directory.
///
/// A project that is written ends with `0`, and each file it wrote is said
/// on the standard output. A name that is refused ends with `2`, as any
/// argument that is not read does. A directory that holds something, and a
/// file that is refused, end with `1`.
pub fn moth<I, A, F>(
    args: I,
    files: &F,
    occupied: impl FnOnce(&str) -> bool,
) -> impl Future<Output = Outcome> + Send
where
    I: IntoIterator<Item = A>,
    A: Into<OsString> + Clone,
    F: Files,
{
    let read = command_line()
        .try_get_matches_from(args)
        .map_err(|error| Outcome::of(&error))
        .and_then(|matches| {
            asked(&matches)
                .map_err(|refused| Outcome::refused(format!("error: {}", told(&refused))))
        })
        .map(|starter| {
            let occupied = occupied(starter.name());
            (starter, occupied)
        });
    async move {
        let (starter, occupied) = match read {
            Ok(read) => read,
            Err(outcome) => return outcome,
        };
        match starter.write(files, occupied).await {
            Ok(()) => Outcome::done(written(&starter)),
            Err(fault) => failure(Redactor::builder().build().ok().as_ref(), &told(&fault)),
        }
    }
}

/// The command line of `moth` as `clap` reads it.
fn command_line() -> Command {
    let hosts: Vec<&str> = StarterHost::ALL
        .iter()
        .copied()
        .map(StarterHost::name)
        .collect();
    Command::new("moth")
        .about("Starts a project on Moth")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(
            Command::new("new")
                .about("Writes a small, complete project into a directory of its own")
                .arg(
                    Arg::new("name")
                        .value_name("NAME")
                        .required(true)
                        .help("The project's name: its directory's and its crate's"),
                )
                .arg(
                    Arg::new("host")
                        .long("host")
                        .value_name("HOST")
                        .value_parser(PossibleValuesParser::new(hosts))
                        .default_value(StarterHost::Tokio.name())
                        .help("The host the project is served by"),
                ),
        )
}

/// The project `matches` ask for. A command line `clap` read names `new`,
/// a name and a host; one that named none would ask for a project of no
/// name, which is refused.
fn asked(matches: &ArgMatches) -> Result<Starter, StarterError> {
    let new = matches.subcommand_matches("new");
    let said = |id| new.and_then(|new| new.try_get_one::<String>(id).ok().flatten());
    let host = said("host")
        .map(String::as_str)
        .and_then(StarterHost::named);
    Starter::new(
        said("name").map_or("", String::as_str),
        host.unwrap_or_default(),
    )
}

/// What the program says of a project it wrote: each file, and what to do
/// next.
fn written(starter: &Starter) -> Vec<String> {
    let name = starter.name();
    let files = starter.files().iter();
    files
        .map(|(path, _)| format!("wrote {}", path.as_str()))
        .chain([format!("next: cd {name} && cargo test")])
        .collect()
}

#[cfg(test)]
mod tests;
