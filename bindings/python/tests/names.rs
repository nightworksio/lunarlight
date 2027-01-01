//! The extension hands over what the bridge has: each function of the
//! bridge's is called by the glue of its module, read from the sources of
//! the two.
//!
//! A function the bridge gains is missed here until the glue has it, or
//! until `APART` says why it has not, and a file the bridge gains until it is
//! among the sources.

#[cfg(test)]
mod held {
    use std::collections::BTreeSet;

    /// A file's path from here, and its text.
    type Source = (&'static str, &'static str);

    /// Each file named, with its text as it is built with.
    macro_rules! texts {
        ($($path:literal),+ $(,)?) => {
            &[$(($path, include_str!($path))),+]
        };
    }

    /// The bridge's root, which declares its modules.
    const ROOT: &str = include_str!("../../bridge/src/lib.rs");

    /// Each module of the bridge, its sources, and the glue that calls it. A
    /// secret's handle is made where a package's secrets are read, and told
    /// the time by the clock.
    const MODULES: &[(&str, &[Source], &[Source])] = &[
        (
            "cassette",
            texts!["../../bridge/src/cassette.rs",],
            texts!["../src/cassette.rs",],
        ),
        (
            "cloudevents",
            texts!["../../bridge/src/cloudevents.rs",],
            texts!["../src/cloudevents.rs",],
        ),
        (
            "doctor",
            texts!["../../bridge/src/doctor.rs",],
            texts!["../src/doctor.rs",],
        ),
        (
            "egress",
            texts!["../../bridge/src/egress.rs",],
            texts!["../src/egress.rs",],
        ),
        (
            "hls",
            texts!["../../bridge/src/hls.rs",],
            texts!["../src/hls.rs",],
        ),
        (
            "http",
            texts!["../../bridge/src/http.rs",],
            texts!["../src/http.rs",],
        ),
        (
            "locale",
            texts!["../../bridge/src/locale.rs",],
            texts!["../src/locale.rs",],
        ),
        (
            "messageformat",
            texts![
                "../../bridge/src/messageformat.rs",
                "../../bridge/src/messageformat/pseudo_written.rs",
            ],
            texts!["../src/messageformat.rs",],
        ),
        (
            "openid",
            texts!["../../bridge/src/openid.rs",],
            texts!["../src/openid.rs",],
        ),
        (
            "problem",
            texts!["../../bridge/src/problem.rs",],
            texts!["../src/problem.rs",],
        ),
        (
            "redact",
            texts![
                "../../bridge/src/redact.rs",
                "../../bridge/src/redact/keys.rs",
                "../../bridge/src/redact/reference.rs",
                "../../bridge/src/redact/refused.rs",
                "../../bridge/src/redact/spelling.rs",
                "../../bridge/src/redact/timed.rs",
                "../../bridge/src/redact/told.rs",
            ],
            texts![
                "../src/clock.rs",
                "../src/redact.rs",
                "../src/redact/asked.rs",
            ],
        ),
        (
            "schedule",
            texts!["../../bridge/src/schedule.rs",],
            texts!["../src/schedule.rs",],
        ),
        (
            "secret",
            texts!["../../bridge/src/secret.rs",],
            texts![
                "../src/redact/asked.rs",
                "../src/secret.rs",
                "../src/secrets.rs",
                "../src/token.rs",
            ],
        ),
        (
            "session",
            texts!["../../bridge/src/session.rs",],
            texts!["../src/session.rs",],
        ),
        (
            "statement",
            texts!["../../bridge/src/statement.rs",],
            texts!["../src/statement.rs",],
        ),
        (
            "token",
            texts!["../../bridge/src/token.rs",],
            texts!["../src/token.rs",],
        ),
        (
            "trace",
            texts![
                "../../bridge/src/trace/export.rs",
                "../../bridge/src/trace/logger.rs",
                "../../bridge/src/trace/meter.rs",
                "../../bridge/src/trace/mod.rs",
                "../../bridge/src/trace/tracer.rs",
            ],
            texts!["../src/trace.rs",],
        ),
        (
            "webauthn",
            texts!["../../bridge/src/webauthn.rs",],
            texts!["../src/webauthn.rs",],
        ),
        (
            "webhook",
            texts![
                "../../bridge/src/webhook.rs",
                "../../bridge/src/webhook/bot_framework.rs",
                "../../bridge/src/webhook/sign.rs",
            ],
            texts!["../src/webhook.rs",],
        ),
    ];

    /// Why no failure is made through the extension.
    const FAILURE: &str = "a refusal is an exception the package makes itself, of its kind";

    /// Why nothing of a secret is asked of its handle.
    const OWN: &str = "the package's `Secret` is a value of Python's own, which keeps this itself";

    /// Why a host's list crosses as no JSON.
    const LIST: &str = "a list of texts crosses as one: `hosts` and `bound_to`";

    /// The functions of the bridge no glue calls, each with why.
    const APART: &[(&str, &str, &str)] = &[
        ("cloudevents", "judged", "it is `each`, as JSON"),
        ("openid", "refused", FAILURE),
        ("openid", "timing", FAILURE),
        (
            "redact",
            "is_marker",
            "a value crosses whole, as JSON, and no part of it is asked about",
        ),
        ("redact", "refused", FAILURE),
        (
            "redact",
            "timed",
            "the engine calls nothing of Python's: `told` is the clock",
        ),
        ("secret", "bound", OWN),
        ("secret", "bound_to_listed", LIST),
        ("secret", "bound_written", OWN),
        (
            "secret",
            "into_parts",
            "an answer's JSON and its secrets are read apart",
        ),
        ("secret", "listed", LIST),
        ("secret", "name", OWN),
        ("secret", "redacted", OWN),
        ("secret", "same", OWN),
        ("secret", "with_expires", OWN),
        ("secret", "with_expires_if", OWN),
        (
            "webhook",
            "bot_framework_cloud",
            "`check_bot_framework` refuses a cloud there is not",
        ),
        (
            "webhook",
            "check_private_key",
            "`sign` reads the key it is handed",
        ),
        ("webhook", "refused", FAILURE),
        ("webhook", "refused_to_sign", FAILURE),
        ("webhook", "timing", FAILURE),
    ];

    /// The code of `text`: its lines but for those that are comments.
    fn code(text: &str) -> String {
        let lines = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"));
        lines.flat_map(|line| [line, "\n"]).collect()
    }

    /// Whether `c` is part of a name.
    fn in_name(c: char) -> bool {
        c == '_' || c.is_ascii_alphanumeric()
    }

    /// The names that follow `opening` at the start of a line of `code`.
    fn following<'a>(code: &'a str, opening: &str) -> BTreeSet<&'a str> {
        let rests = code
            .lines()
            .filter_map(|line| line.trim().strip_prefix(opening));
        rests
            .filter_map(|rest| rest.split(|c: char| !in_name(c)).next())
            .collect()
    }

    /// Whether `code` names the function `name` of something, by its path or
    /// as a method, or calls it by its name alone. The glue's own functions
    /// bear the bridge's names, and one it declares is no call.
    fn calls(code: &str, name: &str) -> bool {
        code.match_indices(name).any(|(at, _)| {
            let (before, rest) = code.split_at(at);
            let after = &rest[name.len()..];
            let whole = !before.ends_with(in_name) && !after.starts_with(in_name);
            let of = before.ends_with("::") || before.ends_with('.');
            whole && (of || (after.starts_with('(') && !before.ends_with("fn ")))
        })
    }

    #[test]
    fn every_module_and_every_file_of_the_bridge_is_read() {
        let named: BTreeSet<&str> = MODULES.iter().map(|(module, _, _)| *module).collect();
        assert_eq!(named, following(&code(ROOT), "pub mod "));
        for (module, sources, _) in MODULES {
            for (path, text) in *sources {
                // The files below `a.rs` and `a/mod.rs` are both in `a`.
                let below = path.trim_end_matches(".rs").trim_end_matches("/mod");
                let text = code(text);
                for (opening, apart) in [("mod ", "tests"), ("pub mod ", "written")] {
                    // `redact`'s `written` writes the rules another binding of
                    // Rust's lends, which are JSON here.
                    for child in following(&text, opening) {
                        let file = format!("{below}/{child}.rs");
                        assert!(
                            child == apart || sources.iter().any(|(path, _)| *path == file),
                            "{file} is a source of {module}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_function_of_the_bridge_is_called_or_has_a_reason_not_to_be() {
        let mut uncalled = BTreeSet::new();
        for (module, sources, glue) in MODULES {
            let glue: String = glue.iter().map(|(_, text)| code(text)).collect();
            let bridge: String = sources.iter().map(|(_, text)| code(text)).collect();
            let mut offered = following(&bridge, "pub fn ");
            offered.extend(following(&bridge, "pub const fn "));
            assert!(!offered.is_empty(), "{module} has functions");
            let missed = offered.into_iter().filter(|name| !calls(&glue, name));
            uncalled.extend(missed.map(|name| (*module, name.to_owned())));
        }
        let apart: BTreeSet<(&str, String)> = APART
            .iter()
            .map(|(module, name, _)| (*module, (*name).to_owned()))
            .collect();
        assert_eq!(uncalled, apart, "what no glue calls is in APART, with why");
    }
}
