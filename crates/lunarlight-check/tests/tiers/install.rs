//! `lunarlight-check install`.

use std::process::Command;

use crate::project::Project;

/// The fixture with a release of the tool `fake` packed where a fake curl
/// downloads it from, and a manifest that pins it by `sha256`, or by the
/// archive's own where that is empty.
fn released(name: &str, sha256: &str) -> Project {
    let project = Project::new(name);
    project.write(".tmp/release/fake", "#!/bin/sh\necho fake 1.0.0\n");
    let packed = Command::new("tar")
        .args(["-czf", "../fake.tar.gz", "fake"])
        .current_dir(project.root.join(".tmp/release"))
        .status()
        .unwrap();
    assert!(packed.success());
    let summed = Command::new("shasum")
        .args(["-a", "256", ".tmp/fake.tar.gz"])
        .current_dir(&project.root)
        .output()
        .unwrap();
    let own = String::from_utf8(summed.stdout).unwrap()[..64].to_owned();
    let sha256 = if sha256.is_empty() {
        own.as_str()
    } else {
        sha256
    };
    project.write(
        "tools.json",
        &format!(
            r#"{{"tools": {{"fake": {{"version": "1.0.0", "url": "https://example.invalid/fake-{{version}}.tar.gz", "sha256": "{sha256}", "member": "fake"}}}}}}"#
        ),
    );
    // The check install-tool.sh asks of sha256sum, by a tool every host
    // has, since macOS's sha256sum has no --strict.
    project.tool("sha256sum", "shasum -a 256 --check --strict");
    let archive = project.root.join(".tmp/fake.tar.gz");
    project.tool(
        "curl",
        &format!(
            r#"while [ "$1" != -o ]; do shift; done
cp '{}' "$2""#,
            archive.display()
        ),
    );
    project
}

#[test]
fn a_tool_is_installed_at_its_pin_into_the_home_s_cargo() {
    let project = released("install-pinned", "");
    let home = project.root.join(".tmp/home").display().to_string();
    let answer = project.run(
        &["install", "--manifest", "tools.json", "--", "fake"],
        &[("HOME", &home)],
    );
    assert_eq!(
        (answer.code, answer.err.as_str()),
        (0, ""),
        "{}",
        answer.out
    );
    assert!(
        answer.out.contains("fake is installed at its pin"),
        "{}",
        answer.out
    );
    assert!(
        project
            .read(".tmp/home/.cargo/bin/fake")
            .contains("fake 1.0.0"),
        "the tool is where the kit installs it"
    );
    let curl = &project.ran("curl")[0];
    assert!(curl.starts_with("-sSfL --proto =https"), "{curl}");
    assert!(
        curl.ends_with(" https://example.invalid/fake-1.0.0.tar.gz"),
        "{curl}"
    );
}

#[test]
fn a_download_that_is_not_what_its_pin_says_is_refused() {
    let project = released(
        "install-tampered",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
    );
    let home = project.root.join(".tmp/home").display().to_string();
    let answer = project.run(
        &[
            "install",
            "--manifest",
            "tools.json",
            "--",
            "fake",
            "unpinned",
        ],
        &[("HOME", &home)],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("fake cannot be installed at its pin"),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("unpinned cannot be installed at its pin"),
        "{}",
        answer.out
    );
    assert!(answer.out.contains("no pin for unpinned"), "{}", answer.out);
    assert!(!project.root.join(".tmp/home/.cargo/bin/fake").exists());
}

#[test]
fn an_install_with_no_bash_to_run_it_fails() {
    let project = Project::new("install-no-bash");
    let answer = project.run_on(
        &project.root.join(".bin").display().to_string(),
        &["install", "--", "typos"],
        &[],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("bash is on no directory of the PATH"),
        "{}",
        answer.out
    );
}
