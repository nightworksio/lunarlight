//! The world says what the bridge has: an interface for each of its
//! modules, and a function for each of theirs.
//!
//! A component added to the bridge, or a function to a component, is missed
//! here until the world has it too, or until [`APART`] says why it has not.

#[cfg(test)]
mod held {
    use std::collections::{BTreeMap, BTreeSet};

    use lunarlight_testkit::vectors::files;

    /// The bridge's sources, and the world.
    const BRIDGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../bridge/src");
    const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/wit");

    /// The bridge's functions the world has no function of the same name for.
    const APART: &[(&str, &str, &str)] = &[
        (
            "locale",
            "is_iso_639_1",
            "it is `is-iso639-one`: a word of a WIT name starts with a letter",
        ),
        (
            "messageformat",
            "is_function_error",
            "a function's errors are an enum",
        ),
        (
            "redact",
            "refused",
            "a failure is a value, which a host builds itself",
        ),
        (
            "redact",
            "timed",
            "a component calls no function of its host's: `told` is the clock",
        ),
        ("secret", "bound_to_listed", "it is `bound-to` over JSON"),
        ("secret", "bound_written", "it is `bound` over JSON"),
        ("secret", "held", "a list of handles is WIT's own"),
        ("secret", "lent", "a list of handles is WIT's own"),
        ("secret", "listed", "it is `hosts` over JSON"),
        (
            "secret",
            "with_expires_if",
            "it is `with-expires`, or no call",
        ),
        (
            "statement",
            "format",
            "a format is an enum, which holds no other name",
        ),
        ("trace", "secrets", "a batch's request holds its handles"),
        (
            "webhook",
            "bot_framework_cloud",
            "a cloud is an enum, which holds no other name",
        ),
        (
            "webhook",
            "check_private_key",
            "a private key is a field of `signing`, which `sign` reads",
        ),
        (
            "webhook",
            "refused",
            "a failure is a value, which a host builds itself",
        ),
        (
            "webhook",
            "refused_to_sign",
            "a failure is a value, which a host builds itself",
        ),
        (
            "webhook",
            "said",
            "it is `issuer`, `subject` and `verified`",
        ),
        ("webhook", "timing", "a timing is an enum"),
    ];

    /// The files under `directory`, by their path, as text.
    fn texts(directory: &str) -> BTreeMap<String, String> {
        let files = files(directory).unwrap().into_iter();
        files
            .map(|(path, bytes)| (path, String::from_utf8(bytes).unwrap()))
            .collect()
    }

    /// The name `line` declares after `opening`, up to the first of `ends`.
    fn declared<'a>(line: &'a str, opening: &str, ends: &[char]) -> Option<&'a str> {
        let (name, _) = line.trim().strip_prefix(opening)?.split_once(ends)?;
        Some(name)
    }

    /// The public modules of the bridge, each with the public functions of its
    /// files. Its tests declare none that is public, and `redact`'s `written`
    /// writes the rules another binding of Rust's lends, which are records here.
    fn bridge() -> BTreeMap<String, BTreeSet<String>> {
        let sources = texts(BRIDGE);
        let root = sources.get("lib.rs").unwrap();
        let modules = root
            .lines()
            .filter_map(|line| declared(line, "pub mod ", &[';']));
        modules
            .map(|module| {
                let below = format!("{module}/");
                let own = sources.iter().filter(|(path, _)| {
                    **path == format!("{module}.rs") || path.starts_with(&below)
                });
                let functions = own
                    .filter(|(path, _)| *path != "redact/written.rs")
                    .flat_map(|(_, source)| source.lines())
                    .filter_map(|line| {
                        let name = |opening| declared(line, opening, &['(', '<']);
                        name("pub fn ").or_else(|| name("pub const fn "))
                    })
                    .map(str::to_owned)
                    .collect();
                (module.to_owned(), functions)
            })
            .collect()
    }

    /// The functions `interface` declares, by their names in Rust.
    fn functions(interface: &str) -> BTreeSet<String> {
        let lines = interface.lines().map(str::trim);
        lines
            .filter_map(|line| {
                if line.starts_with("constructor(") {
                    return Some("new".to_owned());
                }
                let (name, kind) = line.split_once(": ")?;
                let is_function = kind.starts_with("func(") || kind.starts_with("static func(");
                is_function.then(|| name.trim_start_matches('%').replace('-', "_"))
            })
            .collect()
    }

    #[test]
    fn the_world_exports_an_interface_for_each_module_of_the_bridge() {
        let world = texts(WORLD);
        let exported: BTreeSet<&str> = world
            .get("world.wit")
            .unwrap()
            .lines()
            .filter_map(|line| declared(line, "export ", &[';']))
            .collect();
        let mut expected: BTreeSet<String> = bridge().into_keys().collect();
        // Which engines a component holds is the bridge's `versions`, and
        // what an engine's error said is a type of every failure.
        expected.insert("carried".to_owned());
        expected.insert("said".to_owned());
        let expected: BTreeSet<&str> = expected.iter().map(String::as_str).collect();
        assert_eq!(exported, expected);
    }

    #[test]
    fn the_world_has_a_function_for_each_of_the_bridge_s() {
        let world = texts(WORLD);
        let mut missed = BTreeSet::new();
        for (module, functions_of) in &bridge() {
            assert_ne!(functions_of.len(), 0, "{module} has functions");
            let interface = world.get(&format!("{module}.wit")).unwrap();
            for function in functions_of.difference(&functions(interface)) {
                missed.insert((module.clone(), function.clone()));
            }
        }
        let apart: BTreeSet<(String, String)> = APART
            .iter()
            .map(|(module, function, _)| ((*module).to_owned(), (*function).to_owned()))
            .collect();
        assert_eq!(
            missed, apart,
            "each function the world lacks is in APART, with why"
        );
    }
}
