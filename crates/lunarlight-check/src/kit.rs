//! The kit's scripts a tier runs, which the command carries: what a tier
//! of the kit's workflows and the command both do is written once, in the
//! script, and the command runs the one it was built with.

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
    /// # Errors
    ///
    /// What the filesystem said where the directory or a script could not
    /// be written.
    pub fn unpack(under: &Path, manifest: &str) -> std::io::Result<Self> {
        let directory = under.join(format!(
            "lunarlight-check-{}-{}",
            std::process::id(),
            UNPACKED.fetch_add(1, Ordering::Relaxed)
        ));
        // One left by a process of the same number that was ended before it
        // could remove it is no run's any more.
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(directory.join("scripts"))?;
        let kit = Self { directory };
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
