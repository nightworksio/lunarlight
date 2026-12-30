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

#[test]
fn a_slash_where_a_value_may_stand_starts_a_regular_expression() {
    for code in [
        "export const re = /'/;",
        "export const re = /[/'\"]/g",
        "export const re = /\\/'/",
        "export const a = f(/`/, x)",
        "export function f() { return /'/.test(x) }",
        "export default /'/",
        "export const a = [/{/]",
        "export const a = /* */ /'/",
        "export function f() {} /'/",
        "export const a = b instanceof /'/",
        // After a value, a slash is a division: read as a regular
        // expression, each would end within the string after it.
        "export const a = b / 2 + '/'",
        "export const a = (1) / 2 + '/'",
        "export const a = x[0] / 2 + '/'",
        "export const a = 'x' / 2 + '/'",
        "export const a = /x/ / 2 + '/'",
        "export const a = /[/]/ / 2 + '/'",
        "export const a = returned / 2 + '/'",
        "export const a = é / 2 + '/'",
        "export const a = b /* */ / 2 + '/'",
        "export const a = <i/> / 2 + '/'",
        // A regular expression holds no line end.
        "export const a = /'\nconst b = 1",
        "export const a = /['\nconst b = 1",
    ] {
        assert!(is_whole(code), "{code:?}");
    }
    for code in [
        "export const re = /'/; const a = {",
        "export const re = /\\//; const a = '",
        "export const re = /[\\]/]/; const a = (",
        "export const a = b / '",
        "export const a = /x",
    ] {
        assert!(!is_whole(code), "{code:?}");
    }
}

#[test]
fn a_quote_in_the_text_of_an_element_is_a_character() {
    for code in [
        "export const T = () => <p>don't</p>",
        "export const T = <>it's</>",
        "export const T = <a href=\"x'\" title='\\'>'</a>",
        "export const T = <a><b>'</b>\"<br/></a>",
        "export const T = <p>{'}'} isn't {x > 1 ? <b>'</b> : \"'\"}</p>",
        "export const T = <p a={{ b: '}' }}>'</p>",
        "export function f() { return <p>'</p> }",
        "export const T = [<i/>, <i />]",
        "export const T = <a>{<b/>}<c>'</c></a>",
        // After a value, `<` is a comparison.
        "export const a = b <c",
        "export const a = (b) <c",
        "export const a = 1 < 2",
    ] {
        assert!(is_whole(code), "{code:?}");
    }
    for code in [
        "export const T = <p>don't",
        "export const T = <p>'</p",
        "export const T = <p title='",
        "export const T = <p>{'",
        "export const T = <p>{x",
        "export const T = <p a={",
        "export const T = <a><b>'</b>",
        "export const T = <a",
    ] {
        assert!(!is_whole(code), "{code:?}");
    }
}

#[test]
fn a_line_comment_ends_at_a_carriage_return() {
    assert!(!is_whole("export const a = { // x\r'\r"));
    assert!(is_whole("export const a = { // x\r}"));
    assert!(!is_whole("export const a = { // x\r"));
}

/// The statements of the tests above, and one across blank lines.
const STATEMENTS: [&str; 30] = [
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
    "export const re = /[/'\"]/g",
    "export const a = b / 2 + '/'",
    "export const a = returned / 2 + '/'",
    "export const T = () => <p>don't</p>",
    "export const T = <p>{'}'} isn't {x > 1 ? <b>'</b> : \"'\"}</p>",
    "export const T = <p a={{ b: '}' }}>'</p>",
    "export const a = b <c",
    "export const T = <a><b>'</b>",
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
        let held = guard.held.take();
        assert_eq!(held.read, code.len().saturating_sub(1));
        guard.held.set(held);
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
