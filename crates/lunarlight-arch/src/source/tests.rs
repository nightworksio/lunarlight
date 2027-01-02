use super::*;

fn rules(text: &str) -> Vec<(usize, Rule)> {
    scan("src/lib.rs", text, false)
        .findings
        .into_iter()
        .map(|finding| (finding.line, finding.rule))
        .collect()
}

#[test]
fn a_stub_breaks_nothing() {
    assert_eq!(rules("//! A crate.\n\n#![forbid(unsafe_code)]\n"), []);
}

#[test]
fn an_allow_is_a_suppression_wherever_it_is_written() {
    assert_eq!(rules("#![allow(dead_code)]\n"), [(1, Rule::Suppressed)]);
    assert_eq!(
        rules("\n#[allow(clippy::all)]\nfn a() {}\n"),
        [(2, Rule::Suppressed)]
    );
    assert_eq!(
        rules("mod a {\n    fn b() {\n        #[allow(unused)]\n        let c = 1;\n    }\n}\n"),
        [(3, Rule::Suppressed)]
    );
}

#[test]
fn an_expect_attribute_and_a_conditional_allow_are_suppressions_too() {
    assert_eq!(
        rules("#[expect(dead_code)]\nfn a() {}\n"),
        [(1, Rule::Suppressed)]
    );
    assert_eq!(
        rules("#[cfg_attr(feature = \"x\", allow(dead_code))]\nfn a() {}\n"),
        [(1, Rule::Suppressed)]
    );
    assert_eq!(
        rules("#[cfg_attr(a, cfg_attr(b, expect(dead_code)))]\nfn a() {}\n"),
        [(1, Rule::Suppressed)]
    );
}

#[test]
fn a_suppression_is_refused_in_test_code_as_well() {
    let text = "#[cfg(test)]\nmod tests {\n    #[allow(unused)]\n    fn a() {}\n}\n";
    assert_eq!(rules(text), [(3, Rule::Suppressed)]);
}

#[test]
fn other_attributes_and_the_word_in_prose_are_not_suppressions() {
    let text = "/// Never write #[allow(dead_code)] here.\n#[must_use]\n#[cfg_attr(test, derive(Clone))]\nfn a() -> &'static str { \"#[allow(x)]\" }\n";
    assert_eq!(rules(text), []);
}

#[test]
fn each_way_of_stopping_the_process_is_named() {
    let text = "fn a(b: Option<u8>) -> u8 {\n    b.unwrap();\n    b.expect(\"c\");\n    panic!(\"d\");\n    todo!()\n}\n";
    assert_eq!(
        rules(text),
        [
            (2, Rule::Stops),
            (3, Rule::Stops),
            (4, Rule::Stops),
            (5, Rule::Stops)
        ]
    );
}

#[test]
fn one_inside_a_macro_or_called_by_path_is_named() {
    assert_eq!(
        rules("fn a() { let b = vec![c.unwrap()]; }\n"),
        [(1, Rule::Stops)]
    );
    assert_eq!(
        rules("fn a() -> u8 { Option::unwrap(b) }\n"),
        [(1, Rule::Stops)]
    );
    assert_eq!(
        rules("fn a() { core::panic!(\"b\") }\n"),
        [(1, Rule::Stops)]
    );
}

#[test]
fn the_words_in_comments_strings_and_longer_names_are_not() {
    let text = "/// Does not unwrap(): see panic!().\n// todo!() later\nfn a(b: Option<u8>) -> u8 {\n    let c = \"x.unwrap() panic!()\";\n    std::panic::catch_unwind(|| ());\n    b.unwrap_or_default().max(b.unwrap_or(1))\n}\n";
    assert_eq!(rules(text), []);
}

#[test]
fn every_other_way_of_stopping_the_process_is_named_too() {
    let text = "\
fn a(b: Result<u8, u8>) {
    unreachable!(\"c\");
    unimplemented!();
    assert!(true);
    assert_eq!(1, 1);
    assert_ne!(1, 2);
    debug_assert!(true);
    debug_assert_eq!(1, 1);
    debug_assert_ne!(1, 2);
    b.unwrap_err();
    b.expect_err(\"d\");
    b.unwrap_unchecked();
    std::process::exit(1);
    process::abort();
}
";
    let found: Vec<(usize, Rule)> = (2..=14).map(|line| (line, Rule::Stops)).collect();
    assert_eq!(rules(text), found);
}

#[test]
fn one_named_as_a_path_imported_or_written_raw_is_named() {
    let text = "\
fn a(b: Vec<Option<u8>>) {
    b.into_iter().map(Option::unwrap);
    b.into_iter().map(Result::expect_err);
    b.r#unwrap();
    b.r#expect(\"c\");
}
use std::process::exit;
use std::process::{self, abort};
";
    assert_eq!(
        rules(text),
        [
            (2, Rule::Stops),
            (3, Rule::Stops),
            (4, Rule::Stops),
            (5, Rule::Stops),
            (7, Rule::Stops),
            (8, Rule::Stops)
        ]
    );
}

#[test]
fn each_finding_names_what_stops_and_how_it_is_written() {
    let what = |text: &str| -> Vec<String> {
        scan("src/lib.rs", text, false)
            .findings
            .into_iter()
            .map(|finding| finding.what)
            .collect()
    };
    assert_eq!(
        what("fn a() { b.unwrap_err(); c.map(Option::expect); assert_ne!(1, 2); }\n"),
        [
            "`unwrap_err(` outside #[cfg(test)]; answer an error value instead",
            "`::expect` outside #[cfg(test)]; answer an error value instead",
            "`assert_ne!` outside #[cfg(test)]; answer an error value instead",
        ]
    );
    assert_eq!(
        what("use std::process::exit;\n"),
        [
            "`process::exit` or `process::abort` outside #[cfg(test)]; return an `ExitCode` from `main`, or answer an error value"
        ]
    );
}

#[test]
fn what_only_looks_like_a_way_of_stopping_is_not_one() {
    let text = "\
fn unwrap_err(self) -> u8 { 1 }
fn r#expect_err(self) -> u8 { 1 }
fn a(b: Wrapped) -> u8 {
    let unwrap = b.unwrap_or(1);
    let process = b.exit();
    let assert = b.assert;
    let run = Run { process: &exit, thread: &abort };
    std::process::id();
    process::Command::new(\"c\");
    process::{id, Command};
    let code: process::ExitCode = d;
    use core::assert_eq;
    let e: expect = f;
    match g {
        process => exit(),
    }
    unwrap + expect
}
";
    assert_eq!(rules(text), []);
}

#[test]
fn an_assertion_the_compiler_evaluates_stops_no_process() {
    let text = "\
const _: () = assert!(A == B, \"c\");
pub(crate) const D: () = { assert!(true); };
#[doc = \"e\"]
const F: bool = { debug_assert_eq!(1, 1); true };
fn g<T, const N: usize>() -> usize {
    const { assert!(N > 0) };
    assert!(N > 1);
    N
}
const fn h<T: Iterator<Item = u8>>() { assert!(true) }
macro_rules! i {
    ($j:literal) => { $( const _: () = assert!($j); )+ };
}
const K: u8 = 1; fn l() { assert!(true); }
static M: () = assert!(true);
impl<const N: usize> O<N> { fn p() { assert!(N > 0); } }
fn q() -> &'static str: R { assert!(true); }
const S: u8 = 1; const fn t() { assert!(true); }
";
    assert_eq!(
        rules(text),
        [
            (7, Rule::Stops),
            (10, Rule::Stops),
            (14, Rule::Stops),
            (16, Rule::Stops),
            (17, Rule::Stops),
            (18, Rule::Stops)
        ]
    );
}

#[test]
fn a_constant_does_not_hand_on_a_panic_or_an_unwrap() {
    let text = "const A: u8 = { panic!(\"b\") };\nconst C: u8 = D.unwrap();\n";
    assert_eq!(rules(text), [(1, Rule::Stops), (2, Rule::Stops)]);
}

#[test]
fn a_raw_identifier_is_the_plain_one_unless_it_spells_a_keyword() {
    let tokens = trees("r#unwrap r#type type unwrap".parse().unwrap());
    assert!(is_ident(tokens.first(), "unwrap"));
    assert!(!is_ident(tokens.get(1), "type"));
    assert!(is_ident(tokens.get(2), "type"));
    assert!(is_ident(tokens.get(3), "unwrap"));
    assert!(!is_ident(tokens.first(), "expect"));
    assert_eq!(identifier("r#unwrap"), "unwrap");
    assert_eq!(identifier("r#type"), "r#type");
    assert_eq!(identifier("unwrap"), "unwrap");
}

#[test]
fn a_file_a_row_lists_may_stop_the_process_and_must() {
    let finding = |file: &str, rule: Rule| Finding {
        file: file.to_owned(),
        line: 2,
        rule,
        what: "w".to_owned(),
    };
    let judged = vec![
        finding("a/listed.rs", Rule::Stops),
        finding("a/listed.rs", Rule::Leak),
        finding("a/leaky.rs", Rule::Leak),
        finding("a/other.rs", Rule::Stops),
    ];
    let listed = ["a/listed.rs", "a/leaky.rs", "a/idle.rs"].map(str::to_owned);
    let idle = |file: &str| {
        Finding {
        file: file.to_owned(),
        line: 1,
        rule: Rule::Stops,
        what: "stops nothing, and its crate's row lets it stop the process; take it out of `stops_in` in table.rs".to_owned(),
    }
    };
    assert_eq!(
        allowed_stops(judged.clone(), false, &listed, "table.rs"),
        [
            finding("a/listed.rs", Rule::Leak),
            finding("a/leaky.rs", Rule::Leak),
            finding("a/other.rs", Rule::Stops),
            idle("a/leaky.rs"),
            idle("a/idle.rs"),
        ]
    );
    assert_eq!(
        allowed_stops(judged, true, &[], "table.rs"),
        [
            finding("a/listed.rs", Rule::Leak),
            finding("a/leaky.rs", Rule::Leak),
        ]
    );
}

#[test]
fn they_are_allowed_in_an_item_under_cfg_test() {
    let text = "fn a() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn b() {\n        Some(1).unwrap();\n        panic!(\"c\");\n    }\n}\n\n#[cfg(test)]\nfn fake() -> u8 { Some(1).expect(\"d\") }\n\n#[cfg(test)]\npub(crate) const E: u8 = Some(1).unwrap();\n";
    assert_eq!(rules(text), []);
}

#[test]
fn the_test_code_ends_where_its_item_ends() {
    let text = "#[cfg(test)]\nmod tests {\n    fn a() { Some(1).unwrap(); }\n}\n\nfn b() { Some(1).unwrap(); }\n";
    assert_eq!(rules(text), [(6, Rule::Stops)]);
    let text = "#[cfg(test)]\nuse a::{b, c};\nfn d() { panic!(\"e\") }\n";
    assert_eq!(rules(text), [(3, Rule::Stops)]);
}

#[test]
fn cfg_test_on_what_is_no_item_marks_no_test_code() {
    let text = "fn a(b: u8) -> u8 {\n    match b {\n        #[cfg(test)]\n        0 => c.unwrap(),\n        _ => d.unwrap(),\n    }\n}\n";
    assert_eq!(rules(text), [(4, Rule::Stops), (5, Rule::Stops)]);
}

#[test]
fn a_cfg_that_is_also_built_without_test_marks_no_test_code() {
    let text = "#[cfg(any(test, feature = \"fakes\"))]\nfn a() { Some(1).unwrap(); }\n";
    assert_eq!(rules(text), [(2, Rule::Stops)]);
    let text = "#[cfg(not(test))]\nfn a() { Some(1).unwrap(); }\n";
    assert_eq!(rules(text), [(2, Rule::Stops)]);
}

#[test]
fn a_cfg_that_asks_for_test_among_others_marks_test_code() {
    let text = "\
#[cfg(all(test, feature = \"ci\"))]
mod tests {
    fn a() { Some(1).unwrap(); }
}
#[cfg(all(feature = \"x\", all(unix, test)))]
fn b() { Some(1).unwrap(); }
#[cfg(all(feature = \"x\", unix))]
fn c() { Some(1).unwrap(); }
#[cfg(unix)]
fn d() { Some(1).unwrap(); }
";
    assert_eq!(rules(text), [(8, Rule::Stops), (10, Rule::Stops)]);
    let declared = scan(
        "src/lib.rs",
        "#[cfg(all(test, feature = \"x\"))]\nmod tests;\n",
        false,
    );
    assert_eq!(declared.test_modules, ["tests"]);
}

#[test]
fn a_file_that_opens_with_cfg_test_is_test_code() {
    let scan = scan(
        "src/a.rs",
        "#![cfg(test)]\nfn a() { Some(1).unwrap(); }\n",
        false,
    );
    assert_eq!(scan.findings, []);
    assert!(scan.wholly_test);
}

#[test]
fn a_declared_test_module_is_reported_and_an_ordinary_one_is_not() {
    let text = "mod a;\n#[cfg(test)]\nmod tests;\n#[cfg(test)]\npub(crate) mod fakes;\nmod b {\n    #[cfg(test)]\n    mod nested;\n}\n";
    let scan = scan("src/lib.rs", text, false);
    assert_eq!(scan.test_modules, ["tests", "fakes"]);
    assert!(!scan.wholly_test);
}

#[test]
fn a_declared_test_module_s_files_may_stop_the_process() {
    let stops = "fn a() { Some(1).unwrap(); }\n".to_owned();
    let files = [
        ("src/lib.rs".into(), "mod a;\n".to_owned()),
        ("src/a.rs".into(), "#[cfg(test)]\nmod tests;\n".to_owned()),
        ("src/a/tests.rs".into(), stops.clone()),
        ("src/a/tests/more.rs".into(), stops.clone()),
        ("src/a/other.rs".into(), stops.clone()),
        ("src/tests.rs".into(), stops),
    ];
    let found: Vec<String> = judge(&files, false, &|path| path.display().to_string())
        .into_iter()
        .map(|finding| finding.file)
        .collect();
    assert_eq!(found, ["src/a/other.rs", "src/tests.rs"]);
}

#[test]
fn a_test_file_still_may_not_suppress_or_hold_unsafe() {
    let files = [
        ("src/lib.rs".into(), "#[cfg(test)]\nmod tests;\n".to_owned()),
        (
            "src/tests.rs".into(),
            "#[allow(unused)]\nfn a() { unsafe { b() } }\n".to_owned(),
        ),
    ];
    let found: Vec<Rule> = judge(&files, false, &|path| path.display().to_string())
        .into_iter()
        .map(|finding| finding.rule)
        .collect();
    assert_eq!(found, [Rule::Suppressed, Rule::Unsafe]);
}

#[test]
fn unsafe_is_refused_where_the_table_forbids_it() {
    let text = "fn a() {\n    unsafe { b() }\n}\nunsafe fn c() {}\nunsafe impl Send for D {}\n";
    assert_eq!(
        rules(text),
        [(2, Rule::Unsafe), (4, Rule::Unsafe), (5, Rule::Unsafe)]
    );
    assert_eq!(
        rules("/// Holds no unsafe code.\nfn a() { let b = \"unsafe\"; }\n"),
        []
    );
}

#[test]
fn where_unsafe_is_allowed_each_block_says_why_it_is_sound() {
    let sound = "fn a() {\n    // SAFETY: the pointer is the one PHP handed us,\n    // and it lives for the call.\n    let b = unsafe { c() };\n}\n";
    assert_eq!(scan("src/lib.rs", sound, true).findings, []);
    let silent = "fn a() {\n    // The pointer is fine.\n    let b = unsafe { c() };\n\n    // SAFETY: too far above.\n\n    unsafe { d() }\n}\nunsafe impl Send for E {}\n";
    let found: Vec<usize> = scan("src/lib.rs", silent, true)
        .findings
        .into_iter()
        .map(|finding| finding.line)
        .collect();
    assert_eq!(found, [3, 7, 9]);
}

#[test]
fn a_derive_over_a_credential_is_a_leak() {
    let text = "#[derive(Debug, Clone)]\npub struct Login {\n    pub user: String,\n    pub password: String,\n    api_key: Vec<u8>,\n    headers: HashMap<String, String>,\n}\n";
    assert_eq!(rules(text), [(4, Rule::Leak), (5, Rule::Leak)]);
    let text = "#[derive(serde::Serialize)]\nenum Auth {\n    None,\n    Bearer { access_token: String },\n    Basic { user: String, r#secret: Box<str> },\n}\n";
    assert_eq!(rules(text), [(4, Rule::Leak), (5, Rule::Leak)]);
    let text = "#[cfg_attr(feature = \"serde\", derive(Serialize))]\n#[non_exhaustive]\npub(crate) struct A<T> { client_secret: Option<T>, }\n";
    assert_eq!(rules(text), [(3, Rule::Leak)]);
}

#[test]
fn a_credential_in_a_redacting_type_is_not() {
    let text = "#[derive(Debug, Serialize)]\nstruct Login {\n    password: Secret<String>,\n    token: Option<SecretText>,\n    pairs: Vec<(String, lunarlight_secret::SecretText)>,\n    signing_keys: Vec<Secret<Vec<u8>>>,\n    key: String,\n    key_id: String,\n}\n";
    assert_eq!(rules(text), []);
}

#[test]
fn a_credential_in_a_type_built_over_a_secret_is_not() {
    let field = "#[derive(Debug)]\nstruct Target {\n    token: Credential,\n    access_token: Option<lunarlight_http::Credential>,\n}\n";
    assert_eq!(rules(field), []);
    let variant = "#[derive(Debug)]\nenum Target {\n    Token(Credential),\n    Server { token: Credential },\n}\n";
    assert_eq!(rules(variant), []);
}

#[test]
fn a_type_built_over_a_secret_holds_nothing_but_secrets() {
    let held = "#[derive(Debug, Clone)]\npub struct Credential(Secret<String>);\n";
    assert_eq!(rules(held), []);
    let named = "pub struct Credential {\n    value: lunarlight_secret::Secret<String>,\n    shown: SecretText,\n}\n";
    assert_eq!(rules(named), []);
    let kinds = "pub enum Credential {\n    None,\n    #[doc = \"a token\"]\n    Token(SecretText),\n    Pair { user: Secret<String>, password: Secret<String> },\n}\n";
    assert_eq!(rules(kinds), []);
    assert_eq!(
        rules("pub struct Credential;\n"),
        [],
        "it holds nothing to print"
    );
    let bare = "pub struct Credential(pub(crate) String);\n";
    assert_eq!(
        rules(bare),
        [(1, Rule::Leak)],
        "no derive is needed: the name is the promise"
    );
    let marked = "#[derive(Clone)]\n#[must_use]\npub struct Credential(String);\n";
    assert_eq!(
        rules(marked),
        [(3, Rule::Leak)],
        "its body is found past its attributes and its visibility"
    );
    let beside = "#[derive(Debug)]\nstruct Credential<T> {\n    value: Secret<String>,\n    hint: Vec<T>,\n}\n";
    assert_eq!(
        rules(beside),
        [(2, Rule::Leak)],
        "one field beside a secret"
    );
    let carried = "enum Credential {\n    Token(String),\n}\n";
    assert_eq!(rules(carried), [(1, Rule::Leak)]);
    let chained = "struct Credential(Box<Credential>);\n";
    assert_eq!(
        rules(chained),
        [(1, Rule::Leak)],
        "it rests on a redacting type, not on its own name"
    );
    let said = scan("src/lib.rs", beside, false);
    assert_eq!(
        said.findings.first().map(|finding| finding.what.as_str()),
        Some(
            "`Credential` is a type the rules read as built over a secret, so each of its fields holds a Secret or a SecretText, and `hint : Vec < T >` does not"
        )
    );
}

#[test]
fn a_type_built_over_a_secret_in_test_code_is_not_judged() {
    let text = "#[cfg(test)]\nmod tests {\n    struct Credential(String);\n}\n";
    assert_eq!(rules(text), []);
    assert_eq!(rules("struct Credentials(String);\nfn struct_() {}\n"), []);
}

#[test]
fn a_type_that_writes_its_own_debug_is_not_judged() {
    let text = "#[derive(Clone, PartialEq)]\nstruct Login { password: String }\n#[derive(Debug)]\nstruct Unit;\n#[derive(Debug)]\nstruct Pair(String, String);\n";
    assert_eq!(rules(text), []);
}

#[test]
fn a_file_that_is_not_rust_is_named_rather_than_passed() {
    assert_eq!(rules("fn a() { (\n"), [(1, Rule::Unreadable)]);
}

#[test]
fn a_crate_root_forbids_unsafe_only_with_the_inner_attribute() {
    assert!(forbids_unsafe("//! Doc.\n\n#![forbid(unsafe_code)]\n"));
    assert!(forbids_unsafe(
        "#![forbid(missing_docs, unsafe_code)]\nfn a() {}\n"
    ));
    assert!(!forbids_unsafe("//! #![forbid(unsafe_code)]\n"));
    assert!(!forbids_unsafe("#![deny(unsafe_code)]\n"));
    assert!(!forbids_unsafe("#[forbid(unsafe_code)]\nfn a() {}\n"));
    assert!(!forbids_unsafe("fn a() { (\n"));
}

#[test]
fn a_finding_reads_as_file_line_and_what_to_do() {
    let scan = scan("crates/a/src/lib.rs", "fn a() { b.unwrap(); }\n", false);
    assert_eq!(
        scan.findings.first().map(ToString::to_string).as_deref(),
        Some(
            "crates/a/src/lib.rs:1: `unwrap(` outside #[cfg(test)]; answer an error value instead"
        )
    );
}

#[test]
fn a_credential_is_looked_for_inside_the_type_that_wraps_it() {
    let bare = "#[derive(Debug)]\nstruct A {\n    token: Option<Vec<u8>>,\n}\n";
    assert_eq!(rules(bare), [(3, Rule::Leak)]);
    let held = "#[derive(Debug)]\nstruct A {\n    token: Option<Secret<Vec<u8>>>,\n}\n";
    assert_eq!(rules(held), []);
    let grouped = "#[derive(Debug)]\nstruct A {\n    token: (u8, SecretText),\n}\n";
    assert_eq!(rules(grouped), []);
    let literal = "#[derive(Debug)]\nstruct A {\n    token: [u8; 32],\n}\n";
    assert_eq!(rules(literal), [(3, Rule::Leak)]);
}

#[test]
fn a_crate_that_may_hold_unsafe_is_not_asked_to_forbid_it() {
    let nowhere = Path::new("/no-such-directory");
    let package = Package {
        name: "lunarlight-php".to_owned(),
        directory: nowhere.to_path_buf(),
        roots: vec![nowhere.join("src/lib.rs")],
        ..Package::default()
    };
    let workspace = Workspace {
        root: nowhere.to_path_buf(),
        packages: vec![package.clone()],
    };
    assert_eq!(
        forbidding(&workspace, &package, true).map_err(|error| error.to_string()),
        Ok(Vec::new()),
        "neither its manifest nor its roots are read"
    );
    assert!(forbidding(&workspace, &package, false).is_err());
}

#[test]
fn a_crate_is_asked_for_the_workspace_s_lints_and_a_forbid_at_each_root() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = here.join("../..");
    let workspace = Workspace {
        root: root.clone(),
        packages: Vec::new(),
    };
    let kept = Package {
        directory: here.to_path_buf(),
        roots: vec![here.join("src/lib.rs"), here.join("src/main.rs")],
        ..Package::default()
    };
    assert_eq!(
        forbidding(&workspace, &kept, false).map_err(|error| error.to_string()),
        Ok(Vec::new())
    );
    // The root manifest sets the lints and so does not take them, and a
    // module is no crate root, so it carries no `forbid`.
    let loose = Package {
        directory: root.clone(),
        roots: vec![here.join("src/table.rs")],
        ..Package::default()
    };
    let found: Vec<(String, Rule)> = forbidding(&workspace, &loose, false)
        .expect("the manifest and the root are read")
        .into_iter()
        .map(|finding| (finding.what, finding.rule))
        .collect();
    assert_eq!(
        found,
        [
            (
                "does not take the workspace's lints; add `[lints]` with `workspace = true`"
                    .to_owned(),
                Rule::Unsafe
            ),
            (
                "is a crate root without `#![forbid(unsafe_code)]`".to_owned(),
                Rule::Unsafe
            ),
        ]
    );
}

#[test]
fn a_name_that_is_not_invoked_as_a_macro_stops_nothing() {
    assert_eq!(
        rules("fn a() {\n    let todo = (1, 2);\n    let panic = [todo];\n}\n"),
        []
    );
    assert_eq!(
        rules("fn a() {\n    panic!(\"b\");\n}\n"),
        [(2, Rule::Stops)]
    );
}

#[test]
fn a_cfg_that_does_not_ask_for_test_marks_no_test_code() {
    assert_eq!(
        rules("#[cfg(unix)]\nfn a() { Some(1).unwrap(); }\n"),
        [(2, Rule::Stops)]
    );
}

#[test]
fn an_item_the_file_ends_in_is_test_code_to_the_end_and_still_judged() {
    assert_eq!(
        rules("#[cfg(test)]\n#[allow(dead_code)]\nconst A: u8 = 1"),
        [(2, Rule::Suppressed)],
        "the item is read, although nothing ends it"
    );
    assert_eq!(
        rules("#[cfg(test)]\nconst A: u8 = Some(1).unwrap()"),
        [],
        "and all of it is test code"
    );
}

#[test]
fn only_a_module_declared_without_a_body_names_a_file_of_tests() {
    let modules = |text: &str| scan("src/lib.rs", text, false).test_modules;
    assert_eq!(modules("#[cfg(test)]\nmod tests;\n"), ["tests"]);
    assert_eq!(modules("#[cfg(test)]\npub(crate) mod fakes;\n"), ["fakes"]);
    assert_eq!(modules("#[cfg(test)]\nuse a;\n").len(), 0);
    assert_eq!(modules("#[cfg(test)]\nfn helper() {}\n").len(), 0);
    assert_eq!(modules("#[cfg(test)]\nmod inline {}\n").len(), 0);
}

#[test]
fn a_field_s_type_ends_at_the_comma_outside_its_angle_brackets() {
    let inside = "#[derive(Debug)]\nstruct A {\n    token: Map<u8, SecretText>,\n}\n";
    assert_eq!(rules(inside), [], "the comma is the type's own");
    let beside = "#[derive(Debug)]\nstruct A {\n    token: Vec<u8>,\n    other: SecretText,\n}\n";
    assert_eq!(
        rules(beside),
        [(3, Rule::Leak)],
        "the next field's type is not this field's"
    );
}

#[test]
fn a_variant_named_like_a_credential_carries_it_in_a_redacting_type() {
    let plain = "#[derive(Debug)]\nenum Auth {\n    None,\n    Token(String),\n    ApiKey(Vec<u8>, u8),\n    #[serde(rename = \"p\")]\n    Password { value: String },\n}\n";
    assert_eq!(
        rules(plain),
        [(4, Rule::Leak), (5, Rule::Leak), (7, Rule::Leak)],
        "a plain string is refused"
    );
    let said = scan("src/lib.rs", plain, false);
    assert_eq!(
        said.findings.first().map(|finding| finding.what.as_str()),
        Some(
            "`Token` may carry a credential and its type derives Debug, Display or Serialize; carry it in a Secret or a SecretText"
        )
    );
    let held = "#[derive(Debug, Serialize)]\nenum Auth {\n    Token(Secret<String>),\n    ApiKey(Option<SecretText>, u8),\n    Password { value: lunarlight_secret::Secret<String>, hint: String },\n}\n";
    assert_eq!(rules(held), []);
}

#[test]
fn a_variant_that_holds_no_data_may_be_named_for_a_credential() {
    let kinds = "#[derive(Debug, Clone, Copy)]\npub enum Kind {\n    Token,\n    Password = 2,\n    #[default]\n    ApiKey,\n    Secret\n}\n";
    assert_eq!(rules(kinds), []);
}

#[test]
fn a_variant_and_its_field_that_name_one_credential_are_one_finding() {
    let text = "#[derive(Debug)]\nenum Auth {\n    Bearer { access_token: String },\n    Cookie { name: String, password: Secret<String> },\n    Other(String),\n    Tokenizer(String),\n}\n";
    assert_eq!(rules(text), [(3, Rule::Leak)]);
}

#[test]
fn a_name_is_read_as_its_words_however_it_is_cased() {
    for (name, read) in [
        ("api_key", &["api", "key"][..]),
        ("ApiKey", &["api", "key"]),
        ("APIKey", &["api", "key"]),
        ("apiKey", &["api", "key"]),
        ("__private__Key_", &["private", "key"]),
        ("Sha256Digest", &["sha256", "digest"]),
        ("TOKEN", &["token"]),
        ("Apikey", &["apikey"]),
        ("", &[]),
    ] {
        assert_eq!(words(name), read, "{name}");
    }
    for name in [
        "ApiKey",
        "APIKey",
        "BearerToken",
        "Password",
        "r#secret",
        "SigningKeys",
        "secret_name_token",
        "TokenTyped",
        "jwt",
        "otp_code",
        "Pin",
        "passcode",
        "pwd",
        "database_dsn",
        "code_verifier",
        "SessionId",
        "MasterKey",
        "shared_keys",
        "HmacKey",
        "encryption_key",
    ] {
        assert!(credential(name), "{name}");
    }
    for name in [
        "Key",
        "KeyId",
        "Tokenizer",
        "Secretary",
        "PublicKey",
        "KeyApi",
        "secret_name",
        "TokenType",
        "issued_token_type",
        "ApiKeyName",
        "Spinner",
        "pinned_to",
        "Session",
        "SessionIdName",
        "MasterKeyType",
    ] {
        assert!(!credential(name), "{name}");
    }
}

#[test]
fn a_list_of_words_is_its_lines_but_for_comments_and_blank_ones() {
    assert_eq!(
        listed("# a comment\n\nfirst\n  # another\nsecond  word\n   \n-after\n  - also\n"),
        [vec!["first"], vec!["second", "word"]]
    );
    assert_eq!(listed(""), Vec::<Vec<&str>>::new());
    assert_eq!(
        about("# -not\nfirst\n-after\n  - also \n-\nlast-word\n"),
        ["after", "also"]
    );
    assert_eq!(about(CREDENTIALS), ["name", "type"]);
}

#[test]
fn every_credential_word_is_one_a_name_is_cut_into() {
    let entries = listed(CREDENTIALS);
    assert!(entries.len() > 1);
    for entry in entries.iter().chain([&about(CREDENTIALS)]) {
        for word in entry {
            assert_eq!(words(word), [*word], "{word}");
        }
    }
    let mut unique = entries.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), entries.len(), "a line is listed twice");
}

#[test]
fn a_bool_holds_no_credential_under_any_name() {
    let text = "#[derive(Debug)]\nstruct Sent {\n    token: bool,\n    secret: Option<bool>,\n    api_key: u128,\n}\n";
    assert_eq!(rules(text), [(5, Rule::Leak)]);
    let carried =
        "#[derive(Debug)]\nenum Sent {\n    Token(bool),\n    Password(Option<bool>),\n}\n";
    assert_eq!(rules(carried), []);
}

#[test]
fn what_a_schema_says_of_a_credential_holds_none() {
    let text = "#[derive(Debug)]\nenum Kept {\n    Secret(Box<Type>),\n    Token(Type),\n    Password(Box<Text>),\n    ApiKey(Vec<Type>),\n}\n";
    assert_eq!(rules(text), [(5, Rule::Leak), (6, Rule::Leak)]);
}

#[test]
fn a_number_that_counts_or_measures_credentials_holds_none() {
    let counts = "#[derive(Debug, Clone, Copy)]\nenum PerRequest {\n    Tokens(u32),\n    Chars(u32),\n}\n#[derive(Serialize)]\nstruct Limits {\n    max_tokens: Option<u32>,\n    token_count: usize,\n    key_len: u8,\n    api_key_len: u16,\n    SecretSize: f64,\n    cookie_max_age: i64,\n    r#tokens: u64,\n    access_token_ttl: i32,\n}\n";
    assert_eq!(rules(counts), []);
}

#[test]
fn a_number_that_may_be_the_credential_itself_is_refused() {
    let text = "#[derive(Debug)]\nstruct Held {\n    token: u64,\n    secret: Option<u32>,\n    max_token: u32,\n    token_count_token: u32,\n    tokens: u128,\n    token_count: Option<i128>,\n    password: f64,\n}\n#[derive(Debug)]\nenum Sent {\n    Token(u64),\n    BearerToken(Option<u32>),\n}\n";
    assert_eq!(
        rules(text),
        [
            (3, Rule::Leak),
            (4, Rule::Leak),
            (5, Rule::Leak),
            (6, Rule::Leak),
            (7, Rule::Leak),
            (8, Rule::Leak),
            (9, Rule::Leak),
            (13, Rule::Leak),
            (14, Rule::Leak),
        ]
    );
}

#[test]
fn bytes_and_a_type_not_read_whole_are_refused_as_a_credential() {
    let text = "#[derive(Debug)]\nstruct Held {\n    tokens: [u8; 32],\n    api_key_len: Vec<u8>,\n    token_count: &'static [u8],\n    max_tokens: core::primitive::u32,\n    token_bits: Option<Option<u8>>,\n    secret_size: (u8, u8),\n    token_ttl: Result<u8>,\n    cookies: Option<u8, u8>,\n}\n#[derive(Debug)]\nenum Sent {\n    Tokens(u32, u32),\n    Secrets(\"u32\"),\n}\n";
    assert_eq!(
        rules(text),
        (3..=10)
            .chain([14, 15])
            .map(|line| (line, Rule::Leak))
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_derive_over_a_url_held_as_a_text_is_a_leak() {
    let field =
        "#[derive(Debug)]\nstruct Asked {\n    url: SecretText,\n    title: SecretText,\n}\n";
    assert_eq!(rules(field), [(3, Rule::Leak)]);
    let said = scan("src/lib.rs", field, false);
    assert_eq!(
        said.findings.first().map(|finding| finding.what.as_str()),
        Some(
            "`url` holds a URL as a SecretText and its type derives Debug, Display or Serialize, which prints its plain text; show it by SecretText::without_credentials"
        )
    );
    let variant =
        "#[derive(Debug)]\nenum Effect {\n    Connect { address: Option<SecretText> },\n}\n";
    assert_eq!(rules(variant), [(3, Rule::Leak)]);
    let alone = "#[derive(Debug)]\nenum Next {\n    At(SecretText),\n    Sent(SecretText),\n}\n";
    assert_eq!(rules(alone), [(3, Rule::Leak)]);
    let tuple =
        "#[derive(Debug)]\nstruct Url(SecretText);\n#[derive(Debug)]\nstruct Text(SecretText);\n";
    assert_eq!(rules(tuple), [(2, Rule::Leak)]);
    let public = "#[derive(Debug)]\npub struct Url(SecretText);\n";
    assert_eq!(rules(public), [(2, Rule::Leak)]);
    let by_hand = "#[derive(Clone)]\nstruct Asked {\n    url: SecretText,\n}\n";
    assert_eq!(rules(by_hand), []);
}

#[test]
fn an_alias_of_a_text_that_may_be_a_url_is_a_leak() {
    for alias in [
        "type Address = SecretText;\n",
        "pub type Address = lunarlight_secret::SecretText;\n",
    ] {
        assert_eq!(rules(alias), [(1, Rule::Leak)], "{alias}");
    }
    for other in [
        "type Reader = fn(&Response) -> Option<SecretText>;\n",
        "type Item = (String, SecretText);\n",
        "type Name = String;\nfn read(text: SecretText) {}\n",
        "trait Holds {\n    type Text;\n}\n",
        "#[cfg(test)]\nmod tests {\n    type Address = SecretText;\n}\n",
    ] {
        assert_eq!(rules(other), [], "{other}");
    }
}

#[test]
fn serde_json_s_readers_are_named_called_or_imported() {
    let text = "fn a(b: &[u8]) -> bool {\n    serde_json::from_slice::<u8>(b).is_ok()\n}\nuse serde_json::{Value, from_str};\nuse ::serde_json::from_reader;\n";
    assert_eq!(
        rules(text),
        [
            (2, Rule::Strangers),
            (4, Rule::Strangers),
            (5, Rule::Strangers)
        ]
    );
}

#[test]
fn serde_json_s_other_paths_and_the_words_in_prose_are_not_readers() {
    let text = "use serde_json;\nuse serde_json::{Map, Value};\nfn a() -> String {\n    let from_str = serde_json::to_string(&1);\n    serde_json::Deserializer::from_slice(b\"\");\n    // serde_json::from_str\n    \"serde_json::from_str\".to_owned()\n}\n";
    assert_eq!(rules(text), []);
    // A path needs both colons, and a reader in braces alone, not in
    // another group.
    assert_eq!(rules("m!(serde_json: a from_str);\n"), []);
    assert_eq!(rules("m!(serde_json::(from_str));\n"), []);
}

#[test]
fn serde_json_s_readers_are_allowed_in_test_code() {
    let text = "#[cfg(test)]\nmod tests {\n    fn a() -> bool {\n        serde_json::from_str::<u8>(\"1\").is_ok()\n    }\n}\n";
    assert_eq!(rules(text), []);
    let reads = "fn a() -> bool {\n    serde_json::from_str::<u8>(\"1\").is_ok()\n}\n".to_owned();
    let files = [
        (
            "src/lib.rs".into(),
            "#[cfg(test)]\nmod tests;\nmod b;\n".to_owned(),
        ),
        ("src/tests.rs".into(), reads.clone()),
        ("src/b.rs".into(), reads),
    ];
    let found: Vec<(String, Rule)> = judge(&files, false, &|path| path.display().to_string())
        .into_iter()
        .map(|finding| (finding.file, finding.rule))
        .collect();
    assert_eq!(found, [("src/b.rs".to_owned(), Rule::Strangers)]);
}

/// Every crate the list lets read past `json` says why, and is named once.
#[test]
fn each_crate_that_reads_past_json_says_why_once() {
    for (at, entry) in READ_PAST_JSON.iter().enumerate() {
        assert!(entry.name.starts_with("lunarlight-"), "{}", entry.name);
        assert!(!entry.why.is_empty(), "{}", entry.name);
        assert!(
            READ_PAST_JSON
                .iter()
                .skip(at + 1)
                .all(|other| other.name != entry.name),
            "{}",
            entry.name
        );
    }
}

/// What each rule reads a type, an `impl` or a list of inputs with: a
/// bracket is a part of what it opens, and an arrow closes none.
#[test]
fn a_token_is_outside_the_angle_brackets_it_is_in_none_of() {
    let outside = |text: &str| -> String {
        let mut angles = Angles::default();
        trees(text.parse().expect("the fixture is Rust"))
            .iter()
            .filter(|tree| angles.outside(tree))
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(outside("a<b, c<d>, e> f"), "af");
    assert_eq!(outside("a<fn() -> b, c> d"), "ad");
    assert_eq!(outside("-> a > b"), "->a>b");
}

#[test]
fn a_group_s_tokens_stand_in_its_place() {
    let flat: Vec<String> = flat(&trees(
        "a { b(c), 1 } d".parse().expect("the fixture is Rust"),
    ))
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(flat, ["a", "b", "c", ",", "1", "d"]);
}
