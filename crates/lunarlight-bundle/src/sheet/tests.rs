use super::*;

/// `sheet` at `/css/style.css`, whose files `/a.png` and `/css/b.woff2` have
/// other names.
fn renamed(sheet: &str) -> String {
    rewritten(sheet, "/css/style.css", |path| match path {
        "/a.png" => Some("/a-1.png".to_owned()),
        "/css/b.woff2" => Some("/css/b-2.woff2".to_owned()),
        _ => None,
    })
}

#[test]
fn an_address_leads_from_its_sheet_and_one_elsewhere_is_none_of_the_app_s() {
    for (address, path, more) in [
        ("b.woff2?v#x", "/css/b.woff2", "?v#x"),
        ("../a.png", "/a.png", ""),
        ("/a.png#x", "/a.png", "#x"),
    ] {
        let led = own(address, "/css/style.css");
        assert_eq!(led, Some((path.to_owned(), more)), "{address}");
    }
    for address in [
        "",
        "#x",
        "?v",
        "//cdn.example/a.png",
        "https://cdn.example/a.png",
        "data:image/png,a",
        "a\\b.png",
    ] {
        assert_eq!(own(address, "/css/style.css"), None, "{address}");
    }
}

#[test]
fn a_name_is_as_long_as_its_escapes_and_ends_at_what_follows_one() {
    for (text, length) in [
        ("url(x)", 3),
        ("a\\62(x)", 4),
        ("a\\62 b(x)", 6),
        ("a\\(b)", 4),
        ("\\62", 3),
    ] {
        assert_eq!(named(text), length, "{text}");
    }
}

#[test]
fn an_address_in_no_quotes_is_one_word_with_no_control_in_it() {
    let (spaces, said, length, whole) = unquoted(" a\\ b )x").unwrap();
    assert_eq!((spaces, said.as_str(), length, whole), (1, "a b", 4, 7));
    for text in ["a\u{1}b)", "a\u{7f})", "a b)", "a\"b)", "a'b)", "a(b)", "a"] {
        assert!(unquoted(text).is_none(), "{text:?}");
    }
}

#[test]
fn a_text_in_quotes_ends_on_its_line_unless_the_line_s_end_is_escaped() {
    let read = |text| quoted(text, '"');
    assert_eq!(read("a'b\"c"), Some(("a'b".to_owned(), 3)));
    assert_eq!(read("a\\\nb\"c"), Some(("ab".to_owned(), 4)));
    for text in ["a\nb\"", "a\rb\"", "a\u{c}b\"", "a"] {
        assert_eq!(read(text), None, "{text:?}");
    }
}

#[test]
fn an_address_is_read_in_quotes_and_in_none() {
    for (sheet, expected) in [
        ("url(/a.png)", "url(/a-1.png)"),
        ("URL(/a.png)", "URL(/a-1.png)"),
        ("url( \n/a.png\t)x", "url( \n/a-1.png\t)x"),
        ("url(\"/a.png\")", "url(\"/a-1.png\")"),
        ("url( '/a.png' )", "url( '/a-1.png' )"),
        ("@import \"/a.png\";", "@import \"/a-1.png\";"),
        (
            "p{a:url(/a.png)}q{b:url(/a.png)}",
            "p{a:url(/a-1.png)}q{b:url(/a-1.png)}",
        ),
        ("é url(/a.png)", "é url(/a-1.png)"),
    ] {
        assert_eq!(renamed(sheet), expected);
    }
}

#[test]
fn an_escape_is_read_as_what_it_says() {
    for sheet in [
        r"url(/\61.png)",
        r"url(/\61 .png)",
        r"url(/\000061.png)",
        "url(/\\61\r\n.png)",
        "url(/\\61\t.png)",
        r"url(\/a\.png)",
        r"url(/a\2e png)",
        r"url(/a.\70\6e\67)",
    ] {
        assert_eq!(renamed(sheet), "url(/a-1.png)", "{sheet}");
    }
    assert_eq!(renamed(r#""/\61 .png""#), "\"/a-1.png\"");
    // A text goes on after a line end that is escaped, and one address does
    // not.
    for line in ["\n", "\r", "\r\n", "\x0c"] {
        let sheet = format!("\"/a\\{line}.png\"");
        assert_eq!(renamed(&sheet), "\"/a-1.png\"", "{line:?}");
        let sheet = format!("url(/a\\{line}.png)");
        assert_eq!(renamed(&sheet), sheet, "{line:?}");
    }
    let said = |text: &str| escape(text);
    assert_eq!(said("0;"), (Some('\u{fffd}'), 1));
    assert_eq!(said("d800 "), (Some('\u{fffd}'), 5));
    assert_eq!(said("110000"), (Some('\u{fffd}'), 6));
    assert_eq!(said("0000611"), (Some('a'), 6));
    assert_eq!(said("é"), (Some('é'), 2));
    assert_eq!(said(""), (None, 0));
}

#[test]
fn an_address_is_read_against_its_stylesheet_and_keeps_what_follows_its_path() {
    for (sheet, expected) in [
        ("url(b.woff2)", "url(/css/b-2.woff2)"),
        ("url(./b.woff2)", "url(/css/b-2.woff2)"),
        ("url(../a.png)", "url(/a-1.png)"),
        ("url(../../a.png)", "url(/a-1.png)"),
        ("url(/css/x/../b.woff2)", "url(/css/b-2.woff2)"),
        ("url(/a.png#b)", "url(/a-1.png#b)"),
        ("url(/a.png?#b?c)", "url(/a-1.png?#b?c)"),
        ("url('/a.png?b')", "url('/a-1.png?b')"),
        (r"url(/a.png?\)\'\ b)", r"url(/a-1.png?\29 \27 \20 b)"),
        ("url(/a.png?\\1 b)", "url(/a-1.png?\\1 b)"),
    ] {
        assert_eq!(renamed(sheet), expected);
    }
}

#[test]
fn what_is_no_address_of_the_app_s_is_left_as_it_is() {
    for sheet in [
        "",
        "url(#a.png)",
        "url()",
        "url(data:image/png,/a.png)",
        "url(https://cdn.example/a.png)",
        "url(//cdn.example/a.png)",
        r"url(\\/a.png)",
        "url(/other.png)",
        "url(b.png)",
        "/* url(/a.png) \"/a.png\" */",
        "/* url(/a.png)",
        "my-url(/a.png)",
        "url (/a.png)",
        r"\75rl(/a.png)",
        // No address to CSS, and no text.
        "url(/a.png b)",
        "url(/a.png",
        "url(/a.png\u{1})",
        "url(/a.png(b)",
        "url(b/a.png'c)",
        "\"/a.png\n\"",
        "\"/a.png",
        "\"/a.png'",
    ] {
        assert_eq!(renamed(sheet), sheet);
    }
    // What stands in a comment ends with it, and an address may hold one.
    assert_eq!(renamed("/**/url(/a.png)"), "/**/url(/a-1.png)");
    assert_eq!(
        renamed("url(//a.example/*.png)url(/a.png)"),
        "url(//a.example/*.png)url(/a-1.png)"
    );
    assert_eq!(renamed("'\\''url(/a.png)"), "'\\''url(/a-1.png)");
}

#[test]
fn a_stylesheet_names_a_file_however_it_writes_it() {
    let names = |sheet: &str| names(sheet, "/css/style.css", "/css/a.css");
    assert!(names("@import url(a.css);"));
    assert!(names("@import '/css/a.css'; @import '/b.css';"));
    assert!(!names("/* a.css */ @import '/a.css';"));
}

#[test]
fn the_styles_of_a_page_are_read_and_nothing_else_of_it() {
    let page = |page: &str| {
        restyled(page, |path| {
            (path == "/a.png").then(|| "/a-1.png".to_owned())
        })
    };
    assert_eq!(
        page(
            "<p>url(/a.png)<STYLE media=x>é{a:url(/a.png)}</STYLE>url(/a.png)<style>url(a.png)</style>"
        ),
        "<p>url(/a.png)<STYLE media=x>é{a:url(/a-1.png)}</STYLE>url(/a.png)<style>url(/a-1.png)</style>"
    );
    // One that does not end, one in another's text, and a tag that does not.
    assert_eq!(page("<style>url(/a.png)"), "<style>url(/a-1.png)");
    assert_eq!(
        page("<style>'<style>'url(/a.png)</style>"),
        "<style>'<style>'url(/a-1.png)</style>"
    );
    assert_eq!(page("<p><style url(/a.png)"), "<p><style url(/a.png)");
}
