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

use std::path::Path;
use std::process::Command;

/// The library cargo wrote beside this test's binary, in the profile's
/// `deps` directory, by the name each system gives a shared library.
const BUILT: &[&str] = &["liblunarlight.so", "liblunarlight.dylib"];

#[test]
fn php_passes_the_suite_with_the_library_cargo_built() {
    let test = std::env::current_exe().expect("the test knows where its binary is");
    let deps = test.parent().expect("the test's binary is in a directory");
    let library = BUILT
        .iter()
        .map(|name| deps.join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("cargo built no liblunarlight in {}", deps.display()));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("vectors.sh");
    let status = Command::new("bash")
        .arg(&script)
        .env("LUNARLIGHT_PHP_EXTENSION", &library)
        .status()
        .expect("bash runs vectors.sh");
    assert!(
        status.success(),
        "the suite failed with {} loaded: {status}",
        library.display()
    );
}
