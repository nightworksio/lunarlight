use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use lunarlight_testkit::Scratch;

use super::*;
use crate::workspace::Package;

/// How long reading a test's source may take. It takes milliseconds: a
/// reading that stops moving forward fails the test here rather than hold
/// its thread until the run is cut off.
const IN_TIME: Duration = Duration::from_secs(10);

#[test]
fn a_test_file_names_a_process_s_id_however_it_is_written() {
    let text = "\
use std::process::id;
use std::process;

fn named() -> String {
    format!(\"scratch-{}\", std::process::id())
}

fn again() -> u32 {
    process::id()
}
";
    assert_eq!(lines(text, true), [1, 5, 9]);
    assert_eq!(lines(text, false), [] as [usize; 0]);
}

#[test]
fn a_source_is_read_to_its_end_in_time() {
    let text = "fn named() -> u32 {\n    std::process::id()\n}\n#[cfg(test)]\nfn after() {}\n";
    let (answer, answered) = mpsc::channel();
    thread::Builder::new()
        .spawn(move || answer.send(lines(text, true)))
        .unwrap();
    let found = answered
        .recv_timeout(IN_TIME)
        .expect("the source is read to its end in time");
    assert_eq!(found, [2]);
}

#[test]
fn what_only_reads_like_a_process_s_id_is_not_one() {
    let text = "\
// std::process::id() in a comment
fn others() {
    let said = \"std::process::id()\";
    std::process::exit(0);
    let id = process.id;
    my::process::identity();
    process: id;
    process::{id};
}
";
    assert_eq!(lines(text, true), [] as [usize; 0]);
    assert_eq!(lines("fn broken( {", true), [] as [usize; 0]);
}

#[test]
fn what_is_under_cfg_test_in_a_shipped_file_is_test_code() {
    let text = "\
fn staging() -> u32 {
    std::process::id()
}

#[cfg(test)]
mod tests {
    fn scratch() -> u32 {
        std::process::id()
    }
}

#[cfg(test)]
const NAMED: fn() -> u32 = std::process::id;

#[cfg(not(test))]
fn shipped() -> u32 {
    std::process::id()
}

#[cfg(test)]
fn after() {}

fn last() -> u32 {
    std::process::id()
}
";
    assert_eq!(lines(text, false), [8, 13]);
    let whole = "#![cfg(test)]\n\nfn scratch() -> u32 {\n    std::process::id()\n}\n";
    assert_eq!(lines(whole, false), [4]);
    // `cfg(test)` on what is no item does not say where the test code
    // ends, so what follows it is judged as shipped.
    let expression = "fn f() -> u32 {\n    #[cfg(test)]\n    1 + std::process::id()\n}\n";
    assert_eq!(lines(expression, false), [] as [usize; 0]);
}

#[test]
fn each_file_of_a_package_that_is_not_shipped_is_test_code() {
    let root = Scratch::new("lunarlight-arch-scratch").expect("the directory is made");
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("a file is in a directory"))
            .expect("the directory is made");
        std::fs::write(path, text).expect("the file is written");
    };
    let id = "fn id() -> u32 {\n    std::process::id()\n}\n";
    write(
        "crates/a/src/lib.rs",
        &format!("{id}\n#[cfg(test)]\nmod tests;\n"),
    );
    write("crates/a/src/tests.rs", id);
    write("crates/a/tests/it.rs", id);
    write("crates/a/examples/shown.rs", id);
    write("crates/a/target/debug/built.rs", id);
    let package = Package {
        name: "a".to_owned(),
        directory: root.join("crates/a"),
        roots: vec![root.join("crates/a/src/lib.rs")],
        ..Package::default()
    };
    let workspace = Workspace {
        root: root.to_path_buf(),
        packages: vec![package],
    };
    let found = findings(&workspace).expect("every file is read");
    let places: Vec<&str> = found
        .iter()
        .filter_map(|sentence| sentence.split(": ").next())
        .collect();
    assert_eq!(
        places,
        [
            "crates/a/examples/shown.rs:2",
            "crates/a/src/tests.rs:2",
            "crates/a/tests/it.rs:2",
        ]
    );
    assert!(found[0].contains("testkit's `Scratch`"), "{}", found[0]);
}

#[test]
fn a_package_that_cannot_be_read_is_said_so() {
    let root = Scratch::new("lunarlight-arch-scratch-unread").expect("the directory is made");
    let package = Package {
        name: "gone".to_owned(),
        directory: root.join("gone"),
        ..Package::default()
    };
    let workspace = Workspace {
        root: root.to_path_buf(),
        packages: vec![package],
    };
    assert!(findings(&workspace).is_err());
}
