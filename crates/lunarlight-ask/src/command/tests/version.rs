//! Versions read, compared and found in a bot's message, with no service
//! asked.

use lunarlight_version::MOST_MESSAGE_BYTES;
use serde_json::json;

use super::*;

/// The command run over a client that is never made.
fn said(arguments: &[&str], input: &str) -> Ran {
    let http = ScriptedHttp::default();
    let ran = ran_with(&http, arguments, &[], input);
    assert_eq!(ran.policy, None, "no client is made for a version");
    http.finish().unwrap();
    ran
}

#[test]
fn a_version_is_read_as_its_scheme_writes_it() {
    for (scheme, version, written, pre_release) in [
        ("semver", "1.0.0-rc.1", "1.0.0-rc.1", true),
        ("pep440", "v1.0-RC1", "1.0rc1", true),
        ("tag", "4.0.15-ls123", "4.0.15-ls123", false),
    ] {
        assert_eq!(
            said(&["version", "read", scheme, version], "").answer(),
            json!({ "scheme": scheme, "version": written, "pre_release": pre_release })
        );
    }
    let composer = said(&["version", "read", "composer", "1.0.0"], "").answer();
    assert_eq!(composer["scheme"], "composer");
}

#[test]
fn two_versions_are_compared_and_two_tags_by_their_form() {
    let compare = ["version", "compare", "semver", "1.2.0", "1.10.0"];
    assert_eq!(
        said(&compare, "").answer(),
        json!({ "scheme": "semver", "standing": "earlier", "step": "minor" })
    );
    let builds = ["version", "compare", "tag", "4.0.15-ls124", "4.0.15-ls123"];
    let untold = said(&builds, "").answer();
    assert_eq!(
        (&untold["standing"], &untold["step"]),
        (&"untellable".into(), &"build".into())
    );
    let formed = [&builds[..], &["--form", "{version}-ls{build}"][..]].concat();
    assert_eq!(said(&formed, "").answer()["standing"], "later");
    let prefixed = ["version", "compare", "tag", "V3.1.4", "V3.2.0"];
    let formed = [&prefixed[..], &["--form", "V{version}"][..]].concat();
    assert_eq!(
        said(&formed, "").answer(),
        json!({ "scheme": "tag", "standing": "earlier", "step": "minor" })
    );
}

#[test]
fn what_is_no_version_no_scheme_and_no_form_is_refused_by_its_kind() {
    for (arguments, kind) in [
        (&["version", "read", "semver", "1.2"][..], Some("syntax")),
        (&["version", "read", "calver", "1.2.3"][..], None),
        (
            &[
                "version", "compare", "tag", "1-ls1", "1-ls2", "--form", "ls",
            ][..],
            Some("no_version"),
        ),
        (
            &[
                "version",
                "compare",
                "tag",
                "1-ls1",
                "1-ls2",
                "--form",
                "ls{build}",
            ][..],
            Some("no_version"),
        ),
    ] {
        let problem = said(arguments, "").problem("ASK_USAGE");
        assert_eq!(problem.get("kind").and_then(Value::as_str), kind);
        assert_eq!(problem.get("said").is_some(), kind.is_some());
    }
}

#[test]
fn the_moves_of_a_bot_are_read_from_a_word_or_the_standard_input() {
    let title = "Bump serde from 1.0.1 to 1.1.0";
    let moved = json!({
        "group": null,
        "declared": null,
        "complete": true,
        "left_out": 0,
        "updates": [{
            "package": "serde",
            "from": "1.0.1",
            "to": "1.1.0",
            "step": "minor",
            "group": null,
            "dependency_type": null,
            "update_type": null,
            "evidence": "text",
        }],
    });
    assert_eq!(said(&["version", "bump", title], "").answer(), moved);
    assert_eq!(said(&["version", "bump", "-"], title).answer(), moved);
    // A scheme says of `4.0` what plain numbers do not: that it is none.
    let short = "Bump app from 3.9 to 4.0";
    let sized = said(&["version", "bump", short], "").answer();
    assert_eq!(sized["updates"][0]["step"], "major");
    let schemed = said(&["version", "bump", short, "--scheme", "semver"], "").answer();
    assert_eq!(schemed["updates"][0]["step"], Value::Null);
}

#[test]
fn a_message_no_bot_wrote_or_too_long_a_one_is_told() {
    said(&["version", "bump", "Fix the cart"], "").problem("ASK_MISSING");
    let long = "x".repeat(MOST_MESSAGE_BYTES + 1);
    said(&["version", "bump", "-"], &long).problem("ASK_USAGE");
}
