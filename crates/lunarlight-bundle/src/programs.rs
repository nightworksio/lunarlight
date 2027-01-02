//! The programs a build starts: cargo, the tools at their pins, and what
//! downloads and unpacks one.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use lunarlight_crypto::Digest;

use crate::failed::{Failed, Step};
use crate::pins::{Build, Pin, system};

/// Where a build finds its programs, and where it keeps the tools it
/// downloads.
#[derive(Debug, Clone)]
pub struct Programs {
    path: Vec<PathBuf>,
    kept: PathBuf,
    system: String,
    only_downloaded: bool,
}

impl Programs {
    /// The programs of `path`, a PATH as the host writes one, with each tool
    /// it downloads kept below `kept`.
    #[must_use]
    pub fn new(path: &OsStr, kept: impl Into<PathBuf>) -> Self {
        Self {
            path: std::env::split_paths(path).collect(),
            kept: kept.into(),
            system: system(std::env::consts::OS, std::env::consts::ARCH),
            only_downloaded: false,
        }
    }

    /// These programs, with each tool taken only as downloaded and held to
    /// its pin's SHA-256: one on the PATH is taken on what it says its
    /// version is, which the pin's digest does not hold.
    #[must_use]
    pub const fn only_downloaded(mut self) -> Self {
        self.only_downloaded = true;
        self
    }

    /// The file `program` is on the PATH, from the root: it is started in
    /// another directory, where a PATH that is written from this one leads
    /// elsewhere.
    ///
    /// # Errors
    ///
    /// At `step`, where no directory of it holds one.
    pub(crate) fn find(&self, step: Step, program: &str) -> Result<PathBuf, Failed> {
        let files = self.path.iter().map(|directory| directory.join(program));
        let mut found = files.filter(|file| file.is_file());
        found
            .next()
            .map(|file| std::path::absolute(&file).unwrap_or(file))
            .ok_or_else(|| Failed::at(step, format!("`{program}` is not on the PATH")))
    }

    /// The file of the tool `name` at `pin`: the one on the PATH where that
    /// says it is of the pin's version, or else the one downloaded and kept.
    /// With [`Programs::only_downloaded`], the one downloaded and kept alone.
    ///
    /// What is kept was held to its SHA-256 before it was unpacked, below a
    /// name of that digest, so it is not downloaded again. One on the PATH is
    /// the user's own, and is not held to the pin's digest.
    ///
    /// # Errors
    ///
    /// [`Step::Tools`], where the pin has no build for this system, or what
    /// it names cannot be downloaded, is another file, or cannot be unpacked.
    pub(crate) fn tool(&self, name: &str, pin: &Pin) -> Result<PathBuf, Failed> {
        let failed = |why: String| Failed::at(Step::Tools, why);
        if !self.only_downloaded
            && let Ok(file) = self.find(Step::Tools, name)
            && says(&file, &pin.version)
        {
            return Ok(file);
        }
        let build = pin.builds.get(&self.system).ok_or_else(|| {
            let (version, system) = (&pin.version, &self.system);
            let passed = if self.only_downloaded {
                "is taken only as downloaded"
            } else {
                "is not on the PATH"
            };
            failed(format!(
                "`{name}` {version} {passed}, and its pin has no build for {system}"
            ))
        })?;
        let digest = build.sha256.get(..16).unwrap_or(&build.sha256);
        let directory = self.kept.join(format!("{name}-{}-{digest}", pin.version));
        let file = directory.join(&build.member);
        if !file.is_file() {
            self.download(name, build, &directory)?;
        }
        if says(&file, &pin.version) {
            return Ok(file);
        }
        let file = file.display();
        Err(failed(format!("`{file}` is not `{name}` {}", pin.version)))
    }

    /// Downloads the archive of `build` and unpacks it as `directory`, once
    /// it is the one the pin names.
    fn download(&self, name: &str, build: &Build, directory: &Path) -> Result<(), Failed> {
        let failed = |why: String| Failed::at(Step::Tools, why);
        let unwritten = |error: std::io::Error| {
            failed(format!(
                "`{name}` cannot be kept in {}: {error}",
                directory.display()
            ))
        };
        let mut half = directory.as_os_str().to_owned();
        half.push(".part");
        let half = PathBuf::from(half);
        if half.is_dir() {
            std::fs::remove_dir_all(&half).map_err(unwritten)?;
        }
        std::fs::create_dir_all(&half).map_err(unwritten)?;
        let archive = half.join("archive");
        let fetching = [
            OsStr::new("-sSfL"),
            OsStr::new("--proto"),
            OsStr::new("=https"),
            OsStr::new("--tlsv1.2"),
            OsStr::new("--retry"),
            OsStr::new("3"),
            OsStr::new("-o"),
            archive.as_os_str(),
            OsStr::new(&build.url),
        ];
        let curl = self.find(Step::Tools, "curl")?;
        run(Step::Tools, &curl, &fetching, &half, &[])?;
        let bytes = std::fs::read(&archive).map_err(unwritten)?;
        let digest = Digest::of(&bytes).hex();
        if digest != build.sha256 {
            let why = format!(
                "{} is not the file its pin names: its SHA-256 is {digest}",
                build.url
            );
            return Err(failed(why));
        }
        let unpacking = [OsStr::new("xzf"), archive.as_os_str()];
        let tar = self.find(Step::Tools, "tar")?;
        run(Step::Tools, &tar, &unpacking, &half, &[])?;
        std::fs::remove_file(&archive).map_err(unwritten)?;
        // One that is there lacks the tool, or nothing had been downloaded.
        if directory.is_dir() {
            std::fs::remove_dir_all(directory).map_err(unwritten)?;
        }
        std::fs::rename(&half, directory).map_err(unwritten)
    }
}

/// Whether `file`, asked its version, answers `version` as a word of its own.
fn says(file: &Path, version: &str) -> bool {
    let answered = Command::new(file).arg("--version").output();
    answered.is_ok_and(|answered| {
        let said = String::from_utf8_lossy(&answered.stdout).into_owned();
        answered.status.success() && said.split_whitespace().any(|word| word == version)
    })
}

/// What `program` writes to its standard output, run in `directory` with
/// `arguments` and with `variables` beside the environment's own.
///
/// # Errors
///
/// At `step`, where it cannot be started or fails, with what it wrote.
pub(crate) fn run(
    step: Step,
    program: &Path,
    arguments: &[&OsStr],
    directory: &Path,
    variables: &[(&str, OsString)],
) -> Result<String, Failed> {
    let shown = program.display();
    let variables = variables.iter().map(|(name, value)| (name, value));
    let ran = Command::new(program)
        .args(arguments)
        .current_dir(directory)
        .envs(variables)
        .output()
        .map_err(|error| Failed::at(step, format!("`{shown}` cannot be started: {error}")))?;
    if ran.status.success() {
        return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&ran.stderr);
    let why = format!("`{shown}` failed, {}:\n{}", ran.status, said.trim_end());
    Err(Failed::at(step, why))
}
