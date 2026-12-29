use super::*;

fn is_whole(code: &str) -> bool {
    answer(&Guard::default(), code)
}

/// What `guard` answers for `code`, where an answer that is not `Ok` is
/// the one the parser is told a statement goes on with.
fn answer(guard: &Guard, code: &str) -> bool {
    match guard.whole(code) {
        MdxSignal::Ok => true,
        MdxSignal::Eof(reason, source, rule) => {
            assert_eq!(reason, "the import or export goes on");
            assert_eq!(*source, "lunarlight-markdown");
            assert_eq!(*rule, "unexpected-eof");
            false
        }
        MdxSignal::Error(..) => panic!("{code:?} is never refused"),
    }
}

#[test]
fn a_statement_with_its_brackets_closed_is_whole() {
    for code in [
        "import a from 'b'",
        "export const a = { b: [1, (2)] }",
        "export const a = 1 // {",
        "export const a = '{' + \"[\" + `(`",
        "export const a = /* { */ 1",
        "export const a = '\\'' + \"\\\"\"",
        "export const a = `a\nb` /* c\nd */",
        "",
        "export const é = '€'",
    ] {
        assert!(is_whole(code), "{code:?}");
    }
}

#[test]
fn a_statement_that_goes_on_is_not_whole() {
    for code in [
        "export const a = {",
        "export const a = [1,",
        "export const a = (",
        "export const a = '",
        "export const a = \"\\\"",
        "export const a = `",
        "export const a = /*",
        // The `*` of `/*` does not also close it.
        "export const a = /*/",
        "export const a = 'b\\",
        // The `/` of `*/` does not also open a comment.
        "export const a = /* *//* b",
    ] {
        assert!(!is_whole(code), "{code:?}");
    }
}

#[test]
fn a_closing_bracket_too_many_is_whole_for_the_parser_to_judge() {
    assert!(is_whole("export const a = 1 }"));
    assert!(!is_whole("export const a = } {{"));
}

#[test]
fn a_backslash_passes_over_the_whole_character_after_it() {
    assert!(is_whole("export const a = '\\€' + '😀'"));
    assert!(!is_whole("export const a = '\\€"));
}

/// The statements of the tests above, and one across blank lines.
const STATEMENTS: [&str; 22] = [
    "import a from 'b'",
    "export const a = { b: [1, (2)] }",
    "export const a = 1 // {",
    "export const a = '{' + \"[\" + `(`",
    "export const a = /* { */ 1",
    "export const a = '\\'' + \"\\\"\"",
    "export const a = `a\nb` /* c\nd */",
    "export const é = '€'",
    "export const a = {",
    "export const a = [1,",
    "export const a = '",
    "export const a = \"\\\"",
    "export const a = `",
    "export const a = /*",
    "export const a = /*/",
    "export const a = 'b\\",
    "export const a = /* *//* b",
    "export const a = 1 }",
    "export const a = } {{",
    "export const a = '\\€' + '😀'",
    "export const a = '\\€",
    "export const a = {\n\n'}' // }\n\n/* } */\n\n}",
];

#[test]
fn a_statement_asked_about_again_with_more_is_answered_as_if_read_whole() {
    for code in STATEMENTS {
        let fresh = is_whole(code);
        for (cut, _) in code.char_indices().skip(1) {
            let guard = Guard::default();
            // Each part the parser asks about first goes on, as the parser
            // asks again only about a statement that does.
            let first = code.get(..cut).unwrap_or_default();
            if !answer(&guard, first) {
                assert_eq!(answer(&guard, code), fresh, "{first:?} then {code:?}");
            }
        }
    }
}

#[test]
fn a_statement_asked_about_line_by_line_is_read_once() {
    let guard = Guard::default();
    let mut code = String::from("export const a = {");
    for _ in 0..1000 {
        assert!(!answer(&guard, &code));
        // All but the last character is kept, and read no more.
        assert_eq!(guard.held.get().read, code.len().saturating_sub(1));
        code.push_str("\nx\n");
    }
    code.push('}');
    assert!(answer(&guard, &code));
}

#[test]
fn a_statement_after_a_whole_one_is_read_from_its_start() {
    let guard = Guard::default();
    assert!(answer(&guard, "export const a = {}"));
    // Read from where the last one stopped, inside its brackets, this one
    // would go on.
    assert!(answer(&guard, "import b from 'c' // and more"));
}

#[test]
fn a_statement_that_ends_before_what_was_read_is_read_from_its_start() {
    let guard = Guard::default();
    // Read to the last `{`, inside the first.
    assert!(!answer(&guard, "export const a = {{"));
    assert!(answer(&guard, "ab"));
    assert!(!answer(&guard, "export const a = {{"));
    // Its 18th byte is inside a character.
    assert!(answer(&guard, "a€€€€€€€"));
}
