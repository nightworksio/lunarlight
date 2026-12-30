use super::*;

/// The pairs `copies` finds between one file and another, each written as
/// its labels joined by `~`.
pub(super) fn pairs(one: &str, other: &str) -> Vec<String> {
    let mut read = functions("one.rs", one, false);
    read.extend(functions("other.rs", other, false));
    copies(&read)
        .iter()
        .map(|set| {
            set.iter()
                .map(|function| function.label())
                .collect::<Vec<_>>()
                .join(" ~ ")
        })
        .collect()
}

const SUM: &str = "fn first(items: &[u32]) -> u32 { let mut total = 0; for item in items { total += item * 2; } total }";

#[test]
fn a_copy_with_its_locals_renamed_is_a_copy() {
    let renamed = "fn second(values: &[u32]) -> u32 { let mut sum = 0; for value in values { sum += value * 2; } sum }";
    assert_eq!(pairs(SUM, renamed), ["one.rs:first ~ other.rs:second"]);
}

#[test]
fn the_same_body_under_another_name_is_a_copy() {
    assert_eq!(
        pairs(SUM, &SUM.replace("first", "second")),
        ["one.rs:first ~ other.rs:second"]
    );
}

#[test]
fn the_same_statements_in_another_order_are_another_body() {
    let one = "fn first(a: &[u32]) -> [usize; 3] { let b = a.len(); let c = a.iter().count(); let d = a.first().is_some(); [b, c, usize::from(d)] }";
    let other = "fn second(a: &[u32]) -> [usize; 3] { let c = a.iter().count(); let b = a.len(); let d = a.first().is_some(); [b, c, usize::from(d)] }";
    assert_eq!(pairs(one, other), Vec::<String>::new());
}

#[test]
fn another_literal_is_another_body() {
    assert_eq!(pairs(SUM, &SUM.replace("* 2", "* 3")), Vec::<String>::new());
}

#[test]
fn one_name_with_another_body_is_no_copy() {
    let other = "fn first(items: &[u32]) -> u32 { let mut total = 1; for item in items { total *= item + 2; } total }";
    assert_eq!(pairs(SUM, other), Vec::<String>::new());
}

#[test]
fn the_parameters_swapped_are_another_body() {
    let one = "fn first(a: u32, b: u32) -> u32 { a.div_euclid(b) + a.div_euclid(2) + b.div_euclid(3) + a }";
    let other = "fn second(a: u32, b: u32) -> u32 { b.div_euclid(a) + b.div_euclid(2) + a.div_euclid(3) + b }";
    assert_eq!(pairs(one, other), Vec::<String>::new());
}

#[test]
fn the_parameters_are_read_past_a_bracket_in_the_generics() {
    let one = "fn first<T: AsRef<[u8]>>(a: T, b: T) -> usize { a.as_ref().len() * 2 + b.as_ref().len() * 3 + a.as_ref().len() }";
    let other = "fn second<T: AsRef<[u8]>>(a: T, b: T) -> usize { b.as_ref().len() * 2 + a.as_ref().len() * 3 + b.as_ref().len() }";
    assert_eq!(pairs(one, other), Vec::<String>::new());
}

#[test]
fn a_local_after_a_field_s_colon_is_a_name_it_binds() {
    let one = "fn first(a: u32) -> Pair { let b = a.saturating_add(1); Pair { left: b, right: a.min(b) } }";
    let other = "fn second(x: u32) -> Pair { let y = x.saturating_add(1); Pair { left: y, right: x.min(y) } }";
    assert_eq!(pairs(one, other), ["one.rs:first ~ other.rs:second"]);
}

#[test]
fn a_one_liner_under_the_floor_is_passed_over() {
    let accessor = "struct A(Vec<u8>);\nimpl A { fn len(&self) -> usize { self.0.len() } }";
    assert_eq!(pairs(accessor, accessor), Vec::<String>::new());
    assert!(functions("a.rs", accessor, false)[0].body.len() < FLOOR);
}

#[test]
fn methods_of_two_types_are_compared_and_their_fields_kept() {
    let one = "impl A { fn shown(&self, a: &[&str]) -> String { a.iter().map(|b| format!(\"'{b}'\")).collect::<Vec<_>>().join(\", \") } }";
    let other = "impl B { fn quoted(&self, x: &[&str]) -> String { x.iter().map(|y| format!(\"'{y}'\")).collect::<Vec<_>>().join(\", \") } }";
    assert_eq!(pairs(one, other), ["one.rs:A::shown ~ other.rs:B::quoted"]);
    let setter = |field: &str| {
        format!(
            "impl A {{ fn set(self, value: u32) -> Self {{ Self {{ {field}: Some(value.saturating_add(1).min(9)), ..self }} }} }}"
        )
    };
    assert_eq!(
        pairs(&setter("first"), &setter("second")),
        Vec::<String>::new(),
        "a field of a struct's literal says what is set"
    );
    assert_eq!(
        pairs(&setter("first"), &setter("first")),
        ["one.rs:A::set ~ other.rs:A::set"]
    );
}

#[test]
fn a_range_and_a_typed_local_bind_their_names() {
    let one = "fn first(text: &str) -> Vec<u8> { let all: Vec<u8> = (0..text.len()).map(|at| text.as_bytes()[at]).collect(); all }";
    let other = "fn second(input: &str) -> Vec<u8> { let every: Vec<u8> = (0..input.len()).map(|i| input.as_bytes()[i]).collect(); every }";
    assert_eq!(pairs(one, other), ["one.rs:first ~ other.rs:second"]);
}

#[test]
fn helpers_of_their_own_called_alike_are_no_copies() {
    let file = |helper: &str| {
        format!(
            "fn read(a: &str) -> Vec<&str> {{ {helper} }}\nfn first(a: &[&str]) -> usize {{ let b = read(a[0]); let c = read(a[1]); b.len() + c.len() + 1 }}"
        )
    };
    assert_eq!(
        pairs(
            &file("a.split(',').collect()"),
            &file("a.lines().collect()")
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        pairs(
            &file("a.split(',').collect()"),
            &file("a.split(',').collect()")
        ),
        ["one.rs:first ~ other.rs:first"]
    );
    let method = |helper: &str| {
        format!(
            "impl A {{ fn read(&self) -> u32 {{ {helper} }} fn first(&self) -> u32 {{ let b = self.read(); let c = Self::read(self); b.saturating_add(c).saturating_add(1) }} }}"
        )
    };
    assert_eq!(
        pairs(&method("self.0"), &method("self.1")),
        Vec::<String>::new(),
        "a method of its own, called through self"
    );
}

#[test]
fn a_function_of_its_own_called_by_its_path_is_no_copy() {
    // Two programs' `main`, each calling the `run` of a module of its own
    // file, which serves an application of its own.
    let program = |served: &str| {
        format!(
            "mod service {{ fn application() -> App {{ {served} }} pub fn run() {{ serve(application); }} }}\nfn main() {{ #[cfg(all(target_arch = \"wasm32\", target_os = \"wasi\"))] service::run(); }}"
        )
    };
    assert_eq!(
        pairs(
            &program("App::new(()).get(\"/\", hello).unwrap()"),
            &program("conformance::application(limiter).unwrap()")
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        pairs(
            &program("App::new(()).get(\"/\", hello).unwrap()"),
            &program("App::new(()).get(\"/\", hello).unwrap()")
        ),
        ["one.rs:main ~ other.rs:main"],
        "two programs that serve one application are copies"
    );
}

#[test]
fn a_call_through_another_value_or_type_is_no_call_of_the_file_s_own() {
    let copied = |file: &dyn Fn(&str) -> String, pair: &str, why: &str| {
        assert_eq!(
            pairs(&file("a.split(',').count()"), &file("a.lines().count()")),
            [pair],
            "{why}"
        );
    };
    copied(
        &|helper| {
            format!(
                "fn read(a: &str) -> usize {{ {helper} }}\nfn first(a: &[&str]) -> usize {{ let b = a[0].read(); let c = a[1].read(); b + c + 1 }}"
            )
        },
        "one.rs:first ~ other.rs:first",
        "a method of another value, named as a function of the file",
    );
    copied(
        &|helper| {
            format!(
                "impl A {{ fn read(&self, a: &str) -> usize {{ {helper} }} fn first(&self, b: &B) -> usize {{ let c = b.read(); let d = b.read(); c + d + 1 }} }}"
            )
        },
        "one.rs:A::first ~ other.rs:A::first",
        "a method of another value, named as a method of the file",
    );
    copied(
        &|helper| {
            format!(
                "impl A {{ fn read(&self, a: &str) -> usize {{ {helper} }} fn first(&self, b: &B) -> usize {{ let c = B::read(b); let d = B::read(b); c + d + 1 }} }}"
            )
        },
        "one.rs:A::first ~ other.rs:A::first",
        "a function of another type, named as a method of the file",
    );
}

/// How many sets of copies two files hold, each read as its crate ships it
/// or not.
fn sets(one: &str, one_shipped: bool, other: &str, other_shipped: bool) -> usize {
    let mut read = functions("one.rs", one, one_shipped);
    read.extend(functions("other.rs", other, other_shipped));
    copies(&read).len()
}

const HOST: &str = "fn fill(bytes: &mut [u8]) { getrandom::fill(bytes).ok(); }";

#[test]
fn a_short_body_is_compared_where_it_is_a_helper() {
    assert!(functions("a.rs", HOST, true)[0].body.len() < FLOOR);
    assert_eq!(sets(HOST, true, HOST, true), 1, "a helper of two crates");
    assert_eq!(sets(HOST, false, HOST, false), 0, "a fixture of two tests");
    assert_eq!(sets(HOST, true, HOST, false), 0, "a helper and a fixture");
    let method = format!("impl Host {{ {HOST} }}");
    assert_eq!(
        sets(&method, true, &method, true),
        0,
        "a method of two types"
    );
    let tested = format!("#[cfg(test)]\nmod tests {{ {HOST} }}");
    assert_eq!(
        sets(&tested, true, &tested, true),
        0,
        "a fixture of two shipped files' tests"
    );
    let item = format!("#[cfg(test)]\n{HOST}");
    assert_eq!(
        sets(&item, true, &item, true),
        0,
        "a function under a test's cfg"
    );
    let inner = format!("mod helpers {{ #![cfg(test)]\n{HOST} }}");
    assert_eq!(
        sets(&inner, true, &inner, true),
        0,
        "a function of a module whose own attribute is a test's cfg"
    );
}

#[test]
fn a_constant_of_the_file_is_read_as_its_value() {
    let says = |word: &str| {
        format!(
            "const WORDS: [&str; 1] = [\"{word}\"];\nfn says(at: usize) -> Option<&'static str> {{ WORDS.get(at).copied() }}"
        )
    };
    assert_eq!(
        sets(&says("x"), true, &says("y"), true),
        0,
        "each file's own table, read alike"
    );
    assert_eq!(
        sets(&says("x"), true, &says("x"), true),
        1,
        "one table in two files, read alike"
    );
}

#[test]
fn a_function_of_the_file_handed_on_is_read_as_its_body() {
    let named = |byte: &str| {
        format!(
            "fn byte(b: u8) -> bool {{ b.{byte}() }}\nfn is_name(name: &str) -> bool {{ !name.is_empty() && name.bytes().all(byte) }}"
        )
    };
    assert_eq!(
        sets(
            &named("is_ascii_digit"),
            true,
            &named("is_ascii_alphabetic"),
            true
        ),
        0,
        "helpers of their own, handed on alike"
    );
    assert_eq!(
        sets(
            &named("is_ascii_digit"),
            true,
            &named("is_ascii_digit"),
            true
        ),
        1,
        "copies of one helper, handed on alike"
    );
    let filtered = |name: &str| {
        format!(
            "fn first(a: &[&[u8]]) -> usize {{ a.iter().filter(|{name}| {name}.len() > 1).count() }}"
        )
    };
    let shadowed = format!(
        "fn valid(b: &[u8]) -> bool {{ b.is_empty() }}\n{}",
        filtered("valid")
    );
    assert_eq!(
        pairs(&shadowed, &filtered("kept")),
        ["one.rs:first ~ other.rs:first"],
        "a closure's parameter hides a function of its name"
    );
    let bound = |name: &str| {
        format!(
            "fn first(a: &[u8]) -> usize {{ let {name} = a.len(); for b in a {{ if *b > 1 {{ return {name}; }} }} {name} + 1 }}"
        )
    };
    let shadowed = format!(
        "fn valid(b: &[u8]) -> bool {{ b.is_empty() }}\n{}",
        bound("valid")
    );
    assert_eq!(
        pairs(&shadowed, &bound("kept")),
        ["one.rs:first ~ other.rs:first"],
        "a local hides a function of its name"
    );
}

#[test]
fn two_functions_of_one_file_are_not_a_pair() {
    let text = format!("{SUM}\n{}", SUM.replace("first", "second"));
    assert_eq!(copies(&functions("one.rs", &text, false)).len(), 0);
}

#[test]
fn a_function_is_named_by_what_it_is_written_in() {
    let text = "\
fn free() {}
impl<T: Clone> Wrapper<T> where T: Default { fn new() {} }
impl Pair<A, B> { fn pair() {} }
impl fmt::Display for Quoted<'_> { fn fmt(&self) {} }
trait Shown { fn shown(&self) -> u8 { 1 } fn bare(&self); fn after(&self) {} }
trait Bounded: Clone { fn bounded(&self) {} }
trait Called: for<'a> Fn(&'a u8) { fn called(&self) {} }
mod inner { fn helper() { fn nested() {} } }
#[cfg(a)] fn twice() {}
#[cfg(not(a))] fn twice() {}
type Pointer = fn(u8) -> u8;
fn takes(f: impl Fn() -> u8) {}
type Hidden = impl Sized;
fn unhidden() {}
";
    let labels: Vec<String> = functions("f.rs", text, false)
        .iter()
        .map(Function::label)
        .collect();
    assert_eq!(
        labels,
        [
            "f.rs:free",
            "f.rs:Wrapper::new",
            "f.rs:Pair::pair",
            "f.rs:<Quoted as Display>::fmt",
            "f.rs:Shown::shown",
            "f.rs:Shown::after",
            "f.rs:Bounded::bounded",
            "f.rs:Called::called",
            "f.rs:inner::helper",
            "f.rs:inner::helper::nested",
            "f.rs:twice",
            "f.rs:twice#2",
            "f.rs:takes",
            "f.rs:unhidden",
        ]
    );
    assert_eq!(functions("f.rs", "fn a( {", false), [], "what is not Rust");
    assert_eq!(
        functions("f.rs", "fn a() {}\nimpl A", false)
            .iter()
            .map(Function::label)
            .collect::<Vec<_>>(),
        ["f.rs:a"],
        "an `impl` that the text ends before its body"
    );
}

/// A group of no delimiters is what a macro's expansion holds, and never
/// a source file: its tokens are written as they are, between no marks.
#[test]
fn a_group_without_delimiters_is_written_as_its_tokens() {
    let tokens = trees("a + b".parse().unwrap());
    let invisible = TokenTree::Group(proc_macro2::Group::new(
        Delimiter::None,
        tokens.iter().cloned().collect(),
    ));
    let (mut plain, mut grouped) = (Vec::new(), Vec::new());
    let kept = BTreeSet::new();
    write(&tokens, None, &mut Names::new(&kept), &mut plain);
    write(&[invisible], None, &mut Names::new(&kept), &mut grouped);
    assert_eq!(plain, ["$0", "+", "$1"]);
    assert_eq!(grouped, ["", "$0", "+", "$1", ""]);
}

/// A crate root outside the package's directory is read beside what lies
/// under it, and one inside it is read once.
#[test]
fn a_root_outside_the_directory_is_read_with_what_is_under_it() {
    let scratch = lunarlight_testkit::Scratch::new("lunarlight-arch-twice-files")
        .expect("the directory is made");
    for path in ["crates/a/src/lib.rs", "shared/root.rs"] {
        scratch.write(path, "").expect("the file is written");
    }
    let directory = scratch.join("crates/a");
    let package = Package {
        roots: vec![directory.join("src/lib.rs"), scratch.join("shared/root.rs")],
        directory: directory.clone(),
        ..Package::default()
    };
    assert_eq!(
        files(&package).expect("every file is read"),
        [directory.join("src/lib.rs"), scratch.join("shared/root.rs")]
    );
}

/// A directory with a manifest of its own is a package to itself, and so
/// is a project a host's tests build, whose manifest is kept as
/// `Cargo.toml.txt`: neither is read with the package around it.
#[test]
fn a_package_within_the_directory_is_not_read_with_it() {
    let scratch = lunarlight_testkit::Scratch::new("lunarlight-arch-twice-apart")
        .expect("the directory is made");
    for path in [
        "crates/a/src/lib.rs",
        "crates/a/tests/inner/Cargo.toml",
        "crates/a/tests/inner/src/lib.rs",
        "crates/a/tests/starter/notes/Cargo.toml.txt",
        "crates/a/tests/starter/notes/src/lib.rs",
        "crates/a/tests/starter.rs",
        "crates/a/target/debug/build.rs",
    ] {
        scratch.write(path, "").expect("the file is written");
    }
    let directory = scratch.join("crates/a");
    let package = Package {
        roots: vec![directory.join("src/lib.rs")],
        directory: directory.clone(),
        ..Package::default()
    };
    assert_eq!(
        files(&package).expect("every file is read"),
        [
            directory.join("src/lib.rs"),
            directory.join("tests/starter.rs")
        ]
    );
}

/// A list that cannot be read is all the rule says, and no source is read
/// for it.
#[test]
fn a_list_that_cannot_be_read_is_named_before_a_source_is_read() {
    let nowhere = Path::new("/nowhere");
    let workspace = Workspace {
        root: nowhere.to_path_buf(),
        packages: vec![Package {
            directory: nowhere.to_path_buf(),
            roots: vec![nowhere.join("src/lib.rs")],
            ..Package::default()
        }],
    };
    assert_eq!(
        findings(&workspace, "a.rs:f\nb.rs:g\n").map_err(|error| error.to_string()),
        Ok(vec![
            "line 1: a group of known copies says why they are there in a `#` line above it"
                .to_owned()
        ])
    );
    assert!(
        findings(&workspace, "").is_err(),
        "a list that reads is checked against the sources"
    );
}

#[test]
fn the_list_is_read_as_groups_each_with_its_reason() {
    assert_eq!(
        known("# Q1: one.\n# More of it.\na.rs:x\nb.rs:y\n\n# Q2\nc.rs:z\nd.rs:w"),
        Ok(vec![
            Known {
                reason: "Q1: one. More of it.".to_owned(),
                labels: vec!["a.rs:x".to_owned(), "b.rs:y".to_owned()],
            },
            Known {
                reason: "Q2".to_owned(),
                labels: vec!["c.rs:z".to_owned(), "d.rs:w".to_owned()],
            },
        ])
    );
    assert_eq!(known(""), Ok(Vec::new()));
    assert_eq!(
        known("# What the list is.\n\n"),
        Ok(Vec::new()),
        "comment lines alone"
    );
    assert_eq!(
        known("a.rs:x\nb.rs:y\n"),
        Err(vec![
            "line 1: a group of known copies says why they are there in a `#` line above it"
                .to_owned()
        ])
    );
    assert_eq!(
        known("\n# Q1\na.rs:x\n"),
        Err(vec![
            "line 2: a group of known copies names at least two functions".to_owned()
        ])
    );
    assert_eq!(
        known("# Q1\na.rs:x\n# more\nb.rs:y\n"),
        Err(vec![
            "line 3: a group's reason is written above its labels".to_owned()
        ])
    );
}

#[test]
fn a_pair_the_list_does_not_hold_fails_and_so_does_a_line_that_is_no_copy_any_more() {
    let mut read = Vec::new();
    for name in ["a", "b", "c"] {
        read.extend(functions(
            &format!("{name}.rs"),
            &format!("\n{}", SUM.replace("first", name)),
            false,
        ));
    }
    let found = copies(&read);
    let list = |text: &str| known(text).unwrap();
    assert_eq!(
        compare(&found, &list("# Q1\na.rs:a\nb.rs:b\nc.rs:c")),
        Vec::<String>::new()
    );
    assert_eq!(
        compare(&found, &list("# Q1\na.rs:a\nb.rs:b\nd.rs:d")),
        [
            "a.rs:2: `a` is written again at c.rs:2 as `c`; call one from the other, or move it to a crate at or below both (SPEC 2.2) and call it from each",
            "b.rs:2: `b` is written again at c.rs:2 as `c`; call one from the other, or move it to a crate at or below both (SPEC 2.2) and call it from each",
            "the known copy d.rs:d is not the copy of another of its group any more; take its line out of the list",
        ]
    );
    assert_eq!(
        compare(
            &found,
            &list("# Q1\na.rs:a\nb.rs:b\n\n# Q2\nc.rs:c\nd.rs:d")
        )
        .len(),
        4,
        "copies in two groups are a pair no group holds"
    );
}

/// How many sets of copies two shipped files hold where each declares
/// `constant` and reads `N` the same way.
fn read_alike(one: &str, other: &str) -> usize {
    let reads = |constant: &str| {
        format!("{constant}\nfn says(at: u32) -> u32 {{ u32::from(N).saturating_add(at).min(9) }}")
    };
    sets(&reads(one), true, &reads(other), true)
}

#[test]
fn a_constant_is_read_from_its_value_alone() {
    assert_eq!(
        read_alike("const N: u8 = 1 + 2;", "const N: u8 = 1 + 3;"),
        0,
        "two values"
    );
    assert_eq!(
        read_alike("const N: u8 = 1 + 2;", "const N: u16 = 1 + 2;"),
        1,
        "one value of two types"
    );
    assert_eq!(
        read_alike(
            "const N: Option<u8> = Some(1);",
            "const N: Option<u8> = Some(2);"
        ),
        0,
        "a value after a type's angle brackets"
    );
    assert_eq!(
        read_alike(
            "const N: PhantomData<dyn Iterator<Item = u8>> = PhantomData;",
            "const N: PhantomData<dyn Iterator<Item = u16>> = PhantomData;"
        ),
        1,
        "an `=` in a type's angle brackets"
    );
    assert_eq!(
        read_alike(
            "const N: &dyn Tr<fn() -> u8, Out = u16> = &X;",
            "const N: &dyn Tr<fn() -> u8, Out = u32> = &X;"
        ),
        1,
        "an `=` in a type's angle brackets after the arrow of a function's type"
    );
    assert_eq!(
        read_alike("static mut N: u8 = 1;", "static mut N: u8 = 2;"),
        0,
        "a static that can be changed"
    );
    assert_eq!(
        read_alike(
            "const M: u8;\nconst N: u8 = 1;",
            "const M: u8;\nconst N: u8 = 2;"
        ),
        0,
        "a constant after one with no value"
    );
    let written = "macro_rules! table { ($name:ident) => { const $name: u8 = 0; }; }";
    assert_eq!(
        read_alike(
            &format!("{written}\nconst N: u8 = 1;"),
            &format!("{written}\nconst N: u8 = 2;")
        ),
        0,
        "a constant after one a macro writes"
    );
}

#[test]
fn an_unnamed_constant_marks_no_name() {
    let file = |checked: &str| {
        format!(
            "const _: () = assert!({checked});\nfn first(at: u32) -> u32 {{ let _ = at.min(1); at.saturating_add(2) }}"
        )
    };
    assert_eq!(sets(&file("true"), true, &file("false"), true), 1);
}

#[test]
fn a_function_of_a_constant_s_block_is_one_of_the_file() {
    let file = |name: &str| {
        format!(
            "const N: u8 = {{ fn {name}(b: &[u8]) -> usize {{ b.iter().filter(|c| **c > 1).count() }} 1 }};"
        )
    };
    assert_eq!(
        pairs(&file("first"), &file("second")),
        ["one.rs:first ~ other.rs:second"]
    );
    let labels: Vec<String> = functions("f.rs", &file("first"), true)
        .iter()
        .map(Function::label)
        .collect();
    assert_eq!(labels, ["f.rs:first"]);
}

#[test]
fn a_function_s_name_as_a_field_a_path_or_a_macro_is_kept_as_written() {
    let file = |byte: &str| {
        format!(
            "fn byte(b: u8) -> bool {{ b.{byte}() }}\nfn first(a: &[u8]) -> Out {{ Out {{ byte: a.len(), most: byte::MOST, all: byte!(a) }} }}"
        )
    };
    assert_eq!(
        sets(
            &file("is_ascii_digit"),
            true,
            &file("is_ascii_alphabetic"),
            true
        ),
        1
    );
}

#[test]
fn a_module_that_leads_a_let_s_path_is_kept_as_written() {
    // `let inner::Pair(b, c)` reaches an item through `inner`, which binds
    // nothing, though a `let` before a name followed by one `:` binds it.
    let file = |module: &str| {
        format!(
            "fn first(a: Pairs) -> usize {{ let {module}::Pair(b, c) = a.pair(); usize::from(b) + usize::from(c) + 1 }}"
        )
    };
    assert_eq!(sets(&file("inner"), true, &file("inner"), true), 1);
    assert_eq!(sets(&file("inner"), true, &file("outer"), true), 0);
}

#[test]
fn a_pattern_of_the_parameters_binds_its_names_in_their_order() {
    let body = |one: &str, other: &str| {
        format!("{{ {other}.pow(2) + {one}.pow(3) + {other}.pow(4) + {one}.pow(5) }}")
    };
    assert_eq!(
        pairs(
            &format!("fn first((a, b): (u32, u32)) -> u32 {}", body("a", "b")),
            &format!("fn second((a, b): (u32, u32)) -> u32 {}", body("b", "a")),
        ),
        Vec::<String>::new(),
        "the names of a tuple swapped"
    );
    assert_eq!(
        pairs(
            &format!("fn first(mut a: u32, b: u32) -> u32 {}", body("a", "b")),
            &format!("fn second(a: u32, mut b: u32) -> u32 {}", body("a", "b")),
        ),
        ["one.rs:first ~ other.rs:second"],
        "`mut` binds no name"
    );
}

#[test]
fn each_pattern_hides_a_function_of_its_name() {
    let forms: [fn(&str) -> String; 13] = [
        |name| {
            format!(
                "fn first(a: Wrapper) -> usize {{ let Wrapper::Of({name}) = a; {name}.saturating_add(1) }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ let {name}; if a.is_empty() {{ {name} = 1 }} else {{ {name} = a.len() }} {name} + 2 }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ let check = |{name}| *{name} > 1; a.iter().filter(|b| check(b)).count() }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ a.iter().fold(0, |{name}, b| {name} + usize::from(*b)) }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ let count = move |{name}| {name} + a.len(); count(1) }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ match a.first() {{ Some({name}) => usize::from(*{name}), None => 0 }} }}"
            )
        },
        // A bar that leads an arm after a comma opens no closure: no bar
        // closes it.
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ match a.first() {{ None => 0, | Some({name}) => usize::from(*{name}) }} }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ a.iter().filter(|{name}: &&u8| **{name} > 1).count() }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ a.iter().fold(0, |b, {name}| b + usize::from(*{name})) }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ a.iter().fold(0, |b: usize, {name}: &u8| b + usize::from(*{name})) }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[u8]) -> usize {{ a.iter().fold(0, |b: usize, {name}| b + usize::from(*{name})) }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[(u8, u8)]) -> usize {{ a.iter().map(|&(b, {name}): &(u8, u8)| usize::from(b) + usize::from({name})).sum() }}"
            )
        },
        |name| {
            format!(
                "fn first(a: &[inner::Pair]) -> usize {{ a.iter().map(|&inner::Pair(b, {name}): &inner::Pair| usize::from(b) + usize::from({name})).sum() }}"
            )
        },
    ];
    for form in forms {
        let shadowed = format!(
            "fn valid(b: &[u8]) -> bool {{ b.is_empty() }}\n{}",
            form("valid")
        );
        assert_eq!(
            sets(&shadowed, true, &form("kept"), true),
            1,
            "{}",
            form("valid")
        );
    }
}

#[test]
fn a_typed_closure_parameter_is_a_name_it_binds() {
    let folded = |first: &str, second: &str| {
        format!(
            "fn first(a: &[u8]) -> usize {{ a.iter().fold(0, |{first}: usize, {second}: &u8| {first} + usize::from(*{second})) }}"
        )
    };
    assert_eq!(
        pairs(&folded("b", "c"), &folded("total", "byte")),
        ["one.rs:first ~ other.rs:first"]
    );
}

#[test]
fn a_name_after_a_closure_s_parameters_is_read_as_it_is_written() {
    // `count` and `total` are called, so each is written as itself and
    // the two bodies differ, as they would without the closure.
    let file = |called: &str| {
        format!(
            "fn first(a: &[u8]) -> usize {{ a.iter().map(|b| {called}(*b)).sum::<usize>() + 1 }}"
        )
    };
    assert_eq!(sets(&file("count"), true, &file("total"), true), 0);
}

#[test]
fn a_closure_parameter_s_type_binds_no_name() {
    // A comma between a type's `<` and `>`, after an `->` among them, parts
    // no parameter, so `valid` is no pattern and is read as the function.
    let file = |byte: &str| {
        format!(
            "fn valid(b: &u8) -> bool {{ b.{byte}() }}\nfn first(a: &[u8]) -> usize {{ let check = |m: Map<fn() -> u8, valid>| m.len(); a.iter().filter(valid).count() + check(Map::new()) }}"
        )
    };
    assert_eq!(
        sets(
            &file("is_ascii_digit"),
            true,
            &file("is_ascii_alphabetic"),
            true
        ),
        0
    );
}

#[test]
fn a_match_arm_s_pattern_starts_after_the_arm_before_it() {
    let arms = [
        "None => a.iter().filter(valid).count(), Some(b) => usize::from(*b)",
        "None => { a.iter().filter(valid).count() } Some(b) => usize::from(*b)",
    ];
    for arms in arms {
        let file = |byte: &str| {
            format!(
                "fn valid(b: &u8) -> bool {{ b.{byte}() }}\nfn first(a: &[u8]) -> usize {{ match a.first() {{ {arms} }} }}"
            )
        };
        assert_eq!(
            sets(
                &file("is_ascii_digit"),
                true,
                &file("is_ascii_alphabetic"),
                true
            ),
            0,
            "{arms}"
        );
    }
}

#[test]
fn a_comparison_and_a_bitwise_or_bind_no_name() {
    let bodies = [
        "a.iter().filter(valid).count() > 1",
        "let n = a.iter().filter(valid).count() | 1; n > 2",
    ];
    for body in bodies {
        let file = |byte: &str| {
            format!(
                "fn valid(b: &u8) -> bool {{ b.{byte}() }}\nfn first(a: &[u8]) -> bool {{ {body} }}"
            )
        };
        assert_eq!(
            sets(
                &file("is_ascii_digit"),
                true,
                &file("is_ascii_alphabetic"),
                true
            ),
            0,
            "{body}"
        );
    }
}

#[test]
fn a_call_through_another_path_is_no_call_of_the_file_s_method() {
    let methods = BTreeMap::from([("read", 1)]);
    let free = BTreeMap::from([("read", 2)]);
    let (named, values) = (BTreeMap::new(), BTreeMap::new());
    let marks = Marks {
        free: &free,
        methods: &methods,
        named: &named,
        values: &values,
    };
    let body = |tokens: &[&str]| -> Vec<String> {
        let body: Vec<String> = tokens.iter().map(|token| (*token).to_owned()).collect();
        resolved(&body, &marks)
    };
    assert_eq!(
        body(&["other", ":", ":", "read", "(", ")"]),
        ["other", ":", ":", "read", "(", ")"],
        "a function of a module the file does not name"
    );
    assert_eq!(
        body(&["Self", ":", ":", "read", "(", ")"])[3],
        format!("read@{:016x}", 1),
        "a method of its own, by its type"
    );
}
