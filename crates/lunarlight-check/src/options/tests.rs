use super::*;

fn smoke(typos: bool, workflows: bool, commands: &[&str]) -> Tier {
    Tier::Smoke(Smoke {
        typos,
        workflows,
        commands: commands
            .iter()
            .map(|command| (*command).to_owned())
            .collect(),
    })
}

#[test]
fn the_smoke_tier_alone_runs_every_check_against_the_kit_s_manifest() {
    assert_eq!(
        options(&["smoke"]),
        Ok(Options {
            manifest: None,
            sarif: None,
            tier: smoke(true, true, &[]),
        })
    );
    assert_eq!(smoke(true, true, &[]).name(), "smoke");
}

#[test]
fn every_option_is_read_and_every_word_after_the_dashes_is_a_command() {
    assert_eq!(
        options(&[
            "smoke",
            "--manifest",
            "kit/tools.json",
            "--sarif",
            "smoke.sarif",
            "--no-typos",
            "--no-workflows",
            "--",
            "cargo fmt --check",
            "--sarif",
        ]),
        Ok(Options {
            manifest: Some("kit/tools.json".to_owned()),
            sarif: Some("smoke.sarif".to_owned()),
            tier: smoke(false, false, &["cargo fmt --check", "--sarif"]),
        })
    );
    assert_eq!(
        options(&["smoke", "--no-workflows"]).map(|read| read.tier),
        Ok(smoke(true, false, &[]))
    );
}

#[test]
fn what_cannot_be_read_says_why_and_how_the_command_is_written() {
    assert_eq!(options::<&str>(&[]), Err(USAGE.to_owned()));
    for (arguments, why) in [
        (&["lint"][..], "`lint` is no tier this checks"),
        (&["smoke", "--manifest"], "--manifest names no file"),
        (&["smoke", "--sarif"], "--sarif names no file"),
        (&["smoke", "--typos"], "`--typos` is no option of `smoke`"),
        (
            &["smok"],
            "`smok` is no tier this checks; did you mean `smoke`?",
        ),
        (
            &["Smoke"],
            "`Smoke` is no tier this checks; did you mean `smoke`?",
        ),
        (
            &["smoke", "--no-typo"],
            "`--no-typo` is no option of `smoke`; did you mean `--no-typos`?",
        ),
        (
            &["smoke", "--sarf"],
            "`--sarf` is no option of `smoke`; did you mean `--sarif`?",
        ),
    ] {
        assert_eq!(options(arguments), Err(format!("{why}\n{USAGE}")));
    }
}
