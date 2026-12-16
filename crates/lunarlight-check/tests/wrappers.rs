//! The wrappers for a CI with no action of the kit's: each installs the
//! command released for its runner's machine, held to the SHA-256 it pins,
//! in the one form check-release.sh names the archive by, and every action
//! one runs is pinned by its commit.

#[cfg(test)]
mod wrappers {
    use std::path::Path;
    use std::process::Command;

    /// The repository's file `path`.
    fn read(path: &str) -> String {
        std::fs::read_to_string(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// The wrappers, by their files.
    const WRAPPERS: [&str; 2] = [
        "crates/lunarlight-check/wrappers/forgejo.yml",
        "crates/lunarlight-check/wrappers/gitlab.yml",
    ];

    /// The lines that install the command, as every wrapper writes them:
    /// on Linux on `x86_64`, the one system it is released for, and on any
    /// other a stop that says so.
    const INSTALL: [&str; 6] = [
        r#"if [ "$(uname -m)" != x86_64 ]; then echo "lunarlight-check is released for Linux on x86_64 alone" >&2; exit 1; fi"#,
        r#"archive="lunarlight-check-check-v${LUNARLIGHT_CHECK_VERSION}-x86_64-unknown-linux-musl.tar.gz""#,
        r#"curl -sSfL --proto '=https' -o "/tmp/${archive}" "https://github.com/nightworksio/lunarlight/releases/download/check-v${LUNARLIGHT_CHECK_VERSION}/${archive}""#,
        r#"echo "${LUNARLIGHT_CHECK_SHA256}  /tmp/${archive}" | sha256sum -c -"#,
        r#"tar -xzf "/tmp/${archive}" -C /tmp"#,
        "cp /tmp/lunarlight-check/lunarlight-check /usr/local/bin/",
    ];

    /// The lines of `wrapper` that are `wanted`, one after another, as a
    /// run block or a list of commands writes them.
    fn holds(wrapper: &str, wanted: &[&str]) {
        let text = read(wrapper);
        let lines: Vec<&str> = text
            .lines()
            .map(|line| line.trim().trim_start_matches("- ").trim_matches('\''))
            .collect();
        let start = lines
            .iter()
            .position(|line| *line == wanted[0])
            .unwrap_or_else(|| panic!("{wrapper} has no line {}", wanted[0]));
        assert_eq!(lines[start..start + wanted.len()], *wanted, "{wrapper}");
    }

    #[test]
    fn each_wrapper_installs_the_command_held_to_its_pin_in_one_form() {
        for wrapper in WRAPPERS {
            holds(wrapper, &INSTALL);
        }
    }

    /// The lines that choose the mutants job's base, as every wrapper
    /// writes them: BASE, or where it is none or all zeros, as on a
    /// branch's first push, where HEAD parts from the default branch.
    const BASE: [&str; 2] = [
        r#"base="${BASE:-0000000000000000000000000000000000000000}""#,
        r#"if [ "$base" = 0000000000000000000000000000000000000000 ]; then base="$(git merge-base HEAD "origin/${DEFAULT_BRANCH}" 2>/dev/null || { git fetch --quiet origin "$DEFAULT_BRANCH" && git merge-base HEAD FETCH_HEAD; })"; fi"#,
    ];

    /// `git` with `arguments` in `directory`, which must pass; what it
    /// wrote.
    fn git(directory: &Path, arguments: &[&str]) -> String {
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
                "-c",
                "init.defaultBranch=main",
            ])
            .args(arguments)
            .current_dir(directory)
            .output()
            .unwrap();
        assert!(ran.status.success(), "git {arguments:?}: {ran:?}");
        String::from_utf8(ran.stdout).unwrap().trim().to_owned()
    }

    /// The base the wrappers' lines choose in `directory` from `base`.
    fn chosen(directory: &Path, base: Option<&str>) -> String {
        let mut command = Command::new("sh");
        command
            .args([
                "-c",
                &format!("set -eu\n{}\n{}\necho \"$base\"", BASE[0], BASE[1]),
            ])
            .current_dir(directory)
            .env("DEFAULT_BRANCH", "main")
            .env_remove("BASE");
        if let Some(base) = base {
            command.env("BASE", base);
        }
        let ran = command.output().unwrap();
        assert!(ran.status.success(), "{ran:?}");
        String::from_utf8(ran.stdout).unwrap().trim().to_owned()
    }

    #[test]
    fn a_branch_s_first_push_takes_its_change_since_the_default_branch() {
        for wrapper in WRAPPERS {
            holds(wrapper, &BASE);
        }
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lunarlight-check-wrappers");
        let _ = std::fs::remove_dir_all(&root);
        let upstream = root.join("upstream");
        std::fs::create_dir_all(&upstream).unwrap();
        git(&upstream, &["init", "--quiet"]);
        git(
            &upstream,
            &["commit", "--quiet", "--allow-empty", "-m", "main"],
        );
        let parted = git(&upstream, &["rev-parse", "HEAD"]);
        git(&root, &["clone", "--quiet", "upstream", "clone"]);
        let clone = root.join("clone");
        git(&clone, &["switch", "--quiet", "-c", "feature"]);
        git(
            &clone,
            &["commit", "--quiet", "--allow-empty", "-m", "first"],
        );
        let first = git(&clone, &["rev-parse", "HEAD"]);
        git(
            &upstream,
            &["commit", "--quiet", "--allow-empty", "-m", "later"],
        );

        assert_eq!(chosen(&clone, Some(&"0".repeat(40))), parted);
        assert_eq!(chosen(&clone, None), parted);
        assert_eq!(chosen(&clone, Some(&first)), first);
        // A clone that has no ref of the default branch fetches it.
        git(&clone, &["update-ref", "-d", "refs/remotes/origin/main"]);
        assert_eq!(chosen(&clone, Some(&"0".repeat(40))), parted);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_archive_a_wrapper_installs_is_one_a_release_builds() {
        let script = read(".github/scripts/check-release.sh");
        assert!(
            script.contains(r#"archive="${out}/lunarlight-check-${tag}-${target}.tar.gz""#),
            "check-release.sh names its archive otherwise than the wrappers download it"
        );
        assert!(script.contains(r#"[[ -z "${DRY_RUN:-}" && "$tag" != "check-v${version}" ]]"#));
        let workflow = read(".github/workflows/check-release.yml");
        let targets: Vec<&str> = workflow
            .lines()
            .filter_map(|line| line.trim().strip_prefix("target: "))
            .collect();
        assert_eq!(targets, ["x86_64-unknown-linux-musl"]);
    }

    #[test]
    fn every_action_a_wrapper_runs_is_pinned_by_its_commit() {
        for wrapper in WRAPPERS {
            for line in read(wrapper).lines().filter(|line| line.contains("uses: ")) {
                let reference = line
                    .split_once('@')
                    .map(|(_, after)| after.split_whitespace().next().unwrap_or_default());
                assert!(
                    reference.is_some_and(|commit| commit.len() == 40
                        && commit.bytes().all(|byte| byte.is_ascii_hexdigit())),
                    "{wrapper}: {line}"
                );
            }
        }
    }
}
