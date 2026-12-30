use super::*;

/// A component that a layer's feature turns on, whose crate has a default,
/// two parts and one a build asks for by name, and the `js` feature that
/// reaches across.
fn a() -> Named<'static> {
    Named {
        name: "x-a",
        short: "a",
        layer: Some("base"),
        native: false,
        defaults: true,
        parts: vec!["one", "two", "weak"],
        opt_in: vec!["weak"],
        across: vec!["js"],
    }
}

/// The component whose name is a feature that reaches across, as
/// `problem` is.
fn problem() -> Named<'static> {
    Named {
        name: "x-problem",
        short: "problem",
        layer: Some("base"),
        native: false,
        defaults: false,
        parts: Vec::new(),
        opt_in: Vec::new(),
        across: Vec::new(),
    }
}

/// An adapter of no layer's feature, named off wasm32 alone.
fn tokio() -> Named<'static> {
    Named {
        name: "x-tokio",
        short: "tokio",
        layer: None,
        native: true,
        defaults: false,
        parts: Vec::new(),
        opt_in: Vec::new(),
        across: vec!["problem"],
    }
}

const LAYERS: &[&str] = &["base", "values"];

const ACROSS: &[&str] = &["js", "problem", "system"];

#[test]
fn a_manifest_lists_each_feature_and_dependency_by_the_components_short_names() {
    let written = manifest(&[a(), problem(), tokio()], LAYERS, ACROSS);
    let expected = format!(
        "{MANIFEST}\n{}",
        r#"
[features]
default = [
  "base",
  "values",
  "tokio",
  "a-one",
  "a-two",
]
base = [
  "a",
  "problem",
]
values = []
js = ["x-a?/js"]
system = []
a = ["dep:x-a"]
a-one = [
  "a",
  "x-a?/one",
]
a-two = [
  "a",
  "x-a?/two",
]
a-weak = [
  "a",
  "x-a?/weak",
]
problem = [
  "dep:x-problem",
  "x-tokio?/problem",
]
tokio = ["dep:x-tokio"]

[dependencies]
x-a = { workspace = true, optional = true, default-features = false }
x-problem = { workspace = true, optional = true }

# The components that reach a runtime or a C library no wasm32 target has,
# named off wasm32 alone, so the default builds on every target.
[target.'cfg(not(target_family = "wasm"))'.dependencies]
x-tokio = { workspace = true, optional = true }
"#
    );
    assert_eq!(written, expected);
}

#[test]
fn a_manifest_with_nothing_off_wasm32_has_no_section_for_it() {
    let written = manifest(&[a(), problem()], LAYERS, ACROSS);
    assert!(
        written.ends_with(
            "\n[dependencies]\nx-a = { workspace = true, optional = true, default-features = false }\nx-problem = { workspace = true, optional = true }\n"
        ),
        "{written}"
    );
    assert!(written.contains("\nproblem = [\"dep:x-problem\"]\n"));
}

#[test]
fn a_library_re_exports_each_component_behind_its_feature() {
    assert_eq!(
        library(&[a(), tokio()]),
        format!(
            "{LIBRARY}\n{}",
            r#"
#[cfg(feature = "a")]
pub use x_a as a;

#[cfg(all(feature = "tokio", not(target_family = "wasm")))]
pub use x_tokio as tokio;
"#
        )
    );
    assert_eq!(library(&[]), format!("{LIBRARY}\n"));
}

#[test]
fn a_list_of_one_or_none_is_written_on_one_line() {
    fn entries(all: &[&str]) -> Vec<String> {
        all.iter().map(|one| (*one).to_owned()).collect()
    }
    assert_eq!(listed("k", &entries(&[])), "k = []\n");
    assert_eq!(listed("k", &entries(&["a"])), "k = [\"a\"]\n");
    assert_eq!(
        listed("k", &entries(&["a", "b"])),
        "k = [\n  \"a\",\n  \"b\",\n]\n"
    );
}

#[test]
fn a_file_keeps_what_stands_above_the_line() {
    let own = format!("[package]\n\n# Why.\n{MANIFEST}\n\n[features]\nold = []\n");
    assert_eq!(kept(&own, MANIFEST), "[package]\n\n# Why.\n");
    assert_eq!(
        kept("[package]\nname = \"x\"", MANIFEST),
        "[package]\nname = \"x\"\n",
        "a file without the line keeps all of it"
    );
    assert_eq!(kept(&format!("{LIBRARY}\nrest\n"), LIBRARY), "");
}
