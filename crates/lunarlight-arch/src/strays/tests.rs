use std::path::Path;

use super::*;
use crate::workspace::Package;

fn test_file(file: &str, text: &str) -> Source {
    Source {
        file: file.to_owned(),
        text: text.to_owned(),
        test: true,
    }
}

/// The names of the functions `unended` holds in `sources`.
fn held(sources: &[Source]) -> Vec<String> {
    unended(sources)
        .into_iter()
        .map(|sentence| {
            let (_, after) = sentence.split_once('`').unwrap();
            after.split_once('`').unwrap().0.to_owned()
        })
        .collect()
}

const PASSING: &str = r#"
fn answering(count: usize) -> ScriptedHttp {
    (0..count).fold(ScriptedHttp::default(), |http, _| http.answering(Method::Get, URL, ok()))
}

struct Conversation { replay: Replay }

impl Conversation {
    fn of(name: &str) -> Self {
        Self { replay: Replay::new(cassette(name)) }
    }

    fn finish(self) {
        self.replay.finish().unwrap();
    }
}

fn ended(http: &ScriptedHttp) {
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn finished() {
    let http = ScriptedHttp::default();
    send(&http);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn refused_on_purpose() {
    let http = lunarlight_testkit::ScriptedHttp::default().strays_answered();
    send(&http);
}

#[test]
fn through_a_helper_and_ended_by_another() {
    let http = answering(2);
    send(&http);
    ended(&http);
}

#[test]
fn played_and_finished() {
    let replay = Conversation::of("a");
    replay.finish();
}

#[test]
fn makes_none() {
    let http = Echo;
    send(&http);
}

fn database() -> ScriptedSql {
    ScriptedSql::new(Dialect::Sqlite)
}

#[test]
fn stored_and_finished() {
    let sql = database();
    store(&sql);
    assert_eq!(sql.finish(), Ok(()));
}

#[test]
fn inferred_and_finished() {
    let host = lunarlight_testkit::ScriptedInfer::default();
    infer(&host);
    host.finish().unwrap();
}

fn greeting() -> ScriptedStream {
    ScriptedStream::default().answers("220 ok")
}

#[test]
fn dialed_and_finished() {
    let dialer = ScriptedDialer::default().opening(&dial(), greeting());
    send(&dialer);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn opened_and_finished() {
    let sockets = ScriptedWebSockets::default().opening(URL, ScriptedWebSocket::default());
    serve(&sockets);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_socket_what_opens_it_ends() {
    held.serving(ScriptedWebSocket::default());
}
"#;

const FAILING: &str = r#"
fn answering() -> ScriptedHttp {
    ScriptedHttp::default()
}

struct Conversation { replay: Replay }

impl Conversation {
    fn of(name: &str) -> Self {
        Self { replay: Replay::new(cassette(name)) }
    }

    fn again() -> Self {
        Self::of("again")
    }
}

#[test]
fn unfinished() {
    let http = ScriptedHttp::default();
    send(&http);
}

#[test]
fn through_a_helper() {
    let http = helpers::answering();
    send(&http);
}

#[test]
fn played() {
    let replay = Conversation::again();
    replay.run();
}

#[test]
fn ended_as_a_method_only() {
    let http = ScriptedHttp::default();
    http.ended();
}

fn database() -> ScriptedSql {
    ScriptedSql::new(Dialect::Sqlite)
}

#[test]
fn stored() {
    let sql = database();
    store(&sql);
}

#[test]
fn inferred() {
    let host = ScriptedInfer::default();
    infer(&host);
}

#[test]
fn dialed() {
    let dialer = ScriptedDialer::default();
    send(&dialer);
}

#[test]
fn read() {
    let mut stream = ScriptedStream::default();
    greet(&mut stream);
}

#[test]
fn opened() {
    let sockets = ScriptedWebSockets::default();
    serve(&sockets);
}
"#;

#[test]
fn a_test_that_ends_what_it_makes_passes() {
    assert_eq!(
        held(&[test_file("tests/flows.rs", PASSING)]),
        [] as [&str; 0]
    );
}

#[test]
fn a_test_that_does_not_end_what_it_makes_is_named() {
    assert_eq!(
        held(&[test_file("tests/flows.rs", FAILING)]),
        [
            "unfinished",
            "through_a_helper",
            "played",
            "ended_as_a_method_only",
            "stored",
            "inferred",
            "dialed",
            "read",
            "opened"
        ]
    );
    let sentence = unended(&[test_file("tests/flows.rs", FAILING)]).remove(0);
    assert_eq!(
        sentence,
        "tests/flows.rs:19: `unfinished` makes a scripted fake and does not end it, so what it refused passes unseen; call its `finish()`, or build an HTTP fake with `.strays_answered()` where the refusal is what the test looks at"
    );
}

#[test]
fn a_helper_of_another_file_built_with_it_is_seen() {
    let helper = test_file(
        "tests/flows/shared.rs",
        "pub(crate) fn answering() -> ScriptedHttp { ScriptedHttp::default() }\n",
    );
    let test = test_file(
        "tests/flows.rs",
        "#[test]\nfn uses() { let http = shared::answering(); send(&http); }\n",
    );
    assert_eq!(held(&[helper.clone(), test.clone()]), ["uses"]);
    assert_eq!(held(&[test]), [] as [&str; 0]);
}

#[test]
fn only_test_code_is_held() {
    let text = "\
pub fn shipped() { let http = ScriptedHttp::default(); send(&http); }

#[cfg(test)]
mod tests {
    #[test]
    fn unfinished() { let http = ScriptedHttp::default(); send(&http); }
}

#[cfg(test)]
fn helper() { let replay = Replay::new(cassette()); }
";
    let shipped = Source {
        test: false,
        ..test_file("src/lib.rs", text)
    };
    assert_eq!(held(&[shipped]), ["unfinished", "helper"]);
    let inner = Source {
        test: false,
        ..test_file(
            "src/testing.rs",
            "#![cfg(test)]\nfn helper() { let replay = Replay::new(cassette()); }\n",
        )
    };
    assert_eq!(held(&[inner]), ["helper"]);
    assert_eq!(
        held(&[test_file("src/lib.rs", "fn broken( {")]),
        [] as [&str; 0]
    );
}

#[test]
fn what_only_reads_like_a_fake_is_not_one() {
    let text = "\
// ScriptedHttp::default() in a comment
fn named(http: &ScriptedHttp) -> usize { http.sent().len() }
fn said() -> &'static str { \"Replay::new(cassette)\" }
fn kind() -> Replay { todo() }
#[test]
fn uses() { let replay = kind(); let typed: ScriptedHttp = make(); let fakes = Vec::<Replay>::new(); }
";
    assert_eq!(held(&[test_file("tests/a.rs", text)]), [] as [&str; 0]);
}

#[test]
fn a_trait_s_impl_reaches_its_helpers_through_self() {
    let text = "\
impl Default for Conversation {
    fn default() -> Self { Self { http: ScriptedHttp::default() } }
}
impl Conversation {
    fn made() -> Self { <Self as Default>::default() }
}
#[test]
fn uses() { let made = Conversation::default(); made.run(); }
";
    assert_eq!(held(&[test_file("tests/a.rs", text)]), ["uses"]);
}

/// A function hands back a fake only where the type after its `->` names
/// one, or `Self` in an `impl`. One that makes a fake and answers anything
/// else, or that names a fake in a bound of its generics alone, is held
/// itself, and what calls it is not.
#[test]
fn a_function_hands_back_a_fake_by_its_return_type_alone() {
    let text = "\
impl Conversation {
    fn sent() -> usize { let http = ScriptedHttp::default(); send(&http) }
}
fn drive<C>(client: C) where C: From<ScriptedHttp> { let http = ScriptedHttp::default(); send(&http); }
#[test]
fn uses() { assert_eq!(Conversation::sent(), 1); drive(Client); }
";
    assert_eq!(
        held(&[test_file("tests/a.rs", text)]),
        ["Conversation::sent", "drive"]
    );
}

/// A helper may hand a fake back beside what it counted, and its callers
/// are held all the same.
#[test]
fn a_fake_in_a_tuple_is_handed_back_too() {
    let text = "\
fn counted() -> (Replay, Counter) { (Replay::new(cassette()), Counter::new()) }
#[test]
fn unended() { let (replay, _) = counted(); send(&replay); }
#[test]
fn ended() { let (replay, _) = counted(); send(&replay); replay.finish().unwrap(); }
";
    assert_eq!(held(&[test_file("tests/a.rs", text)]), ["unended"]);
}

#[test]
fn what_is_built_together_is_read_together() {
    let directory = Path::new("/w/crates/a");
    let built = |path: &str| together(directory, &directory.join(path));
    assert_eq!(built("src/lib.rs"), "src");
    assert_eq!(built("src/table/tests.rs"), "src");
    assert_eq!(built("build.rs"), "src");
    assert_eq!(built("tests/table.rs"), "tests/table");
    assert_eq!(built("tests/table/model.rs"), "tests/table");
    assert_eq!(built("examples/race.rs"), "examples/race");
    assert_eq!(together(directory, Path::new("/w/lib.rs")), "/w/lib.rs");
}

#[test]
fn every_package_of_a_workspace_is_read_by_what_is_built_together() {
    let scratch = lunarlight_testkit::Scratch::new("lunarlight-arch-strays-findings")
        .expect("the directory is made");
    let write = |path: &str, text: &str| {
        scratch.write(path, text).expect("the file is written");
    };
    write(
        "crates/a/src/lib.rs",
        "pub fn shipped() -> u8 { 1 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn inside() { let http = ScriptedHttp::default(); send(&http); }\n}\n",
    );
    write(
        "crates/a/tests/flows.rs",
        "mod shared;\n\n#[test]\nfn uses() { let http = shared::answering(); send(&http); }\n",
    );
    write(
        "crates/a/tests/flows/shared.rs",
        "pub(crate) fn answering() -> ScriptedHttp { ScriptedHttp::default() }\n",
    );
    write(
        "crates/a/tests/apart.rs",
        "#[test]\nfn ended() { let http = answering(); http.finish(); }\n",
    );
    let directory = scratch.join("crates/a");
    let package = Package {
        name: "a".to_owned(),
        library: Some(directory.join("src/lib.rs")),
        roots: vec![directory.join("src/lib.rs")],
        directory,
        ..Package::default()
    };
    let workspace = Workspace {
        root: scratch.to_path_buf(),
        packages: vec![package],
    };
    let found = findings(&workspace).expect("every file is read");
    let places: Vec<&str> = found
        .iter()
        .map(|sentence| sentence.split_once(": `").unwrap().0)
        .collect();
    assert_eq!(
        places,
        ["crates/a/src/lib.rs:6", "crates/a/tests/flows.rs:4"]
    );
}
