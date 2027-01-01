//! `lunarlight-check cassettes`.

use crate::project::Project;

/// A cassette of one exchange, with `header` on its request and `body` as
/// its answer's one line of text.
fn cassette(header: &str, body: &str) -> String {
    let header = serde_json::Value::from(header);
    let body = serde_json::Value::from(body);
    format!(
        r#"{{"version": 1, "exchanges": [{{
  "request": {{"method": "GET", "url": "https://api.example/notes", "headers": [{header}],
               "body": {{"text": []}}}},
  "response": {{"status": 200, "headers": [], "body": {{"text": [{body}]}}}}
}}]}}"#
    )
}

/// Written in parts, so that no scanner of the repository takes the test
/// for a leak.
fn token() -> String {
    ["gh", "p_n0tAr3alT0k3nF0rAnyR3p0s1t0ry"].concat()
}

#[test]
fn a_cassette_with_no_secret_of_the_job_and_every_credential_masked_passes() {
    let project = Project::new("cassettes-clean");
    project.write(
        "tests/cassettes/notes.cassette",
        &cassette("Authorization: Bearer [REDACTED]", "[]"),
    );
    project.write(
        "tests/cassettes/deep/more.json",
        &cassette("Accept: */*", "[1]"),
    );
    let answer = project.run(
        &[
            "cassettes",
            "--secret-from",
            "API_TOKEN",
            "--",
            "tests/cassettes",
        ],
        &[("API_TOKEN", &token())],
    );
    assert_eq!(
        (answer.code, answer.err.as_str()),
        (0, ""),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("no cassette of the 2 below tests/cassettes holds a secret"),
        "{}",
        answer.out
    );
}

#[test]
fn a_secret_of_the_job_however_it_is_written_and_an_unmasked_header_fail_and_none_is_shown() {
    let project = Project::new("cassettes-leak");
    let token = token();
    // The token in the answer's body as Base64 writes it, which the gate
    // reads.
    let encoded = "Z2hwX24wdEFyM2FsVDBrM25GMHJBbnlSM3AwczF0MHJ5";
    project.write(
        "tests/cassettes/echo.cassette",
        &cassette("Accept: */*", encoded),
    );
    project.write(
        "tests/cassettes/login.cassette",
        &cassette("Authorization: Bearer unmasked-login", "[]"),
    );
    project.write("tests/cassettes/broken.json", "{\"version\": 7}");
    project.write("tests/cassettes/notes.txt", &token);
    let summary = project.root.join(".tmp").join("summary.md");
    let answer = project.run(
        &[
            "cassettes",
            "--sarif",
            "check.sarif",
            "--secret-from",
            "API_TOKEN",
            "--",
            "./tests/cassettes/",
        ],
        &[
            ("API_TOKEN", &token),
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_STEP_SUMMARY", &summary.display().to_string()),
        ],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    for place in [
        "3 places in the cassettes hold a secret, or cannot be read",
        "tests/cassettes/broken.json: is no cassette",
        "tests/cassettes/echo.cassette: holds the value of API_TOKEN",
        "tests/cassettes/login.cassette: exchange 0, a header of the request, Authorization, \
         holds a credential",
    ] {
        assert!(answer.out.contains(place), "{place}: {}", answer.out);
    }
    assert!(!answer.out.contains("notes.txt"), "{}", answer.out);
    let reports = [
        answer.out.clone(),
        std::fs::read_to_string(&summary).unwrap(),
        project.read("check.sarif"),
    ];
    for report in reports {
        assert!(!report.contains(&token), "{report}");
        assert!(!report.contains(encoded), "{report}");
        assert!(!report.contains("unmasked-login"), "{report}");
    }
}

#[test]
fn a_variable_that_holds_nothing_warns_and_an_empty_directory_is_skipped() {
    let project = Project::new("cassettes-unset");
    project.write(
        "tests/cassettes/notes.cassette",
        &cassette("Accept: */*", "[]"),
    );
    let answer = project.run(
        &[
            "cassettes",
            "--secret-from",
            "API_TOKEN",
            "--secret-from",
            "OTHER_TOKEN",
            "--",
            "tests/cassettes",
            "fixtures/none",
        ],
        &[("OTHER_TOKEN", "  ")],
    );
    assert_eq!(answer.code, 0, "{}", answer.out);
    for said in [
        "API_TOKEN, OTHER_TOKEN holds no secret that can be looked for",
        "git knows no .cassette or .json file below fixtures/none",
        "no cassette of the 1 below tests/cassettes holds a secret",
    ] {
        assert!(answer.out.contains(said), "{said}: {}", answer.out);
    }
}

#[test]
fn a_directory_git_cannot_list_fails() {
    let project = Project::new("cassettes-unlisted");
    let answer = project.run(&["cassettes", "--", "../elsewhere"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("git cannot list the project's cassettes"),
        "{}",
        answer.out
    );
}

#[test]
fn a_cassette_as_long_as_one_is_read_is_read_and_one_byte_longer_fails_unread() {
    let project = Project::new("cassettes-long");
    let most = 16 << 20;
    let held = cassette("Accept: */*", "[]");
    let padded = |length: usize| format!("{held}{}", " ".repeat(length - held.len()));
    project.write("tests/cassettes/long.cassette", &padded(most));
    let answer = project.run(&["cassettes", "--", "tests/cassettes"], &[]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    project.write("tests/cassettes/long.cassette", &padded(most + 1));
    let answer = project.run(&["cassettes", "--", "tests/cassettes"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    for said in [
        "1 place in a cassette holds a secret, or cannot be read",
        "tests/cassettes/long.cassette: is longer than the 16777216 bytes a cassette holds",
    ] {
        assert!(answer.out.contains(said), "{said}: {}", answer.out);
    }
}

#[test]
fn a_cassette_that_is_no_text_or_cannot_be_opened_fails_unread() {
    let project = Project::new("cassettes-unread");
    let directory = project.root.join("tests/cassettes");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("bytes.cassette"), [0xff, 0xfe, 0x00]).unwrap();
    std::os::unix::fs::symlink(directory.join("gone"), directory.join("gone.cassette")).unwrap();
    let answer = project.run(&["cassettes", "--", "tests/cassettes"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    for said in [
        "2 places in the cassettes hold a secret, or cannot be read",
        "tests/cassettes/bytes.cassette: is no text of UTF-8",
        "tests/cassettes/gone.cassette: cannot be read: ",
    ] {
        assert!(answer.out.contains(said), "{said}: {}", answer.out);
    }
}

#[test]
fn without_git_no_cassette_is_known() {
    let project = Project::new("cassettes-no-git");
    let bin = project.root.join(".bin").display().to_string();
    let answer = project.run_on(&bin, &["cassettes", "--", "tests/cassettes"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    for said in [
        "git is on no directory of the PATH",
        "The cassettes cannot be checked",
    ] {
        assert!(answer.out.contains(said), "{said}: {}", answer.out);
    }
}
