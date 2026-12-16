//! The wrappers for a CI with no action of the kit's: each installs the
//! command released for its runner's machine, held to the SHA-256 it pins,
//! in the one form check-release.sh names the archive by, and every action
//! one runs is pinned by its commit.

#[cfg(test)]
mod wrappers {
    /// The repository's file `path`.
    fn read(path: &str) -> String {
        std::fs::read_to_string(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// The wrappers, by their files.
    const WRAPPERS: [&str; 2] = [
        "crates/lunarlight-check/wrappers/forgejo.yml",
        "crates/lunarlight-check/wrappers/gitlab.yml",
    ];

    /// The lines that install the command, as every wrapper writes them.
    const INSTALL: [&str; 5] = [
        r#"archive="lunarlight-check-check-v${LUNARLIGHT_CHECK_VERSION}-$(uname -m)-unknown-linux-musl.tar.gz""#,
        r#"curl -sSfL --proto '=https' -o "/tmp/${archive}" "https://github.com/nightworksio/lunarlight/releases/download/check-v${LUNARLIGHT_CHECK_VERSION}/${archive}""#,
        r#"echo "${LUNARLIGHT_CHECK_SHA256}  /tmp/${archive}" | sha256sum -c -"#,
        r#"tar -xzf "/tmp/${archive}" -C /tmp"#,
        "cp /tmp/lunarlight-check/lunarlight-check /usr/local/bin/",
    ];

    #[test]
    fn each_wrapper_installs_the_command_held_to_its_pin_in_one_form() {
        for wrapper in WRAPPERS {
            let text = read(wrapper);
            let lines: Vec<&str> = text
                .lines()
                .map(|line| line.trim().trim_start_matches("- ").trim_matches('\''))
                .collect();
            let start = lines
                .iter()
                .position(|line| *line == INSTALL[0])
                .unwrap_or_else(|| panic!("{wrapper} names no archive as the others do"));
            assert_eq!(lines[start..start + INSTALL.len()], INSTALL, "{wrapper}");
        }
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
        for machine in ["x86_64", "aarch64"] {
            assert!(
                workflow.contains(&format!("target: {machine}-unknown-linux-musl")),
                "no release is built for a Linux runner on {machine}"
            );
        }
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
