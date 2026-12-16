//! The fixture project, copied for one test, made a repository of one
//! commit, with fakes of the heavy tools first on its PATH.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use lunarlight_check::run;
use lunarlight_ci::Variables;

/// One test's copy of the fixture.
pub struct Project {
    pub root: PathBuf,
}

/// What a run answered.
pub struct Answer {
    pub code: u8,
    pub out: String,
    pub err: String,
}

impl Project {
    /// The fixture, copied under `name` and committed.
    pub fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("lunarlight-check-tiers")
            .join(name);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".bin")).unwrap();
        std::fs::create_dir_all(root.join(".tmp")).unwrap();
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/project/.");
        let copied = Command::new("cp")
            .arg("-R")
            .arg(fixture)
            .arg(&root)
            .status()
            .unwrap();
        assert!(copied.success(), "cp could not copy the fixture");
        // What the tools leave is no part of the project's history.
        std::fs::write(root.join(".gitignore"), ".bin/\n.tmp/\nmutants.out*/\n").unwrap();
        let project = Self { root };
        project.git(&["init", "--quiet"]);
        project.commit("the fixture");
        project
    }

    /// `git` with `arguments` in the project, which must pass; what it
    /// wrote.
    pub fn git(&self, arguments: &[&str]) -> String {
        let ran = Command::new("git")
            .args([
                "-c",
                "user.name=check",
                "-c",
                "user.email=check@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(arguments)
            .current_dir(&self.root)
            .output()
            .unwrap();
        assert!(
            ran.status.success(),
            "git {arguments:?}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
        String::from_utf8(ran.stdout).unwrap().trim().to_owned()
    }

    /// Every file of the project committed as `message`; the commit.
    pub fn commit(&self, message: &str) -> String {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// `name` written in the project as `text`.
    pub fn write(&self, name: &str, text: &str) {
        let file = self.root.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// What `name` in the project holds.
    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.root.join(name)).unwrap()
    }

    /// `name` first on the PATH as a script of `body`, which writes the
    /// words it was handed to `.tmp/<name>.args`, one run to a line.
    ///
    /// The script is written under a name nothing runs and copied into
    /// place by `cp`, so no handle this process holds is ever open on the
    /// file that runs: tests run on threads, and one that starts a process
    /// while another's handle is open hands that handle to its child,
    /// which Linux refuses to run a file under ("Text file busy").
    pub fn tool(&self, name: &str, body: &str) {
        let bin = self.root.join(".bin");
        let written = bin.join(format!(".{name}.sh"));
        let args = self.root.join(".tmp").join(format!("{name}.args"));
        std::fs::write(
            &written,
            format!("#!/bin/sh\necho \"$*\" >> '{}'\n{body}\n", args.display()),
        )
        .unwrap();
        let file = bin.join(name);
        let copied = Command::new("cp")
            .arg(&written)
            .arg(&file)
            .status()
            .unwrap();
        assert!(copied.success(), "cp could not place {name}");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The host's own `name` placed among the fakes, for a run whose PATH
    /// is the fakes' alone.
    pub fn link(&self, name: &str) {
        let found = std::env::split_paths(&host())
            .map(|directory| directory.join(name))
            .find(|file| file.is_file())
            .unwrap();
        std::os::unix::fs::symlink(found, self.root.join(".bin").join(name)).unwrap();
    }

    /// Each run of the fake `name`, the words it was handed.
    pub fn ran(&self, name: &str) -> Vec<String> {
        std::fs::read_to_string(self.root.join(".tmp").join(format!("{name}.args")))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// The command with `arguments`, in a job of `ci`, `NAME=value` pairs
    /// beside the PATH, whose fakes come before the host's own tools, and
    /// the directory of temporary files.
    pub fn run(&self, arguments: &[&str], ci: &[(&str, &str)]) -> Answer {
        let host = host();
        let path = std::env::join_paths(
            std::iter::once(self.root.join(".bin")).chain(std::env::split_paths(&host)),
        )
        .unwrap();
        self.run_on(&path.to_string_lossy(), arguments, ci)
    }

    /// The command with `arguments`, in a job of `ci`, on `path` alone.
    pub fn run_on(&self, path: &str, arguments: &[&str], ci: &[(&str, &str)]) -> Answer {
        let path = path.to_owned();
        let temporary = self.root.join(".tmp").display().to_string();
        let variables: Variables = ci
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .chain([("PATH".to_owned(), path), ("TMPDIR".to_owned(), temporary)])
            .collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(arguments, &variables, &self.root, &mut out, &mut err);
        Answer {
            code,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }
}

/// The PATH this process was started with.
fn host() -> std::ffi::OsString {
    std::env::vars_os()
        .find(|(name, _)| name == "PATH")
        .map(|(_, value)| value)
        .unwrap_or_default()
}
