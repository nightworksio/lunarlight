use super::super::functions;
use super::super::tests::pairs;
use super::FORMATS;

/// A function that takes `LOCAL` and joins what `WRITTEN` makes of it.
const SAID: &str = "fn first(LOCAL: &[u32], most: usize) -> String { let mut all = String::new(); for each in LOCAL { all.push_str(&WRITTEN); } all.truncate(most); all }";

/// [`SAID`] over a parameter called `local`, with `written` in it.
fn said(local: &str, written: &str) -> String {
    SAID.replace("LOCAL", local).replace("WRITTEN", written)
}

/// The pairs between [`SAID`] over `name` with `written` in it, and over
/// `text` with `written` in it, each `name` of it written `text`.
fn renamed(written: &str) -> Vec<String> {
    pairs(
        &said("name", written),
        &said("text", &written.replace("name", "text")),
    )
}

/// The pairs between [`SAID`] over `name` and over `text`, both with
/// `written` in it as it is.
fn unchanged(written: &str) -> Vec<String> {
    pairs(&said("name", written), &said("text", written))
}

const SAID_TWICE: [&str; 1] = ["one.rs:first ~ other.rs:first"];

#[test]
fn a_local_captured_in_a_format_string_is_a_name_it_binds() {
    for written in [
        "format!(\"{name}{each}\")",
        "format!(\"<{name:?}> {each:>8}\")",
        "format!(\"{name:>most$} {each:0most$.most$?}\", most = most)",
        "std::format!(\"{name}\")",
        "write!(all, \"{name}\")",
        "assert!(most > 0, \"{name}\")",
        "assert_eq!(most, 0, \"{name}\")",
        "format!(\"{{{name}}}\")",
        "format!(\"{LIMIT}{name}\")",
        "format!(r\"\\{name}\")",
        "format!(r#\"\"{name}\"\"#)",
        "format!(\"\\\\{name}\\n{name}\\u{e9}{name}\")",
    ] {
        assert_eq!(renamed(written), SAID_TWICE, "{written}");
        assert_eq!(
            unchanged(written),
            Vec::<String>::new(),
            "{written}: the name of another function's local is no name of this one's"
        );
    }
}

#[test]
fn what_a_format_string_says_beside_its_captures_is_kept() {
    let one = said("name", "format!(\"{name}-{each}\")");
    for other in [
        "format!(\"{text}+{each}\")",
        "format!(\"{text:?}-{each}\")",
        "format!(\"{text}-{each:?}\")",
        "format!(\"{text}-{each} \")",
        "format!(\"{each}-{text}\")",
        "format!(\"{text}-{most}\")",
    ] {
        assert_eq!(
            pairs(&one, &said("text", other)),
            Vec::<String>::new(),
            "{other}"
        );
    }
    assert_eq!(
        pairs(&one, &said("text", "format!(\"{text}-{each}\")")),
        SAID_TWICE
    );
}

#[test]
fn a_string_that_is_no_format_string_is_kept_whole() {
    for written in [
        // An escaped brace.
        "format!(\"{{name}}\")",
        // Not a string, not an argument whole, and not the format string.
        "assert!(most > 0, b\"{name}\")",
        "assert!(most > 0, kind == \"{name}\")",
        "assert!(most > 0, \"{name}\".len() > most)",
        "assert_eq!(all, \"{name}\")",
        "format!(\"{}\", \"{name}\")",
        // A method, a call of what a group answers, a function named as a
        // macro is, and a macro the list does not hold.
        "all.replace(\"{name}\", \"\")",
        "(most)(\"{name}\")",
        "assert(most > 0, \"{name}\")",
        "bail!(\"{name}\")",
    ] {
        assert_eq!(unchanged(written), SAID_TWICE, "{written}");
        assert_eq!(renamed(written), Vec::<String>::new(), "{written}");
    }
}

#[test]
fn every_macro_of_the_list_is_read_past_the_arguments_before_its_format_string() {
    for (name, before) in FORMATS {
        let called =
            |arguments: usize| format!("{name}!({}\"{{name}}\")", "most, ".repeat(arguments));
        assert_eq!(renamed(&called(*before)), SAID_TWICE, "{name}");
        assert_eq!(renamed(&called(*before + 1)), SAID_TWICE, "{name}");
        if let Some(fewer) = before.checked_sub(1) {
            assert_eq!(renamed(&called(fewer)), Vec::<String>::new(), "{name}");
        }
    }
}

/// The string literals of the one function `text` holds, as its normal
/// form writes them.
fn strings(text: &str) -> Vec<String> {
    functions("a.rs", text, false)
        .into_iter()
        .flat_map(|function| function.body)
        .filter(|token| token.contains('"'))
        .collect()
}

#[test]
fn a_capture_is_written_as_its_place_and_all_else_of_its_string_as_it_is() {
    let cases = [
        ("{name}", "{$0}"),
        ("{name:?}", "{$0:?}"),
        ("{name:>8}", "{$0:>8}"),
        ("{name:>width$}", "{$0:>$1$}"),
        ("{name:w<width$}", "{$0:w<$1$}"),
        ("{name:0width$.at_most$?}", "{$0:0$1$.$2$?}"),
        ("{name::^width$}", "{$0::^$1$}"),
        ("{0:>1$}", "{0:>1$}"),
        ("{:width$}", "{:$1$}"),
        ("{}", "{}"),
        ("{LIMIT:>LIMIT$}", "{LIMIT:>LIMIT$}"),
        ("{other:other$}", "{other:other$}"),
        ("{{name}}", "{{name}}"),
        ("{{{name}}}", "{{{$0}}}"),
        ("}}{name}", "}}{$0}"),
        ("\\u{a}{at_most}", "\\u{a}{$2}"),
        ("\\\\{name}\\\"{width}", "\\\\{$0}\\\"{$1}"),
    ];
    for (written, normal) in cases {
        let text = format!(
            "fn f(name: &str, width: usize, at_most: usize) -> String {{ format!(\"{written}\", name, width, at_most) }}"
        );
        assert_eq!(strings(&text), [format!("\"{normal}\"")], "{written}");
    }
    let raw = "fn f(a: &str) -> String { format!(r#\"\\u{a}\"{a}\"\"#) }";
    assert_eq!(strings(raw), ["r#\"\\u{$0}\"{$0}\"\"#"]);
    let cooked = "fn f(a: &str) -> String { format!(\"\\u{a}{a}\") }";
    assert_eq!(strings(cooked), ["\"\\u{a}{$0}\""]);
}
