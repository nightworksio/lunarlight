//! The C ABI hands over what the bridge has: each function of the bridge's
//! is called by the glue of its module, read from the sources of the two.
//!
//! A function the bridge gains, or a module, is missed here until the glue
//! has it, or until [`APART`] says why it has not.

#[cfg(test)]
mod held {
    use std::collections::BTreeSet;

    use lunarlight_testkit::vectors::files;

    /// The bridge's sources, and this crate's.
    const BRIDGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../bridge/src");
    const GLUE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src");

    /// The functions of the bridge no glue calls, each with why.
    const APART: &[(&str, &str, &str)] = &[
        ("cloudevents", "judged", "it is `each`, as JSON"),
        (
            "redact",
            "is_marker",
            "a value crosses whole, as JSON, and no part of it is asked about",
        ),
        (
            "redact",
            "timed",
            "the library calls nothing of its host's: `told` is the clock",
        ),
        ("secret", "bound", "it is `bound_written`, as JSON"),
        ("secret", "bound_to", "it is `bound_to_listed`, of JSON"),
        ("secret", "hosts", "it is `listed`, of JSON"),
        ("secret", "json", "an answer is taken apart: `into_parts`"),
        (
            "secret",
            "lent",
            "a list of handles is read as `boundary!` reads one",
        ),
        ("secret", "of_text", "a value is lent as bytes: `new`"),
        ("secret", "owned", "a value is lent, and copied: `new`"),
        (
            "secret",
            "secrets",
            "an answer is taken apart: `into_parts`",
        ),
        (
            "secret",
            "with_expires_if",
            "it is `with_expires`, or no call",
        ),
        (
            "webhook",
            "check_private_key",
            "`sign` reads the key it is lent",
        ),
    ];

    /// The words and the signs of the code of `module` under `directory`,
    /// with no comment and no test among them. `redact`'s `written` writes the
    /// rules another binding of Rust's lends, which are JSON here.
    fn code(directory: &str, module: &str) -> Vec<String> {
        let mut code = Vec::new();
        for (path, bytes) in files(directory).unwrap() {
            let apart = path == "redact/written.rs" || path.ends_with("tests.rs");
            if apart || path.split(['/', '.']).next() != Some(module) {
                continue;
            }
            let text = String::from_utf8(bytes).unwrap();
            for line in text.lines().map(str::trim) {
                if line.starts_with("//") {
                    continue;
                }
                let signs = |c: char| !(c.is_ascii_alphanumeric() || c == '_');
                for piece in line.split_inclusive(signs) {
                    let word = piece.trim_end_matches(signs);
                    code.extend([word, &piece[word.len()..]].map(|part| part.trim().to_owned()));
                }
            }
        }
        code.retain(|part| !part.is_empty());
        code
    }

    /// The names of the functions `code` makes public.
    fn public(code: &[String]) -> BTreeSet<&str> {
        let plain = code.windows(3).filter(|at| at[0] == "pub" && at[1] == "fn");
        let constant = code
            .windows(4)
            .filter(|at| at[0] == "pub" && at[1] == "const" && at[2] == "fn");
        plain
            .map(|at| at[2].as_str())
            .chain(constant.map(|at| at[3].as_str()))
            .collect()
    }

    /// Whether `code` names the function `name` of something, by its path or
    /// as a method, or calls it by its name alone, which a declaration of a
    /// function of that name does not.
    fn names(code: &[String], name: &str) -> bool {
        code.windows(4).any(|at| {
            let of = at[1] == "." || (at[0] == ":" && at[1] == ":");
            at[2] == name && (of || (at[1] != "fn" && at[3] == "("))
        })
    }

    #[test]
    fn each_function_of_the_bridge_is_called_or_said_why_not() {
        let root = code(BRIDGE, "lib");
        let modules = root
            .windows(3)
            .filter(|at| at[0] == "pub" && at[1] == "mod");
        let mut uncalled = BTreeSet::new();
        let mut read = 0;
        for module in modules.map(|at| at[2].as_str()) {
            let bridge = code(BRIDGE, module);
            let glue = code(GLUE, module);
            let public = public(&bridge);
            assert!(!public.is_empty(), "{module} has functions");
            for name in public {
                if !names(&glue, name) {
                    uncalled.insert((module.to_owned(), name.to_owned()));
                }
            }
            read += 1;
        }
        assert!(read > 15, "the modules of the bridge are read");
        let apart = APART.iter().map(|(module, name, _)| (*module, *name));
        let apart: BTreeSet<_> = apart
            .map(|(module, name)| (module.to_owned(), name.to_owned()))
            .collect();
        assert_eq!(uncalled, apart, "what no glue calls is in APART, with why");
    }
}
