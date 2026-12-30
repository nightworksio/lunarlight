use super::*;

#[test]
fn a_uri_needs_a_scheme_and_a_reference_does_not() {
    assert!(is_uri("https://example.com/a?b#c"));
    assert!(is_uri("mailto:someone@example.com"));
    assert!(is_uri("urn:oasis:names:specification"));
    assert!(!is_uri("/a") && !is_uri("//example.com") && !is_uri(""));
    assert!(is_uri_reference("/a") && is_uri_reference("") && is_uri_reference("a?b#c"));
    assert!(is_uri_reference("//example.com/a") && is_uri_reference("https://example.com"));
    assert!(!is_uri_reference("a b"));
}

#[test]
fn a_scheme_is_a_letter_and_then_letters_digits_and_three_marks() {
    assert!(is_uri("a+b-c.d9:x"));
    assert!(!is_uri("9a:x"));
    assert!(!is_uri("a_b:x"));
    // What is before the first `:` of a relative reference would be a
    // scheme, so its first segment holds none.
    assert!(!is_uri_reference(":a") && !is_uri_reference("_a:b"));
    assert!(is_uri_reference("./a:b") && is_uri_reference("/a:b"));
}

#[test]
fn an_authority_is_a_user_a_host_and_a_port() {
    assert!(is_uri("http://user:pass@example.com:8080/"));
    assert!(!is_uri("http://us er@example.com/"));
    assert!(!is_uri("http://exa mple.com/"));
    assert!(!is_uri("http://example.com:80a/"));
    assert!(is_uri("http://example.com:/"));
    assert!(is_uri("http://[::1]/") && is_uri("http://[::1]:8080/"));
    assert!(!is_uri("http://[::1/") && !is_uri("http://[::1]x/"));
    assert!(!is_uri("http://[1.2.3.4]/") && !is_uri("http://[::1]:8a/"));
    assert!(is_uri("http://[v1.a:b]/") && is_uri("http://[VF.x]/"));
    assert!(!is_uri("http://[v.a]/") && !is_uri("http://[vg.a]/"));
    assert!(!is_uri("http://[v1.]/") && !is_uri("http://[v1]/"));
    assert!(!is_uri("http://[v1.a b]/"));
}

#[test]
fn a_part_takes_its_own_characters_and_an_escape_of_two_hexadecimal_digits() {
    assert!(is_uri("http://example.com/a%20b?c=d&e#f/g?h"));
    assert!(!is_uri("http://example.com/a%2"));
    assert!(!is_uri("http://example.com/a%2x") && !is_uri("http://example.com/a%x2"));
    assert!(!is_uri("http://example.com/a#b#c"));
    assert!(!is_uri("http://example.com/a?b c"));
    assert!(!is_uri("http://example.com/a\u{e9}"));
}

#[test]
fn an_iri_takes_every_script_and_its_query_the_private_use_areas() {
    assert!(is_iri(
        "https://\u{e9}xample.com/\u{e9}t\u{e9}?\u{e9}#\u{e9}"
    ));
    assert!(is_iri(
        "https://example.com/\u{a0}\u{d7ff}\u{f900}\u{fdcf}\u{fdf0}\u{ffef}"
    ));
    assert!(is_iri("https://example.com/\u{1_0000}\u{e_1000}\u{e_fffd}"));
    assert!(!is_iri("/\u{e9}t\u{e9}"));
    assert!(is_iri_reference("/\u{e9}t\u{e9}") && !is_iri_reference("\u{e9} t"));
    for outside in [
        '\u{9f}',
        '\u{e000}',
        '\u{fdd0}',
        '\u{fff0}',
        '\u{1_fffe}',
        '\u{e_0000}',
        '\u{f_0000}',
    ] {
        assert!(
            !is_iri(&format!("https://example.com/{outside}")),
            "{outside:?}"
        );
    }
    assert!(is_iri(
        "https://example.com/?\u{e000}\u{f8ff}\u{f_0000}\u{10_fffd}"
    ));
    assert!(!is_iri("https://example.com/?\u{f_fffe}"));
    assert!(!is_iri("https://example.com/#\u{e000}"));
    assert!(!is_uri("https://example.com/?\u{e000}"));
}

#[test]
fn a_template_is_literals_and_expressions_in_braces() {
    for taken in [
        "",
        "https://example.com/{user}/repos{?page,per_page}",
        "{+path}{#frag}{.ext}{/seg*}{;p}{?q}{&r}{=s}{,t}{!u}{@v}{|w}",
        "{var:1}{var:9999}{a.b}{a_b%20}",
        "\u{e9}\u{e000}%20",
    ] {
        assert!(is_uri_template(taken), "{taken}");
    }
    for refused in [
        "{user",
        "}",
        "a b",
        "{}",
        "{a,}",
        "{a.}",
        "{.a..b}",
        "{a:0}",
        "{a:10000}",
        "{a:}",
        "{a:1x}",
        "{a b}",
        "{a-b}",
        "%2",
        "\u{9f}",
        "<",
    ] {
        assert!(!is_uri_template(refused), "{refused}");
    }
}
