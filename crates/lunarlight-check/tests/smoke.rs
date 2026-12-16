//! The command over a project of fake tools, in a fake CI: what each check
//! finds, where the report goes, and the code the run ends with.

#[cfg(test)]
mod smoke {
    use std::ffi::OsString;
    use std::io::{self, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use lunarlight_check::{UNREAD, USAGE, run};
    use lunarlight_ci::Variables;

    const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// A project with a directory of fake tools, which is its whole PATH.
    struct Project {
        root: PathBuf,
    }

    /// What a run answered.
    struct Answer {
        code: u8,
        out: String,
        err: String,
    }

    impl Project {
        /// A project in which every tool finds everything sound.
        fn sound(name: &str) -> Self {
            let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join("lunarlight-check")
                .join(name);
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("bin")).unwrap();
            std::fs::create_dir_all(root.join(".github/workflows")).unwrap();
            std::os::unix::fs::symlink("/bin/sh", root.join("bin/sh")).unwrap();
            std::fs::write(
                root.join("tools.json"),
                format!(
                    r#"{{"tools": {{"actionlint": {{"version": "1.7.12", "sha256": "{DIGEST}"}},
                               "zizmor": {{"version": "1.33.1", "sha256": "{DIGEST}"}}}}}}"#
                ),
            )
            .unwrap();
            let project = Self { root };
            // Each tool passes only where it is run in the project, with what
            // the kit hands it.
            project.tool("typos", "[ -f tools.json ] && [ $# -eq 0 ]");
            project.tool(
            "actionlint",
            r#"if [ "$1" = --version ]; then printf 'v1.7.12\nbuilt with go\n'; else [ $# -eq 0 ]; fi"#,
        );
            project.tool(
                "zizmor",
                r#"if [ "$1" = --version ]; then echo "zizmor 1.33.1"; else [ "$*" = . ]; fi"#,
            );
            project.tool(
                "git",
                r#"[ -f tools.json ] && [ "$*" = "ls-files -z *.sh" ] && printf 'a.sh\0b c.sh\0' && echo 'a warning' >&2"#,
            );
            project.tool(
            "shellcheck",
            r#"[ $# -eq 2 ] && [ "$1" = a.sh ] && [ "$2" = "b c.sh" ] || { echo "handed $*"; exit 1; }"#,
        );
            project
        }

        /// `name` on the PATH as a script of `body`.
        ///
        /// The script is written under a name nothing runs and copied into
        /// place by `cp`, so no handle this process holds is ever open on
        /// the file that runs: tests run on threads, and one that starts a
        /// process while another's handle is open hands that handle to its
        /// child, which Linux refuses to run a file under ("Text file busy").
        fn tool(&self, name: &str, body: &str) {
            let bin = self.root.join("bin");
            let written = bin.join(format!(".{name}.sh"));
            std::fs::write(&written, format!("#!/bin/sh\n{body}\n")).unwrap();
            let file = bin.join(name);
            let copied = std::process::Command::new("cp")
                .arg(&written)
                .arg(&file)
                .status()
                .unwrap();
            assert!(copied.success(), "cp could not place {name}");
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        /// `name` on the PATH no more. It is removed, never written, since
        /// `sh` is a link to the host's own.
        fn without(&self, name: &str) {
            std::fs::remove_file(self.root.join("bin").join(name)).unwrap();
        }

        fn file(&self, name: &str) -> PathBuf {
            self.root.join(name)
        }

        /// The command with `arguments` and the manifest, in a job of `ci`,
        /// `NAME=value` pairs beside the PATH.
        fn run(&self, arguments: &[&str], ci: &[(&str, &str)]) -> Answer {
            let path = self.root.join("bin");
            let variables: Variables = ci
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .chain([("PATH".to_owned(), path.display().to_string())])
                .collect();
            let mut arguments: Vec<&str> = arguments.to_vec();
            arguments.splice(1..1, ["--manifest", "tools.json"]);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = run(&arguments, &variables, &self.root, &mut out, &mut err);
            Answer {
                code,
                out: String::from_utf8(out).unwrap(),
                err: String::from_utf8(err).unwrap(),
            }
        }
    }

    const GITHUB: &[(&str, &str)] = &[("GITHUB_ACTIONS", "true")];

    #[test]
    fn a_sound_project_passes_every_check_and_reports_to_each_place() {
        let project = Project::sound("sound");
        let summary = project.file("summary.md");
        let summary_name = summary.display().to_string();
        let answer = project.run(
            &["smoke", "--sarif", "smoke.sarif", "--", "true"],
            &[
                ("GITHUB_ACTIONS", "true"),
                ("GITHUB_STEP_SUMMARY", &summary_name),
            ],
        );
        assert_eq!(
            (answer.code, answer.err.as_str()),
            (0, ""),
            "{}",
            answer.out
        );
        for found in [
            "typos finds no misspelling",
            "actionlint finds every workflow sound",
            "zizmor finds no weakness in the workflows",
            "shellcheck finds every script git tracks sound",
            "`true` passes",
        ] {
            assert!(answer.out.contains(found), "{found} in {}", answer.out);
        }
        let markdown = std::fs::read_to_string(&summary).unwrap();
        assert!(markdown.contains("lunarlight-check smoke"), "{markdown}");
        assert!(markdown.contains("Spelling"), "{markdown}");
        let sarif: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(project.file("smoke.sarif")).unwrap())
                .unwrap();
        assert_eq!(sarif["version"], "2.1.0");

        // A second run adds to the summary, as every step of a job does.
        project.run(
            &["smoke"],
            &[
                ("GITHUB_ACTIONS", "true"),
                ("GITHUB_STEP_SUMMARY", &summary_name),
            ],
        );
        let again = std::fs::read_to_string(&summary).unwrap();
        assert_eq!(
            again.matches("lunarlight-check smoke").count(),
            2 * markdown.matches("lunarlight-check smoke").count()
        );
    }

    #[test]
    fn each_tool_s_finding_fails_the_run_and_the_rest_still_run() {
        for (tool, said) in [
            ("typos", "typos finds a misspelling"),
            ("actionlint", "actionlint finds a fault in a workflow"),
            ("zizmor", "zizmor finds a weakness in a workflow"),
            ("shellcheck", "shellcheck finds a fault in a script"),
        ] {
            let project = Project::sound(&format!("finds-{tool}"));
            project.tool(
            tool,
            r#"if [ "$1" = --version ]; then echo "1.7.12 1.33.1"; else echo "it says so"; echo "and why" >&2; exit 1; fi"#,
        );
            let answer = project.run(&["smoke", "--", "true"], GITHUB);
            assert_eq!(answer.code, 1, "{tool}: {}", answer.out);
            assert!(answer.out.contains(said), "{said} in {}", answer.out);
            assert!(answer.out.contains("it says so"), "{}", answer.out);
            assert!(answer.out.contains("and why"), "{}", answer.out);
            assert!(answer.out.contains("`true` passes"), "{}", answer.out);
            assert!(answer.out.contains("::error"), "{}", answer.out);
        }
    }

    #[test]
    fn a_tool_that_is_not_the_version_pinned_fails_before_it_runs() {
        let project = Project::sound("unpinned");
        project.tool(
            "zizmor",
            r#"if [ "$1" = --version ]; then echo "zizmor 1.33.10"; else echo ran; fi"#,
        );
        let answer = project.run(&["smoke"], &[]);
        assert_eq!(answer.code, 1);
        assert!(
            answer
                .out
                .contains("the zizmor on the PATH says it is another version than the 1.33.1 the manifest pins"),
            "{}",
            answer.out
        );
        assert!(answer.out.contains("zizmor 1.33.10"), "{}", answer.out);
        assert!(!answer.out.contains("ran"), "{}", answer.out);
    }

    #[test]
    fn a_tool_on_no_directory_of_the_path_fails_its_check() {
        for (tool, said) in [
            ("typos", "typos is on no directory of the PATH"),
            ("actionlint", "actionlint is on no directory of the PATH"),
            ("git", "git is on no directory of the PATH"),
            ("shellcheck", "shellcheck is on no directory of the PATH"),
        ] {
            let project = Project::sound(&format!("without-{tool}"));
            project.without(tool);
            let answer = project.run(&["smoke"], &[]);
            assert_eq!(answer.code, 1, "{tool}");
            assert!(answer.out.contains(said), "{said} in {}", answer.out);
        }
        let project = Project::sound("without-sh");
        project.without("sh");
        let answer = project.run(
            &["smoke", "--no-typos", "--no-workflows", "--", "true"],
            &[],
        );
        assert_eq!(answer.code, 1);
        assert!(
            answer.out.contains("sh is on no directory of the PATH"),
            "{}",
            answer.out
        );
    }

    #[test]
    fn a_tool_that_cannot_be_started_fails_saying_why() {
        let project = Project::sound("unstartable");
        std::fs::set_permissions(
            project.file("bin/typos"),
            std::fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        let answer = project.run(&["smoke", "--no-workflows"], &[]);
        assert_eq!(answer.code, 1);
        assert!(
            answer.out.contains("could not be started"),
            "{}",
            answer.out
        );
    }

    #[test]
    fn the_scripts_are_those_git_tracks() {
        let project = Project::sound("no-scripts");
        project.tool("git", "true");
        let answer = project.run(&["smoke", "--no-typos"], &[]);
        assert_eq!(answer.code, 0, "{}", answer.out);
        assert!(
            answer.out.contains("git tracks no script"),
            "{}",
            answer.out
        );

        let project = Project::sound("no-repository");
        project.tool("git", "echo 'not a git repository' >&2; exit 128");
        let answer = project.run(&["smoke", "--no-typos"], &[]);
        assert_eq!(answer.code, 1);
        assert!(
            answer.out.contains("git cannot list the scripts it tracks"),
            "{}",
            answer.out
        );
        assert!(
            answer.out.contains("not a git repository"),
            "{}",
            answer.out
        );
    }

    #[test]
    fn the_project_s_commands_are_each_run_whatever_the_one_before_found() {
        let project = Project::sound("commands");
        let answer = project.run(
            &[
                "smoke",
                "--no-typos",
                "--no-workflows",
                "--",
                "echo broke; exit 3",
                "true",
            ],
            &[],
        );
        assert_eq!(answer.code, 1);
        assert!(
            answer.out.contains("`echo broke; exit 3` fails"),
            "{}",
            answer.out
        );
        assert!(answer.out.contains("broke"), "{}", answer.out);
        assert!(answer.out.contains("`true` passes"), "{}", answer.out);
        assert!(!answer.out.contains("typos"), "{}", answer.out);
        assert!(!answer.out.contains("actionlint"), "{}", answer.out);
        assert!(!answer.out.contains("shellcheck"), "{}", answer.out);
    }

    #[test]
    fn annotations_and_a_summary_are_written_only_where_a_ci_reads_them() {
        let project = Project::sound("elsewhere");
        project.tool("typos", "exit 1");
        let answer = project.run(&["smoke"], &[]);
        assert_eq!(answer.code, 1);
        assert!(!answer.out.contains("::error"), "{}", answer.out);

        let summary = project.file("gitlab.md");
        let summary_name = summary.display().to_string();
        let answer = project.run(
            &["smoke"],
            &[
                ("GITLAB_CI", "true"),
                ("GITHUB_STEP_SUMMARY", &summary_name),
            ],
        );
        assert_eq!(answer.code, 1);
        assert!(!answer.out.contains("::error"), "{}", answer.out);
        assert!(!summary.exists());

        for ci in ["FORGEJO_ACTIONS", "GITEA_ACTIONS"] {
            let answer = project.run(&["smoke"], &[(ci, "true")]);
            assert!(answer.out.contains("::error"), "{ci}: {}", answer.out);
        }
    }

    #[test]
    fn what_cannot_be_read_or_written_ends_the_run_with_its_own_code() {
        let project = Project::sound("unread");
        let mut variables: Variables = [("PATH", "")].into_iter().collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            run(&["lint"], &variables, &project.root, &mut out, &mut err),
            UNREAD
        );
        assert_eq!(
            String::from_utf8(err).unwrap(),
            format!("lunarlight-check: `lint` is no tier this checks\n{USAGE}\n")
        );
        assert_eq!(out, b"");

        let mut err = Vec::new();
        let code = run(
            &["smoke", "--manifest", "nowhere.json"],
            &variables,
            &project.root,
            &mut out,
            &mut err,
        );
        assert_eq!(code, UNREAD);
        assert!(
            String::from_utf8(err)
                .unwrap()
                .contains("nowhere.json cannot be read")
        );

        std::fs::write(project.file("broken.json"), "{}").unwrap();
        let mut err = Vec::new();
        let code = run(
            &["smoke", "--manifest", "broken.json"],
            &variables,
            &project.root,
            &mut out,
            &mut err,
        );
        assert_eq!(code, UNREAD);
        assert!(
            String::from_utf8(err)
                .unwrap()
                .contains("broken.json: the manifest has no `tools` object")
        );

        let answer = project.run(&["smoke", "--sarif", "nowhere/smoke.sarif"], &[]);
        assert_eq!(answer.code, UNREAD);
        assert!(
            answer.err.contains("smoke.sarif cannot be written"),
            "{}",
            answer.err
        );

        let directory = project.root.display().to_string();
        let answer = project.run(
            &["smoke"],
            &[
                ("GITHUB_ACTIONS", "true"),
                ("GITHUB_STEP_SUMMARY", &directory),
            ],
        );
        assert_eq!(answer.code, UNREAD);
        assert!(answer.err.contains("cannot be opened"), "{}", answer.err);

        variables = [("PATH", project.file("bin").display().to_string())]
            .into_iter()
            .collect();
        let mut err = Vec::new();
        let code = run(
            &["smoke", "--manifest", "tools.json"],
            &variables,
            &project.root,
            &mut Refusing,
            &mut err,
        );
        assert_eq!(code, UNREAD);
        assert!(
            String::from_utf8(err)
                .unwrap()
                .contains("the standard output cannot be written")
        );
    }

    #[test]
    fn the_kit_s_own_manifest_is_the_one_held_to_where_none_is_named() {
        let kit = lunarlight_check::Manifest::parse(lunarlight_check::KIT).unwrap();
        let project = Project::sound("kit-manifest");
        let path = project.file("bin").display().to_string();
        let variables: Variables = [("PATH", path.as_str())].into_iter().collect();
        for (zizmor, code) in [(kit.pin("zizmor").unwrap().version(), 0), ("0.0.1", 1)] {
            project.tool(
                "actionlint",
                &format!(
                    r#"if [ "$1" = --version ]; then echo {}; else [ $# -eq 0 ]; fi"#,
                    kit.pin("actionlint").unwrap().version()
                ),
            );
            project.tool(
                "zizmor",
                &format!(
                    r#"if [ "$1" = --version ]; then echo "zizmor {zizmor}"; else [ "$*" = . ]; fi"#
                ),
            );
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let answer = run(
                &["smoke", "--no-typos"],
                &variables,
                &project.root,
                &mut out,
                &mut err,
            );
            let out = String::from_utf8(out).unwrap();
            assert_eq!(answer, code, "{out}");
            assert_eq!(out.contains("another version than the"), code == 1, "{out}");
        }
    }

    /// A writer that takes nothing.
    struct Refusing;

    impl Write for Refusing {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("refused"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Where a run measured for coverage writes what it ran, which a run
    /// with nothing else of this process's environment still has to be told.
    fn profiled() -> impl Iterator<Item = (OsString, OsString)> {
        std::env::vars_os().filter(|(name, _)| name == "LLVM_PROFILE_FILE")
    }

    #[test]
    fn the_command_runs_over_its_own_arguments_environment_and_directory() {
        let project = Project::sound("command");
        let ran = Command::new(env!("CARGO_BIN_EXE_lunarlight-check"))
            .args(["smoke", "--manifest", "tools.json"])
            .current_dir(&project.root)
            .env_clear()
            .envs(profiled())
            .env("PATH", project.file("bin"))
            .output()
            .unwrap();
        assert_eq!(
            ran.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&ran.stdout)
        );
        assert!(String::from_utf8_lossy(&ran.stdout).contains("typos finds no misspelling"));

        let ran = Command::new(env!("CARGO_BIN_EXE_lunarlight-check"))
            .current_dir(&project.root)
            .env_clear()
            .envs(profiled())
            .output()
            .unwrap();
        assert_eq!(ran.status.code(), Some(i32::from(UNREAD)));
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            format!("lunarlight-check: {USAGE}\n")
        );
    }

    #[test]
    fn a_project_with_no_github_workflows_skips_their_readers() {
        let project = Project::sound("no-workflows");
        std::fs::remove_dir_all(project.file(".github")).unwrap();
        project.tool("actionlint", "echo ran; exit 3");
        project.tool("zizmor", "echo ran; exit 3");
        let answer = project.run(&["smoke"], &[]);
        assert_eq!(answer.code, 0, "{}", answer.out);
        assert_eq!(
            answer
                .out
                .matches("the project has no .github/workflows for it to read")
                .count(),
            2,
            "{}",
            answer.out
        );
        assert!(!answer.out.contains("ran"), "{}", answer.out);
    }
}
