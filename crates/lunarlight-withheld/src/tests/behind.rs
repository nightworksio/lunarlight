//! What follows the `?` of an address in a line of prose.

use super::withheld;

#[test]
fn a_query_without_a_parameter_is_read_as_a_fragment_is() {
    for (given, shown) in [
        ("?/tokens/given", "?/tokens/[REDACTED]"),
        ("?!/tokens/given/edit", "?!/tokens/[REDACTED]/edit"),
        ("?%2Ftokens%2Fgiven", "?%2Ftokens%2F[REDACTED]"),
        ("?/tokens/given#top", "?/tokens/[REDACTED]#top"),
        ("#/page?/tokens/given", "#/page?/tokens/[REDACTED]"),
        ("?0123456789abcdef0123456789abcdef", "?[REDACTED]"),
    ] {
        let shown = format!("said https://api.example/a{shown} twice");
        let said = withheld(&format!("said https://api.example/a{given} twice"));
        assert_eq!(said, shown);
        assert_eq!(withheld(&shown), shown);
    }
}

#[test]
fn a_question_mark_that_opens_nothing_of_a_credential_is_kept() {
    for kept in [
        "said https://api.example/a?page twice",
        "said https://api.example/a?tokens/given twice",
        "was it https://api.example/a? it was",
        // A line with no `:` or `=` in it is kept before any word is read.
        "was it /a?/tokens/given in a sentence, at 10:30",
    ] {
        assert_eq!(withheld(kept), kept);
    }
}

#[test]
fn a_key_behind_a_path_is_withheld_as_far_as_its_query_goes() {
    for (given, shown) in [
        ("GET /a?token%3Dgiven failed", "GET /a?[REDACTED] failed"),
        (
            "GET /a?page%3D2%26token%3Dgiven#top failed",
            "GET /a?[REDACTED]#top failed",
        ),
        (
            "GET /a?/b%3Ftoken%3Dgiven failed",
            "GET /a?[REDACTED] failed",
        ),
        (
            "GET api.example/a?0123456789abcdef0123456789abcdef at 10:30",
            "GET api.example/a?[REDACTED] at 10:30",
        ),
        (
            r#"{"path":"/a?token%3Dgiven"}"#,
            r#"{"path":"/a?[REDACTED]"}"#,
        ),
        (
            r#"{\"path\":\"/a?token%3Dgiven\"}"#,
            r#"{\"path\":\"/a?[REDACTED]\"}"#,
        ),
    ] {
        assert_eq!(withheld(given), shown);
        assert_eq!(withheld(shown), shown);
    }
}

#[test]
fn what_is_no_key_behind_a_path_is_kept_with_its_white_space() {
    for kept in [
        "was it /a?  it was",
        "GET /a?page%3D2  failed",
        "GET /a?/b/0123456789abcdef0123456789abcdef  failed",
        "GET /a?!/b/0123456789abcdef0123456789abcdef  failed",
        "why?token%3Dgiven  it said",
        r"read /\u200C?0123456789abcdef0123456789abcdef  in the source",
        r#"{"path":"/a?page","id":"0123456789abcdef0123456789abcdef"}"#,
    ] {
        assert_eq!(withheld(kept), kept);
    }
}
