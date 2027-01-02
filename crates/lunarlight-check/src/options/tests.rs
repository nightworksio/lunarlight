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
            code_quality: None,
            timeout: None,
            language: None,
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
            "--code-quality",
            "gl-code-quality.json",
            "--timeout",
            "3600",
            "--language",
            "nl",
            "--no-typos",
            "--no-workflows",
            "--",
            "cargo fmt --check",
            "--sarif",
        ]),
        Ok(Options {
            manifest: Some("kit/tools.json".to_owned()),
            sarif: Some("smoke.sarif".to_owned()),
            code_quality: Some("gl-code-quality.json".to_owned()),
            timeout: Some(Duration::from_secs(3600)),
            language: Some("nl".to_owned()),
            tier: smoke(false, false, &["cargo fmt --check", "--sarif"]),
        })
    );
    assert_eq!(
        options(&["smoke", "--no-workflows"]).map(|read| read.tier),
        Ok(smoke(true, false, &[]))
    );
}

#[test]
fn the_messages_tier_takes_its_options_and_the_directories_after_the_dashes() {
    let read = |words: &[&str]| options(words).map(|read| read.tier);
    assert_eq!(read(&["messages"]), Ok(Tier::Messages(Messages::default())));
    let asked = Tier::Messages(Messages {
        write: true,
        strict: true,
        since: Some("v1".to_owned()),
        directories: vec!["shop/messages".to_owned()],
    });
    assert_eq!(asked.name(), "messages");
    assert_eq!(
        read(&[
            "messages",
            "--write",
            "--strict",
            "--since",
            "v1",
            "--",
            "shop/messages"
        ]),
        Ok(asked)
    );
    let one = |write, strict| {
        Tier::Messages(Messages {
            write,
            strict,
            ..Messages::default()
        })
    };
    assert_eq!(read(&["messages", "--write"]), Ok(one(true, false)));
    assert_eq!(read(&["messages", "--strict"]), Ok(one(false, true)));
    assert_eq!(
        read(&["messages", "--writ"]),
        Err(OptionsError::UnknownOption {
            tier: "messages",
            option: "--writ".to_owned(),
            meant: Some("--write"),
        })
    );
}

#[test]
fn no_tier_is_said_to_be_none() {
    let none = options::<&str>(&[]).unwrap_err();
    assert_eq!(
        (none.kind(), none.to_string().as_str()),
        ("no_tier", "no tier is named")
    );
}

#[test]
fn what_cannot_be_read_says_why() {
    for (arguments, why) in [
        (&["lint"][..], "`lint` is no tier this checks"),
        (&["smoke", "--manifest"], "--manifest names no file"),
        (&["smoke", "--sarif"], "--sarif names no file"),
        (&["smoke", "--code-quality"], "--code-quality names no file"),
        (&["smoke", "--timeout"], "--timeout names no number"),
        (&["smoke", "--language"], "--language names no language"),
        (
            &["test", "--timeout", "0"],
            "`0` is no number of seconds: it is a whole number above nought",
        ),
        (
            &["test", "--timeout", "-1"],
            "`-1` is no number of seconds: it is a whole number above nought",
        ),
        (&["secrets", "--log-opts"], "--log-opts names no commits"),
        (&["vectors", "--runner"], "--runner names no command"),
        (&["vectors", "--directory"], "--directory names no file"),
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
        (&["test", "--"], "`--` hands `test` no command"),
        (&["coverage", "--"], "`--` hands `coverage` no command"),
        (&["coverage", "--floor"], "--floor names no share"),
        (
            &["coverage", "--floor", "101"],
            "`101` is no floor: it is a share in percent from 0 to 100",
        ),
        (
            &["coverage", "--floor", "most"],
            "`most` is no floor: it is a share in percent from 0 to 100",
        ),
        (&["coverage", "--report"], "--report names no file"),
        (&["mutants", "--base"], "--base names no commit"),
        (&["fuzz", "--base"], "--base names no commit"),
        (&["messages", "--since"], "--since names no commit"),
        (
            &["messages", "--since", "--output=x"],
            "`--output=x` is no commit: a commit's name does not start with `-`",
        ),
        (
            &["mutants", "--base", "--output=/tmp/x"],
            "`--output=/tmp/x` is no commit: a commit's name does not start with `-`",
        ),
        (
            &["fuzz", "--base", "-"],
            "`-` is no commit: a commit's name does not start with `-`",
        ),
        (&["fuzz", "--seconds"], "--seconds names no number"),
        (
            &["fuzz", "--seconds", "0"],
            "`0` is no number of seconds: it is a whole number above nought",
        ),
        (
            &["fuzz", "--seconds", "a minute"],
            "`a minute` is no number of seconds: it is a whole number above nought",
        ),
        (&["fuzz", "--", "add_sum"], "`fuzz` takes no command"),
        (&["mutants", "--"], "`--` hands `mutants` no command"),
        (
            &["supply-chain", "--", "true"],
            "`supply-chain` takes no command",
        ),
        (
            &["supply-chain", "--base", "main"],
            "`--base` is no option of `supply-chain`",
        ),
        (
            &["supply-chian"],
            "`supply-chian` is no tier this checks; did you mean `supply-chain`?",
        ),
        (
            &["coverage", "--floors", "90"],
            "`--floors` is no option of `coverage`; did you mean `--floor`?",
        ),
        (
            &["test", "--no-typos"],
            "`--no-typos` is no option of `test`",
        ),
        (
            &["smoke", "--sarf"],
            "`--sarf` is no option of `smoke`; did you mean `--sarif`?",
        ),
    ] {
        assert_eq!(options(arguments).unwrap_err().to_string(), why);
    }
}

/// Each tier offers its own options where one is misspelt, and `vectors`
/// and `install` are refused without the words they need.
#[test]
fn a_tier_offers_its_own_options_and_is_refused_without_its_words() {
    for (arguments, why) in [
        (
            &["mutants", "--bas"][..],
            "`--bas` is no option of `mutants`; did you mean `--base`?",
        ),
        (
            &["fuzz", "--second"],
            "`--second` is no option of `fuzz`; did you mean `--seconds`?",
        ),
        (
            &["secrets", "--log-opt"],
            "`--log-opt` is no option of `secrets`; did you mean `--log-opts`?",
        ),
        (
            &["vectors", "--runer"],
            "`--runer` is no option of `vectors`; did you mean `--runner`?",
        ),
        (&["vectors", "--", "add"], "`vectors` is handed no --runner"),
        (
            &["vectors", "--runner", "./run"],
            "`vectors` is handed no component after `--`",
        ),
        (&["install"], "`install` is handed no tool after `--`"),
    ] {
        assert_eq!(options(arguments).unwrap_err().to_string(), why);
    }
}

#[test]
fn the_test_tier_runs_the_kit_s_suite_or_the_project_s_commands() {
    assert_eq!(
        options(&["test"]).map(|read| read.tier),
        Ok(Tier::Test(Test {
            commands: vec![crate::SUITE.to_owned()]
        }))
    );
    let read = options(&[
        "test",
        "--sarif",
        "test.sarif",
        "--",
        "make check",
        "--sarif",
    ])
    .unwrap();
    assert_eq!(read.tier.name(), "test");
    assert_eq!(read.sarif.as_deref(), Some("test.sarif"));
    assert_eq!(
        read.tier,
        Tier::Test(Test {
            commands: vec!["make check".to_owned(), "--sarif".to_owned()]
        })
    );
}

#[test]
fn the_coverage_tier_reads_its_floor_report_and_commands() {
    assert_eq!(
        options(&["coverage"]).map(|read| read.tier),
        Ok(Tier::Coverage(Coverage::default()))
    );
    let read = options(&[
        "coverage",
        "--floor",
        "92.5",
        "--report",
        "out/lcov.info",
        "--",
        "just coverage",
    ])
    .unwrap();
    assert_eq!(read.tier.name(), "coverage");
    assert_eq!(
        read.tier,
        Tier::Coverage(Coverage {
            floor: "92.5".to_owned(),
            report: "out/lcov.info".to_owned(),
            commands: vec!["just coverage".to_owned()],
        })
    );
    assert_eq!(
        Coverage::default(),
        Coverage {
            floor: "100".to_owned(),
            report: "lcov.info".to_owned(),
            commands: Vec::new(),
        }
    );
}

#[test]
fn the_mutants_tier_reads_its_base_and_its_one_command() {
    assert_eq!(
        options(&["mutants"]).map(|read| read.tier),
        Ok(Tier::Mutants(Mutants {
            base: None,
            command: crate::MUTATE
                .iter()
                .map(|word| (*word).to_owned())
                .collect(),
        }))
    );
    let read = options(&[
        "mutants",
        "--base",
        "origin/main",
        "--",
        "cargo",
        "mutants",
        "-p",
        "add",
    ])
    .unwrap();
    assert_eq!(read.tier.name(), "mutants");
    assert_eq!(
        read.tier,
        Tier::Mutants(Mutants {
            base: Some("origin/main".to_owned()),
            command: ["cargo", "mutants", "-p", "add"]
                .map(str::to_owned)
                .to_vec(),
        })
    );
}

#[test]
fn the_supply_chain_tier_takes_the_common_options_alone() {
    let read = options(&["supply-chain", "--sarif", "supply.sarif"]).unwrap();
    assert_eq!(read.tier, Tier::SupplyChain);
    assert_eq!(read.tier.name(), "supply-chain");
    assert_eq!(read.sarif.as_deref(), Some("supply.sarif"));
}

#[test]
fn the_secrets_tier_reads_every_commit_or_those_named() {
    assert_eq!(
        options(&["secrets"]).map(|read| read.tier),
        Ok(Tier::History(History { log_opts: None }))
    );
    let read = options(&["secrets", "--log-opts", "origin/main..HEAD"]).unwrap();
    assert_eq!(read.tier.name(), "secrets");
    assert_eq!(
        read.tier,
        Tier::History(History {
            log_opts: Some("origin/main..HEAD".to_owned())
        })
    );
}

#[test]
fn the_vectors_tier_reads_its_runner_directory_and_components() {
    let read = options(&[
        "vectors",
        "--runner",
        "cargo run --example vectors --",
        "--",
        "add",
        "sub",
    ])
    .unwrap();
    assert_eq!(read.tier.name(), "vectors");
    assert_eq!(
        read.tier,
        Tier::Vectors(Vectors {
            runner: Some("cargo run --example vectors --".to_owned()),
            directory: "vectors".to_owned(),
            components: vec!["add".to_owned(), "sub".to_owned()],
        })
    );
    let read = options(&[
        "vectors",
        "--directory",
        "kit/vectors",
        "--runner",
        "./run",
        "--",
        "add",
    ])
    .unwrap();
    assert_eq!(
        read.tier,
        Tier::Vectors(Vectors {
            runner: Some("./run".to_owned()),
            directory: "kit/vectors".to_owned(),
            components: vec!["add".to_owned()],
        })
    );
}

#[test]
fn install_reads_its_tools() {
    let read = options(&["install", "--", "typos", "gitleaks"]).unwrap();
    assert_eq!(read.tier.name(), "install");
    assert_eq!(
        read.tier,
        Tier::Install(Install {
            tools: vec!["typos".to_owned(), "gitleaks".to_owned()]
        })
    );
}

#[test]
fn the_fuzz_tier_reads_its_seconds_and_base() {
    assert_eq!(
        options(&["fuzz"]).map(|read| read.tier),
        Ok(Tier::Fuzz(Fuzz {
            seconds: "60".to_owned(),
            base: None
        }))
    );
    let read = options(&["fuzz", "--seconds", "300", "--base", "origin/main"]).unwrap();
    assert_eq!(read.tier.name(), "fuzz");
    assert_eq!(
        read.tier,
        Tier::Fuzz(Fuzz {
            seconds: "300".to_owned(),
            base: Some("origin/main".to_owned())
        })
    );
}

#[test]
fn the_cassettes_tier_reads_the_variables_of_its_secrets_and_its_directories() {
    let read = options(&[
        "cassettes",
        "--secret-from",
        "API_TOKEN",
        "--secret-from",
        "_KEY2",
        "--",
        "tests/cassettes",
        "fixtures",
    ])
    .unwrap();
    assert_eq!(read.tier.name(), "cassettes");
    assert_eq!(
        read.tier,
        Tier::Cassettes(Cassettes {
            variables: vec!["API_TOKEN".to_owned(), "_KEY2".to_owned()],
            directories: vec!["tests/cassettes".to_owned(), "fixtures".to_owned()],
        })
    );
    assert_eq!(
        options(&["cassettes", "--", "tests"]).map(|read| read.tier),
        Ok(Tier::Cassettes(Cassettes {
            variables: Vec::new(),
            directories: vec!["tests".to_owned()],
        }))
    );
    let no_name = "--secret-from names no variable: a name is a letter or `_`, then letters, \
                   digits and `_`; the secret is handed to the job, and its variable named here";
    for (arguments, why) in [
        (
            &["cassettes"][..],
            "`cassettes` is handed no directory after `--`",
        ),
        (
            &["cassettes", "--secret-from", "TOKEN"],
            "`cassettes` is handed no directory after `--`",
        ),
        (&["cassettes", "--"], "`--` hands `cassettes` no command"),
        (
            &["cassettes", "--secret-from"],
            "--secret-from names no variable",
        ),
        (&["cassettes", "--secret-from", ""], no_name),
        (&["cassettes", "--secret-from", "1TOKEN"], no_name),
        (&["cassettes", "--secret-from", "TO-KEN"], no_name),
        (&["cassettes", "--secret-from", "ghp_a+b/c="], no_name),
        (
            &["cassettes", "--secret-form", "TOKEN"],
            "`--secret-form` is no option of `cassettes`; did you mean `--secret-from`?",
        ),
    ] {
        let refused = options(arguments).unwrap_err();
        assert_eq!(refused.to_string(), why, "{arguments:?}");
        assert!(
            !format!("{refused:?}").contains("a+b"),
            "the word is not held"
        );
    }
}

#[test]
fn each_reason_has_a_kind_of_its_own() {
    for (arguments, kind) in [
        (&["lint"][..], "unknown_tier"),
        (&["smoke", "--typos"], "unknown_option"),
        (&["smoke", "--sarif"], "no_value"),
        (&["fuzz", "--base", "-"], "not_a_commit"),
        (&["fuzz", "--seconds", "0"], "not_seconds"),
        (&["coverage", "--floor", "101"], "not_a_floor"),
        (&["cassettes", "--secret-from", "1"], "not_a_variable"),
        (&["test", "--"], "no_command"),
        (&["fuzz", "--", "add"], "takes_no_command"),
        (&["install"], "lacks"),
    ] {
        assert_eq!(options(arguments).unwrap_err().kind(), kind);
    }
}
