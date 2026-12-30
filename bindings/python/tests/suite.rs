//! The packages' suite over the extension, as a test cargo runs.
//!
//! What the extension answers is tested in Python: a test binary cannot
//! link against a Python it is not loaded into. So this test hands the
//! library cargo built for it to `vectors.sh`, which lays it out as the
//! module `lunarlight_native` and runs the tests of every package under
//! `packages/python` with it. Cargo builds the library before this test,
//! because the crate is an `rlib` too, so whatever builds it differently
//! reaches Python: `cargo llvm-cov` builds it instrumented, and the Python
//! it starts writes its profile; `cargo mutants` builds each mutant of it,
//! which the suite then has to catch.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The library cargo wrote beside this test's binary, in the profile's
/// `deps` directory, by the name each system gives a shared library.
const BUILT: &[&str] = &["liblunarlight_python.so", "liblunarlight_python.dylib"];

/// The library beside this test's binary, where cargo built one.
fn library() -> Option<PathBuf> {
    let test = std::env::current_exe().ok()?;
    let deps = test.parent()?;
    BUILT
        .iter()
        .map(|name| deps.join(name))
        .find(|path| path.is_file())
}

/// Runs `vectors.sh`, and says why where Python failed.
fn passes() -> Result<(), String> {
    let library = library()
        .ok_or_else(|| "cargo built no liblunarlight_python beside this test".to_owned())?;
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("vectors.sh");
    let status = Command::new("bash")
        .arg(&script)
        .env("LUNARLIGHT_PYTHON_EXTENSION", &library)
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
fn python_passes_the_suite_with_the_library_cargo_built() {
    assert_eq!(passes(), Ok(()));
}
