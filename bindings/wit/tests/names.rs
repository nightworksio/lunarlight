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

    /// Why an answer's parts have no function of their own.
    const ANSWER: &str = "an answer is a record, whose fields are what it holds";

    /// The bridge's functions the world has no function of the same name for.
    const APART: &[(&str, &str, &str)] = &[
        (
            "cloudevents",
            "judged",
            "it is `each`, whose answer is a list and no JSON",
        ),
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
            "openid",
            "refused",
            "a failure is a value, which a host builds itself",
        ),
        ("openid", "said", "it is `issuer` and `subject`"),
        ("openid", "timing", "a timing is an enum"),
        (
            "openid",
            "verified",
            "it is webhook's `id-token-verified`: webhook uses openid, and not the other way",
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
        ("secret", "into_parts", ANSWER),
        ("secret", "json", ANSWER),
        ("secret", "lent", "a list of handles is WIT's own"),
        ("secret", "listed", "it is `hosts` over JSON"),
        ("secret", "owned", "it is the constructor"),
        ("secret", "secrets", ANSWER),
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

    /// What `file` declares as the type `name`, up to the end of its body.
    fn declaration<'a>(file: &'a str, name: &str) -> Option<&'a str> {
        let kinds = ["record", "variant", "enum", "flags", "resource", "type"];
        let start = kinds.iter().find_map(|kind| {
            [format!("{kind} {name} "), format!("{kind} %{name} ")]
                .iter()
                .find_map(|opening| file.find(&format!("  {opening}")))
        })?;
        let rest = &file[start..];
        Some(rest.split_once('}').map_or(rest, |(body, _)| body))
    }

    /// Whether `body` names `member`, a field or a case.
    fn declares(body: &str, member: &str) -> bool {
        body.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '%'))
            .any(|word| word.trim_start_matches('%') == member)
    }

    /// A row of `src/bound.rs` that names a type or a member the world does
    /// not have would never be read: a type the bridge writes another way
    /// would read as the world's own shape, and answer `unanswered`.
    #[test]
    fn every_row_of_the_bindings_names_what_the_world_has() {
        let world = texts(WORLD);
        let rows = include_str!("../src/bound.rs");
        let mut named = 0;
        for row in rows.split("\"nightworksio:lunarlight/").skip(1) {
            let (path, _) = row.split_once('"').unwrap();
            let (interface, item) = path.split_once('@').unwrap();
            let (_, item) = item.split_once('/').unwrap();
            let (name, member) = item
                .split_once('.')
                .map_or((item, None), |(name, member)| (name, Some(member)));
            let file = world.get(&format!("{interface}.wit")).unwrap();
            let body =
                declaration(file, name).unwrap_or_else(|| panic!("{interface} declares no {name}"));
            if let Some(member) = member {
                assert!(
                    declares(body, member),
                    "{interface}'s {name} has no {member}"
                );
            }
            named += 1;
        }
        assert!(named > 100, "the rows are read");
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
        // what an engine's error said is a type of every failure, as an
        // instant is one of what tells a time.
        expected.insert("carried".to_owned());
        expected.insert("said".to_owned());
        expected.insert("time".to_owned());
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
