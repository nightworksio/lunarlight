//! The extension's suite, as a test cargo runs.
//!
//! What the extension answers is tested in PHP: a test binary cannot link
//! against a PHP it is not loaded into. So this test starts PHP with the
//! library cargo built for it, through `vectors.sh`, which checks that PHP
//! loads it and runs the PHP tests under `tests/` with it. Cargo builds the
//! library before this test, because the crate is an `rlib` too, so whatever
//! builds it differently reaches PHP: `cargo llvm-cov` builds it
//! instrumented, and the PHP it starts writes its profile; `cargo mutants`
//! builds each mutant of it, which the suite then has to catch.
//!
//! The PHP tests of the group `slow` take minutes where the others take a
//! moment, so they are a test of their own here, which a run for each mutant
//! leaves out. A mutant is answered by the first PHP test that fails, so its
//! run is a third test, which ends there and is ignored unless it is asked
//! for, as `.cargo/mutants.toml` does; the other two run every test and tell
//! each that fails.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

/// The library cargo wrote beside this test's binary, in the profile's
/// `deps` directory, by the name each system gives a shared library.
const BUILT: &[&str] = &["liblunarlight.so", "liblunarlight.dylib"];

/// One PHP run at a time: both write the same configuration, and the first
/// may install the tools the other needs.
static PHP: Mutex<()> = Mutex::new(());

/// The library beside this test's binary, where cargo built one.
fn library() -> Option<PathBuf> {
    let test = std::env::current_exe().ok()?;
    let deps = test.parent()?;
    BUILT
        .iter()
        .map(|name| deps.join(name))
        .find(|path| path.is_file())
}

/// Runs `vectors.sh` with `arguments`, and says why where PHP failed.
fn passes(arguments: &[&str]) -> Result<(), String> {
    let _alone = PHP.lock().unwrap_or_else(PoisonError::into_inner);
    let library =
        library().ok_or_else(|| "cargo built no liblunarlight beside this test".to_owned())?;
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("vectors.sh");
    let status = Command::new("bash")
        .arg(&script)
        .args(arguments)
        .env("LUNARLIGHT_PHP_EXTENSION", &library)
        .status()
        .map_err(|error| format!("bash cannot run vectors.sh: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "the suite failed with {} loaded: {status}",
            library.display()
        ))
    }
}

#[test]
fn php_passes_the_suite_with_the_library_cargo_built() {
    assert_eq!(passes(&[]), Ok(()));
}

#[test]
fn php_passes_the_slow_tests_with_the_library_cargo_built() {
    assert_eq!(passes(&["--slow"]), Ok(()));
}

#[test]
#[ignore = "it is the suite as a mutant's run asks it, which ends at the first failure"]
fn php_passes_the_suite_up_to_its_first_failure() {
    assert_eq!(passes(&["--first"]), Ok(()));
}
