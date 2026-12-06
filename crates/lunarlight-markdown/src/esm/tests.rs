use super::*;

fn is_whole(code: &str) -> bool {
    match whole(code) {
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
