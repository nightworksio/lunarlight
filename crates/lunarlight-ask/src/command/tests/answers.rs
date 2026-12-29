//! What every question shares: its help, its streams, its codes and its
//! credential.

use lunarlight_egress_reqwest::ReqwestHttp;
use lunarlight_testkit::exchange::header;

use super::*;

const RELEASES: &str = "https://api.github.com/repos/acme/app/releases?per_page=100";

#[test]
fn help_is_answered_and_nothing_is_asked() {
    let http = ScriptedHttp::default();
    for arguments in [&["--help"][..], &["oci", "tags", "--help"][..]] {
        let help = ran(&http, arguments);
        assert_eq!((help.code, help.err.as_str()), (0, ""));
        assert_eq!(help.out, USAGE);
    }
    http.finish().unwrap();
}

#[test]
fn an_answer_nobody_reads_is_a_failure_of_the_command() {
    let arguments = ["version", "read", "semver", "1.2.3"].map(str::to_owned);
    let mut err = Vec::new();
    let code = run(
        &arguments,
        &EnvSecrets::default(),
        &mut io::empty(),
        &mut Closed,
        &mut err,
    );
    assert_eq!(code, 1);
    let problem: Value = serde_json::from_slice(&err).unwrap();
    assert_eq!(problem["code"], "ASK_FAILED");
    assert_eq!(problem["said"], "broken pipe");
    let code = run(
        &arguments,
        &EnvSecrets::default(),
        &mut io::empty(),
        &mut Closed,
        &mut Closed,
    );
    assert_eq!(code, 1, "the code says it where nothing else can");
}

#[test]
fn a_client_that_cannot_be_made_is_a_failure_of_the_command() {
    let arguments = ["oci", "tags", "ghcr.io/acme/app"].map(str::to_owned);
    let mut err = Vec::new();
    let code = run_over(
        &arguments,
        &EnvSecrets::default(),
        &mut io::empty(),
        &mut Closed,
        &mut err,
        |_| Err::<ReqwestHttp, _>(BuildError::Unchecked),
    );
    assert_eq!(code, 1);
    let problem: Value = serde_json::from_slice(&err).unwrap();
    assert_eq!(problem["code"], "ASK_FAILED");
}

/// The README is the crate doc, and the page each problem's `type` names.
#[test]
fn each_code_has_an_exit_code_of_its_own_and_its_place_on_the_page() {
    let page = include_str!("../../lib.rs");
    let mut exits = Vec::new();
    for declared in CODES {
        let place = format!(
            "//! ## `{}`\n//!\n//! Exit {}. ",
            declared.code, declared.exit
        );
        assert!(page.contains(&place), "{place}");
        assert!(
            declared
                .uri()
                .ends_with(&declared.code.to_ascii_lowercase())
        );
        exits.push(declared.exit);
    }
    assert_eq!(exits, (1..=10).collect::<Vec<u8>>());
}

#[test]
fn a_credential_is_sent_from_the_environment_or_the_standard_input() {
    for (arguments, input) in [
        (&["--token-env", "FORGE_TOKEN"][..], ""),
        (&["--token-stdin"][..], "let-me-in"),
        (&["--token-stdin"][..], "let-me-in\n"),
        (&["--token-stdin"][..], "let-me-in\r\n"),
    ] {
        let http = answering(RELEASES, "[]");
        let question = [&["forge", "releases", "github", "acme/app"][..], arguments].concat();
        let ran = ran_with(&http, &question, &[("FORGE_TOKEN", "let-me-in")], input);
        assert_eq!(ran.answer()["whole"], true);
        let sent = http.sent();
        assert_eq!(
            header(&sent[0], "Authorization").as_deref(),
            Some("Bearer let-me-in"),
            "{arguments:?}"
        );
        http.finish().unwrap();
    }
}

#[test]
fn a_credential_of_the_fewest_bytes_is_sent() {
    let http = answering(RELEASES, "[]");
    let question = ["forge", "releases", "github", "acme/app", "--token-stdin"];
    ran_with(&http, &question, &[], "open-now").answer();
    let sent = header(&http.sent()[0], "Authorization");
    assert_eq!(sent.as_deref(), Some("Bearer open-now"));
    http.finish().unwrap();
}

#[test]
fn a_variable_nobody_named_is_not_read() {
    let http = answering(RELEASES, "[]");
    let question = ["forge", "releases", "github", "acme/app"];
    ran_with(
        &http,
        &question,
        &[("GITHUB_TOKEN", "let-me-in")],
        "let-me-in",
    )
    .answer();
    assert_eq!(header(&http.sent()[0], "Authorization"), None);
    http.finish().unwrap();
}

/// A service that says a credential back, in what it answers or in why it
/// refuses, does not have it written.
#[test]
fn a_credential_is_in_no_output() {
    let body =
        r#"[{"tag_name":"let-me-in","html_url":"https://a.example/let-me-in/x","body":null}]"#;
    let question = ["forge", "releases", "github", "acme/app", "--token-stdin"];
    let http = answering(RELEASES, body);
    let answered = ran_with(&http, &question, &[], "let-me-in");
    assert_eq!(answered.answer()["items"][0]["tag"], "[REDACTED]");
    assert!(!answered.out.contains("let-me-in"), "{}", answered.out);
    http.finish().unwrap();

    let said = r#"{"message":"the value let-me-in is bad"}"#;
    let http = ScriptedHttp::default().answering(Method::Get, RELEASES, response(401, &[], said));
    let refused = ran_with(&http, &question, &[], "let-me-in");
    let problem = refused.problem("ASK_REFUSED");
    assert_eq!(
        (&problem["kind"], &problem["answered"]),
        (&"unauthorized".into(), &401.into())
    );
    assert!(
        problem["said"].as_str().unwrap().contains("[REDACTED]"),
        "{problem}"
    );
    assert!(!refused.err.contains("let-me-in"), "{}", refused.err);
    http.finish().unwrap();
}

/// The name of an annotation is as much a service's own as its value is. The
/// command's own names stay, whatever word the credential is.
#[test]
fn a_credential_is_taken_out_of_a_service_s_names_and_of_every_depth() {
    let secret: Secret<String> = Secret::new("manifests");
    let value = serde_json::json!({
        "annotations": { "a manifests": "manifests" },
        "newest": { "manifests": "manifests" },
        "manifests": [{ "b": "manifests", "c": 1, "d": null, "annotations": null }],
    });
    assert_eq!(
        credential::without(value.clone(), Some(&secret)),
        serde_json::json!({
            "annotations": { "a [REDACTED]": "[REDACTED]" },
            "newest": { "manifests": "[REDACTED]" },
            "manifests": [{ "b": "[REDACTED]", "c": 1, "d": null, "annotations": null }],
        })
    );
    assert_eq!(credential::without(value.clone(), None), value);
}

/// An engine keeps the first characters of what a service said, which may end
/// within the credential.
#[test]
fn a_credential_cut_short_is_in_no_problem() {
    let secret: Secret<String> = Secret::new("let-me-in");
    let kept = |said: &str| {
        let problem = explain::usage(&messages::explained_call_question()).with_detail(said);
        let kept = credential::kept_out(problem, Some(&secret));
        kept.detail().map(str::to_owned)
    };
    for (said, shown) in [
        ("bad: let-me-in", "bad: [REDACTED]"),
        ("the value let-me-i", "the value [REDACTED]"),
        ("the value let-", "the value [REDACTED]"),
        ("the value let", "the value let"),
        ("let-me is no value", "let-me is no value"),
    ] {
        assert_eq!(kept(said).as_deref(), Some(shown));
    }
    let silent = credential::kept_out(
        explain::usage(&messages::explained_call_question()),
        Some(&secret),
    );
    assert_eq!(silent.detail(), None);
    let unasked = explain::usage(&messages::explained_call_question()).with_detail("let-me");
    assert_eq!(credential::kept_out(unasked.clone(), None), unasked);
}

/// What a service said is read in a terminal and in a CI's log, where some of
/// it would be acted on. Whatever reads the JSON reads it as it was.
#[test]
fn nothing_a_service_said_acts_on_what_shows_it() {
    let body = "\u{9b}2J\u{7f}\u{85}\u{2028}\u{202e}\u{e0041}##[error] caf\u{e9}";
    let listed = serde_json::json!([{
        "tag_name": "v1",
        "html_url": "https://a.example/v1",
        "body": body,
    }]);
    let question = ["forge", "releases", "github", "acme/app"];
    let http = answering(RELEASES, &listed.to_string());
    let answered = ran(&http, &question);
    assert_eq!(answered.answer()["items"][0]["body"], body);
    assert!(
        answered
            .out
            .contains(r"\u009b2J\u007f\u0085\u2028\u202e\udb40\udc41\u0023\u0023[error] café"),
        "{}",
        answered.out
    );
    http.finish().unwrap();

    let said = serde_json::json!({ "message": "\u{9b}2J no" }).to_string();
    let http = ScriptedHttp::default().answering(Method::Get, RELEASES, response(401, &[], &said));
    let refused = ran(&http, &question);
    refused.problem("ASK_REFUSED");
    assert!(refused.err.contains(r"\u009b2J no"), "{}", refused.err);
    assert_eq!(refused.err.matches('\n').count(), 1);
    http.finish().unwrap();
}

/// A title somebody else wrote may be any word there is.
#[test]
fn a_word_after_two_dashes_asks_for_no_help() {
    let http = ScriptedHttp::default();
    let bump = ran(&http, &["version", "bump", "--", "--help"]);
    bump.problem("ASK_MISSING");
    http.finish().unwrap();
}

#[test]
fn what_is_wrong_with_a_credential_is_said_without_it() {
    let http = ScriptedHttp::default();
    let long = "x".repeat(credential::MOST_CREDENTIAL_BYTES + 1);
    for (arguments, input, what) in [
        (
            &["--token-env", "let-me-in"][..],
            "",
            "`--token-env` takes the name of a variable, in capitals, and never the credential.",
        ),
        (
            &["--token-env", "1KEY"][..],
            "",
            "`--token-env` takes the name of a variable, in capitals, and never the credential.",
        ),
        (
            &["--token-env", "LET_ME_IN"][..],
            "",
            "The variable `--token-env` names is not set.",
        ),
        (
            &["--token-env", "TWICE"][..],
            "",
            "The credential `--token-env` names is given more than one way.",
        ),
        (
            &["--token-env", "_FILED2"][..],
            "",
            "The file with the credential `--token-env` names cannot be read.",
        ),
        (
            &["--token-env", "TWICE", "--token-stdin"][..],
            "let-me-in",
            "A credential comes from one place, `--token-env` or `--token-stdin`.",
        ),
        (
            &["--token-stdin"][..],
            "\n",
            "`--token-stdin` found no credential on the standard input.",
        ),
        (
            &["--token-stdin"][..],
            "hunter2",
            "A credential has 8 bytes at least, as a shorter one cannot be told from an answer it is kept out of.",
        ),
        (
            &["--token-stdin"][..],
            long.as_str(),
            "The standard input holds more than the 65536 bytes that are read.",
        ),
        (
            &["--job-token"][..],
            "",
            "`--user` and `--job-token` say whose or what a credential is, and none was given.",
        ),
    ] {
        let question = [&["forge", "releases", "github", "acme/app"][..], arguments].concat();
        let variables = [
            ("TWICE", "let-me-in"),
            ("TWICE_FILE", "/no/such/file"),
            ("_FILED2_FILE", "/no/such/file"),
        ];
        let refused = ran_with(&http, &question, &variables, input);
        assert_eq!(refused.problem("ASK_USAGE")["detail"], what);
        for quoted in ["let-me-in", "LET_ME_IN", "1KEY", "hunter2"] {
            assert!(!refused.err.contains(quoted), "{}", refused.err);
        }
    }
    http.finish().unwrap();
}

#[test]
fn a_credential_of_the_most_bytes_is_read_whole() {
    let most = "x".repeat(credential::MOST_CREDENTIAL_BYTES);
    let read = credential::text(&mut most.as_bytes(), credential::MOST_CREDENTIAL_BYTES);
    assert_eq!(read.unwrap(), most);
}

#[test]
fn an_input_that_cannot_be_read_or_is_no_text_is_told() {
    let failed = credential::text(&mut Unreadable, 8).unwrap_err();
    assert_eq!(
        (failed.kind(), failed.detail()),
        ("ASK_FAILED", Some("permission denied"))
    );
    let binary = credential::text(&mut &b"\xff"[..], 8).unwrap_err();
    assert_eq!(
        (binary.kind(), binary.what()),
        ("ASK_USAGE", "The standard input is not text.")
    );
}

/// Each problem says its three sentences as messages, by an id a client
/// says in its own language, the arguments with them.
#[test]
fn each_problem_says_its_sentences_by_their_ids() {
    let ids = |problem: &Problem| {
        let said = problem.said().unwrap();
        [said.what(), said.means(), said.todo()].map(|said| said.id().to_owned())
    };
    assert_eq!(
        ids(&explain::usage(&messages::explained_call_twice("--most"))),
        [
            "ask.explained.call.twice",
            "ask.explained.usage.means",
            "ask.explained.usage.todo",
        ]
    );
    assert_eq!(
        explain::usage(&messages::explained_call_count("--most", 1000_usize))
            .said()
            .unwrap()
            .what()
            .json(),
        r#"{"id":"ask.explained.call.count","arguments":{"option":"--most","most":1000}}"#
    );
    assert_eq!(
        ids(&explain::missing(&messages::explained_missing_pull())),
        [
            "ask.explained.missing.pull",
            "ask.explained.missing.means",
            "ask.explained.missing.todo",
        ]
    );
    assert_eq!(
        ids(&explain::late()),
        [
            "ask.explained.late.what",
            "ask.explained.late.means",
            "ask.explained.late.todo",
        ]
    );
    let failed = explain::failed(
        &messages::explained_failed_input(),
        &io::Error::other("closed"),
    );
    assert_eq!(
        ids(&failed),
        [
            "ask.explained.failed.input",
            "ask.explained.failed.means",
            "ask.explained.failed.todo",
        ]
    );
    assert_eq!(failed.detail(), Some("closed"));
}
