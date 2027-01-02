//! What the glue asks of the bridge, and what the TypeScript packages ask
//! of the glue, read from the sources of the three.
//!
//! The module answers for the crates where a package requires it, so a
//! function of the bridge the glue lacks is one a package answers with its
//! own code, with nothing to say so, and an export no package asks for is
//! bytes a Worker uploads for nothing. Each is missed here until it is
//! handed over, or until a list says why it is not. Last, how a credential
//! crosses is held, which no answer shows.

#[cfg(test)]
mod held {
    use std::collections::BTreeSet;

    use lunarlight_testkit::vectors::files;

    /// This crate's glue, a file an engine, the bridge and the packages.
    const GLUE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/js");
    const BRIDGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../bridge/src");
    const PACKAGES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/ts");

    /// Why no failure is made through the module.
    const FAILURE: &str = "a failure is an error the package makes itself, of its kind";

    /// The functions of the bridge the glue does not call, each with why.
    const UNCALLED: &[(&str, &str, &str)] = &[
        ("openid", "refused", FAILURE),
        ("openid", "timing", "a failure names its time in its detail"),
        (
            "redact",
            "check",
            "the package makes the proof that a text was checked, where `finds` found nothing",
        ),
        (
            "redact",
            "check_shape",
            "a shape is checked with the rules that hold it, as a redactor is made",
        ),
        (
            "redact",
            "is_marker",
            "the package hands a value over whole, and asks of no part of it",
        ),
        ("redact", "now", "the host's clock is asked: `timed`"),
        (
            "redact",
            "redacted",
            "the package redacts a text, and then checks it as `check` is",
        ),
        ("redact", "refused", FAILURE),
        ("redact", "set", "the host's clock is asked: `timed`"),
        (
            "redact",
            "standard",
            "the package holds the shapes that ship, and hands each over by its pattern",
        ),
        (
            "redact",
            "texts",
            "a batch is for a host that pays for each crossing, as a phone's app does",
        ),
        ("redact", "told", "the host's clock is asked: `timed`"),
        (
            "statement",
            "check_options",
            "`readStatements` checks them before it reads",
        ),
        (
            "statement",
            "format",
            "`readStatements` refuses a format there is not",
        ),
        (
            "statement",
            "formats",
            "the formats are a type of the package's",
        ),
        (
            "webhook",
            "bot_framework_cloud",
            "the package refuses a cloud there is not before it asks",
        ),
        (
            "webhook",
            "check_jwks",
            "each call that is handed a key set refuses one that is none",
        ),
        (
            "webhook",
            "check_private_key",
            "`sign` reads the key it is handed",
        ),
        ("webhook", "refused", FAILURE),
        ("webhook", "refused_to_sign", FAILURE),
        (
            "webhook",
            "timing",
            "a failure names its time in its detail",
        ),
    ];

    /// The exports no package asks for, each with why the module has it.
    const UNASKED: &[(&str, &str)] = &[
        (
            "Learned",
            "for a program with no package: the package holds what it learned itself, and makes its redactors of it",
        ),
        (
            "openidIsAlgorithm",
            "for a program with no package, whose compiler knows no algorithm's name",
        ),
        (
            "vendors",
            "the package's vendors are a type, which `vectors.mjs` holds to these",
        ),
    ];

    /// The Rust sources under `directory` that `wanted` takes, by their path,
    /// each with its text.
    fn sources(directory: &str, wanted: impl Fn(&str) -> bool) -> Vec<(String, String)> {
        let mut sources = Vec::new();
        for (path, bytes) in files(directory).unwrap() {
            if wanted(&path) {
                sources.push((path, String::from_utf8(bytes).unwrap()));
            }
        }
        assert!(!sources.is_empty(), "{directory} holds what is looked for");
        sources
    }

    /// The engines of the glue, each with its text.
    fn engines() -> Vec<(String, String)> {
        let glue = sources(GLUE, |_| true).into_iter();
        glue.map(|(path, text)| (path.trim_end_matches(".rs").to_owned(), text))
            .collect()
    }

    /// The name `line` gives a public function, where it declares one.
    fn function(line: &str) -> Option<&str> {
        let line = line.trim();
        let rest = line
            .strip_prefix("pub fn ")
            .or_else(|| line.strip_prefix("pub const fn "))?;
        rest.split(['(', '<']).next()
    }

    /// The public functions the bridge has of `engine`. Those of `redact`'s
    /// `written` write the rules another binding of Rust's lends, which are
    /// JSON here.
    fn offered(engine: &str) -> BTreeSet<String> {
        let own = [format!("{engine}.rs"), format!("{engine}/")];
        let files = sources(BRIDGE, |path| {
            path != "redact/written.rs" && own.iter().any(|own| path.starts_with(own.as_str()))
        });
        files
            .iter()
            .flat_map(|(_, text)| text.lines().filter_map(function))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn every_function_of_the_bridge_is_called_or_said_why_not() {
        let mut uncalled = BTreeSet::new();
        for (engine, text) in &engines() {
            let offered = offered(engine);
            assert!(!offered.is_empty(), "the bridge has {engine}");
            for name in offered {
                let called = [format!("::{name}("), format!(".0.{name}(")];
                if !called.iter().any(|call| text.contains(call.as_str())) {
                    uncalled.insert((engine.clone(), name));
                }
            }
        }
        let said: BTreeSet<(String, String)> = UNCALLED
            .iter()
            .map(|(engine, name, _)| ((*engine).to_owned(), (*name).to_owned()))
            .collect();
        assert_eq!(uncalled, said, "a function is called, or is in UNCALLED");
    }

    /// The names `text` exports that a package asks the module for: each
    /// function, and each class a host makes. The other classes are what a
    /// call answers.
    fn exported(text: &str) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        let mut class = "";
        let mut renamed = None;
        for line in text.lines() {
            if let Some(opened) = line.strip_prefix("impl ") {
                class = opened.trim_end_matches(" {");
            }
            if line.trim() == "#[wasm_bindgen(constructor)]" {
                names.insert(class.to_owned());
            }
            if let Some(name) = line.strip_prefix("#[wasm_bindgen(js_name = ") {
                renamed = Some(name.trim_end_matches(")]"));
            }
            // A method is indented, and is its class's.
            if line.starts_with("pub fn ") {
                names.extend(renamed.take().or_else(|| function(line)).map(str::to_owned));
            }
        }
        names
    }

    #[test]
    fn every_export_is_asked_for_by_a_package_or_said_why_not() {
        let mut unasked = BTreeSet::new();
        for (engine, text) in &engines() {
            let exported = exported(text);
            assert!(!exported.is_empty(), "{engine} exports something");
            let package = format!("{PACKAGES}/{engine}/src");
            let asking = sources(&package, |path| path == "wasm.ts");
            for name in exported {
                // A package names each export it asks for, as its hand-off
                // refuses a module without one.
                let asked = format!("'{name}'");
                if !asking.iter().any(|(_, text)| text.contains(&asked)) {
                    unasked.insert(name);
                }
            }
        }
        let said: BTreeSet<String> = UNASKED.iter().map(|(name, _)| (*name).to_owned()).collect();
        assert_eq!(unasked, said, "an export is asked for, or is in UNASKED");
    }

    /// A credential is copied into the host's memory from the handle that
    /// wipes it, in one place, and the random bytes one is made of are held
    /// as a secret. A challenge is none: its ceremony sends it to a browser.
    #[test]
    fn a_credential_and_what_it_is_made_of_are_wiped() {
        let root = include_str!("../src/js.rs");
        assert_eq!(root.matches("from_utf8_lossy").count(), 1);
        let mut held = 0;
        for (engine, text) in &engines() {
            assert!(
                !text.contains("from_utf8"),
                "{engine} makes a text of a secret, which `exposed` does"
            );
            if engine == "webauthn" {
                continue;
            }
            assert!(!text.contains("random: &[u8]"), "{engine} borrows random");
            let taken = text.matches("random: Vec<u8>").count();
            let wiped = text.matches("Secret::owned(random, None)").count();
            assert_eq!(taken, wiped, "{engine} holds the random it takes");
            held += taken;
        }
        assert_eq!(held, 4, "a token's, a code's and a session's random");
    }
}
