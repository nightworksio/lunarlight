//! What the PHP extension carries, written in `bindings/php/Cargo.toml` and
//! nowhere else by hand: its layers name its components, and its default
//! names the parts of one that a build may leave out. The list the
//! extension registers its classes and versions from, the list its README
//! gives and the keywords its package is found by on Packagist are held to
//! them, as a component left out of one is a class PHP never finds or a
//! name nobody is told.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use crate::held::{held, root};

/// The layers the extension's features are grouped in.
const LAYERS: [&str; 5] = ["base", "values", "engines", "edges", "proof"];

/// What `text` names between two `mark`s, every other piece of it.
fn between(text: &str, mark: char) -> BTreeSet<String> {
    text.split(mark)
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The features each layer names, and those `default` does, of the
/// manifest `manifest`, each written on a line of its own.
fn features(manifest: &str) -> BTreeMap<String, BTreeSet<String>> {
    manifest
        .lines()
        .filter_map(|line| line.split_once(" = ["))
        .filter(|(name, _)| *name == "default" || LAYERS.contains(name))
        .map(|(name, named)| (name.to_owned(), between(named, '"')))
        .collect()
}

/// What `text` says between `start` and the first of `ends` after it.
fn said<'a>(text: &'a str, start: &str, ends: &[&str]) -> &'a str {
    let after = text.split_once(start).map_or("", |(_, after)| after);
    let end = ends.iter().filter_map(|end| after.find(end)).min();
    after.get(..end.unwrap_or(0)).unwrap_or_default()
}

/// How `written`, what `place` names, is apart from `carried`.
fn apart(place: &str, written: &BTreeSet<String>, carried: &BTreeSet<String>) -> Vec<String> {
    let missing = carried.difference(written).map(|name| {
        format!("{place} leaves out {name}, which bindings/php/Cargo.toml says is carried")
    });
    let stray = written.difference(carried).map(|name| {
        format!("{place} names {name}, which bindings/php/Cargo.toml says nothing of there")
    });
    missing.chain(stray).collect()
}

/// Every way the lists of what the extension carries are apart: the one in
/// `module`, the glue that registers it, the `readme`'s of each layer, and
/// the `package`'s keywords, which name the components among others.
fn broken(manifest: &str, module: &str, readme: &str, package: &str) -> Vec<String> {
    let features = features(manifest);
    let of = |name: &str| features.get(name).cloned().unwrap_or_default();
    let components: BTreeSet<String> = LAYERS.iter().flat_map(|layer| of(layer)).collect();
    let layers: BTreeSet<String> = LAYERS.iter().map(|layer| (*layer).to_owned()).collect();
    let parts = &of("default") - &layers;

    let glue = "bindings/php/src/module.rs";
    let listed = between(said(module, "components: [\n", &["],"]), '"');
    let mut broken = apart(glue, &listed, &components);
    let listed = between(said(module, "\n    parts: [", &["],"]), '"');
    broken.extend(apart(glue, &listed, &parts));
    for layer in LAYERS {
        let listed = between(
            said(readme, &format!("- `{layer}` is "), &["\n- ", "\n\n"]),
            '`',
        );
        let listed = listed.intersection(&components).cloned().collect();
        broken.extend(apart(
            &format!("bindings/php/README.md's {layer}"),
            &listed,
            &of(layer),
        ));
    }
    let keywords = between(said(package, "\"keywords\": [", &["]"]), '"');
    let missing = components.difference(&keywords);
    broken.extend(missing.map(|name| {
        format!("packages/php/lunarlight/composer.json has no keyword {name}, which the extension carries")
    }));
    broken
}

#[test]
fn every_list_of_what_the_php_extension_carries_is_its_features() {
    let read = |path: &str| fs::read_to_string(root().join(path)).expect("the file can be read");
    held(
        "the lists of what the PHP extension carries are apart",
        &broken(
            &read("bindings/php/Cargo.toml"),
            &read("bindings/php/src/module.rs"),
            &read("bindings/php/README.md"),
            &read("packages/php/lunarlight/composer.json"),
        ),
    );
}

#[test]
fn a_component_left_out_of_a_list_and_one_it_makes_up_are_named() {
    let manifest = "\
default = [\"base\", \"edges\", \"ip-tokio\"]
base = [\"ip\", \"units\"]
values = []
engines = []
edges = [\"egress\"]
proof = []
ip = [\"dep:lunarlight-ip\"]
";
    let module = "\
carried! {
    components: [
        ip = \"ip\",
        egress = \"egress\",
        cats = \"cats\",
    ],
    parts: [\"ip-sync\"],
}
";
    let readme = "\
- `base` is `ip` and `units`, as `Ip` is;
- `edges` is `ip`.

`egress` is told of here.
";
    let package = "{ \"keywords\": [\"stubs\", \"ip\", \"units\"] }";
    let glue = "bindings/php/src/module.rs";
    let edges = "bindings/php/README.md's edges";
    let left_out = "which bindings/php/Cargo.toml says is carried";
    let made_up = "which bindings/php/Cargo.toml says nothing of there";
    assert_eq!(
        broken(manifest, module, readme, package),
        [
            format!("{glue} leaves out units, {left_out}"),
            format!("{glue} names cats, {made_up}"),
            format!("{glue} leaves out ip-tokio, {left_out}"),
            format!("{glue} names ip-sync, {made_up}"),
            format!("{edges} leaves out egress, {left_out}"),
            format!("{edges} names ip, {made_up}"),
            "packages/php/lunarlight/composer.json has no keyword egress, which the extension carries".to_owned(),
        ]
    );
    assert_eq!(
        features("name = \"x\"\nbase = [\"ip\"]\n"),
        BTreeMap::from([("base".to_owned(), BTreeSet::from(["ip".to_owned()]))])
    );
}
