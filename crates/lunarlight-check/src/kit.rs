//! The kit's scripts a tier runs, which the command carries: what a tier
//! of the kit's workflows and the command both do is written once, in the
//! script, and the command runs the one it was built with.

use std::collections::hash_map::RandomState;
use std::fs::DirBuilder;
use std::hash::BuildHasher;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Each script the command carries, by its name in `.github/scripts`, the
/// directory a script finds the others in, as `scripts/` beside the
/// manifest of pins, where the install script finds it.
const SCRIPTS: [(&str, &str); 10] = [
    ("fuzz.sh", include_str!("../../../.github/scripts/fuzz.sh")),
    (
        "install-tool.sh",
        include_str!("../../../.github/scripts/install-tool.sh"),
    ),
    (
        "advisories.sh",
        include_str!("../../../.github/scripts/advisories.sh"),
    ),
    (
        "kit-coverage.py",
        include_str!("../../../.github/scripts/kit-coverage.py"),
    ),
    (
        "kit-mutants.sh",
        include_str!("../../../.github/scripts/kit-mutants.sh"),
    ),
    (
        "kit-diff.sh",
        include_str!("../../../.github/scripts/kit-diff.sh"),
    ),
    (
        "kit-secrets.sh",
        include_str!("../../../.github/scripts/kit-secrets.sh"),
    ),
    (
        "kit-vectors.py",
        include_str!("../../../.github/scripts/kit-vectors.py"),
    ),
    (
        "vector_runner.py",
        include_str!("../../../.github/scripts/vector_runner.py"),
    ),
    (
        "bounded.sh",
        include_str!("../../../.github/scripts/bounded.sh"),
    ),
];

/// How many directories this process has unpacked the kit into, so two
/// runs at once, as tests run, never share one.
static UNPACKED: AtomicU32 = AtomicU32::new(0);

/// How many names a run tries for its directory before it gives up: the
/// first is the process's own, and each after it carries a random suffix,
/// so only a path made on purpose and in the moment stands in the way.
const MOST_TRIES: u32 = 8;

/// The scripts, unpacked into a directory of their own for one run, which
/// is removed when the run is done with it.
#[derive(Debug)]
pub struct Kit {
    directory: PathBuf,
}

impl Kit {
    /// The scripts unpacked into a new directory below `under`, each a
    /// program its owner may run, beside `manifest`, the text of the
    /// manifest of pins the run holds its tools to, or why they could not
    /// be.
    ///
    /// The directory is made by this run, readable by its owner alone, and
    /// never one that was there before: a directory of temporary files is
    /// shared, and a directory or a link another user put at the name
    /// would hand them the scripts the run starts.
    ///
    /// # Errors
    ///
    /// What the filesystem said where the directory or a script could not
    /// be written, and `AlreadyExists` where every name tried was taken.
    pub fn unpack(under: &Path, manifest: &str) -> std::io::Result<Self> {
        let first = format!(
            "lunarlight-check-{}-{}",
            std::process::id(),
            UNPACKED.fetch_add(1, Ordering::Relaxed)
        );
        Self::unpack_at(under, &first, manifest, random)
    }

    /// The same, the directory named `first`, or where that is taken,
    /// `first` and a suffix `suffix` draws.
    fn unpack_at(
        under: &Path,
        first: &str,
        manifest: &str,
        mut suffix: impl FnMut() -> u64,
    ) -> std::io::Result<Self> {
        let mut name = first.to_owned();
        let mut tries = 0_u32;
        let directory = loop {
            let directory = under.join(&name);
            match private(&directory) {
                Ok(()) => break directory,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    tries = tries.saturating_add(1);
                    if tries == MOST_TRIES {
                        return Err(std::io::Error::new(
                            ErrorKind::AlreadyExists,
                            format!(
                                "every one of {MOST_TRIES} names for the kit's directory under {} \
                                 was taken",
                                under.display()
                            ),
                        ));
                    }
                    name = format!("{first}-{:016x}", suffix());
                }
                Err(error) => return Err(error),
            }
        };
        // The directory is this run's from here on, and only then is it
        // the kit's to remove.
        let kit = Self { directory };
        private(&kit.directory.join("scripts"))?;
        std::fs::write(kit.directory.join("tools.json"), manifest)?;
        for (name, text) in SCRIPTS {
            let file = kit.script(name);
            std::fs::write(&file, text)?;
            runnable(&file)?;
        }
        Ok(kit)
    }

    /// The script `name`, as the kit names it.
    #[must_use]
    pub fn script(&self, name: &str) -> PathBuf {
        self.directory.join("scripts").join(name)
    }

    /// The directory the scripts are in, which a script that writes a file
    /// of its own is handed as its directory of temporary files.
    #[must_use]
    pub fn directory(&self) -> &Path {
        &self.directory
    }
}

impl Drop for Kit {
    fn drop(&mut self) {
        // What cannot be removed is left in a directory of temporary files,
        // which is where it is.
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// A suffix no one can foresee: the standard library seeds each
/// `RandomState` from the system's source of randomness.
fn random() -> u64 {
    RandomState::new().hash_one(UNPACKED.load(Ordering::Relaxed))
}

/// `directory` made, and readable by its owner alone where the system
/// keeps owners, or `AlreadyExists` where anything, a link among them, is
/// at its name: what is there is never taken for the kit's. Elsewhere it
/// is made with what the system gives a new directory. The one function
/// serves both, so the build the tests run reads all of it.
fn private(directory: &Path) -> std::io::Result<()> {
    let builder = DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        let mut builder = builder;
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    builder.create(directory)
}

/// `file` made a program its owner may run, as a script that starts
/// another of the kit's by its path needs it to be.
#[cfg(unix)]
fn runnable(file: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o700))
}

/// Elsewhere a script is run by its interpreter alone.
#[cfg(not(unix))]
fn runnable(_: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests;
