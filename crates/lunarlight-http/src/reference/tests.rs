use super::*;

const BASE: &str = "http://a/b/c/d;p?q";

#[test]
fn a_reference_splits_into_its_five_parts() {
    assert_eq!(
        split("http://u@a:1/p/q?x=1#f"),
        Parts {
            scheme: Some("http"),
            authority: Some("u@a:1"),
            path: "/p/q",
            query: Some("x=1"),
            fragment: Some("f"),
        }
    );
    assert_eq!(
        split("a/b:c?#"),
        Parts {
            scheme: None,
            authority: None,
            path: "a/b:c",
            query: Some(""),
            fragment: Some(""),
        }
    );
    assert_eq!(
        split(":x"),
        Parts {
            scheme: None,
            authority: None,
            path: ":x",
            query: None,
            fragment: None,
        }
    );
    assert_eq!(
        split("//h#a?b"),
        Parts {
            scheme: None,
            authority: Some("h"),
            path: "",
            query: None,
            fragment: Some("a?b"),
        }
    );
}

/// RFC 3986 §5.4.1, every normal example.
#[test]
fn the_normal_examples_of_rfc_3986_resolve_as_it_says() {
    let examples = [
        ("g:h", "g:h"),
        ("g", "http://a/b/c/g"),
        ("./g", "http://a/b/c/g"),
        ("g/", "http://a/b/c/g/"),
        ("/g", "http://a/g"),
        ("//g", "http://g"),
        ("?y", "http://a/b/c/d;p?y"),
        ("g?y", "http://a/b/c/g?y"),
        ("#s", "http://a/b/c/d;p?q#s"),
        ("g#s", "http://a/b/c/g#s"),
        ("g?y#s", "http://a/b/c/g?y#s"),
        (";x", "http://a/b/c/;x"),
        ("g;x", "http://a/b/c/g;x"),
        ("g;x?y#s", "http://a/b/c/g;x?y#s"),
        ("", "http://a/b/c/d;p?q"),
        (".", "http://a/b/c/"),
        ("./", "http://a/b/c/"),
        ("..", "http://a/b/"),
        ("../", "http://a/b/"),
        ("../g", "http://a/b/g"),
        ("../..", "http://a/"),
        ("../../", "http://a/"),
        ("../../g", "http://a/g"),
    ];
    for (reference, whole) in examples {
        assert_eq!(
            resolve(BASE, reference).as_deref(),
            Some(whole),
            "{reference}"
        );
    }
}

/// RFC 3986 §5.4.2, every abnormal example, read strictly.
#[test]
fn the_abnormal_examples_of_rfc_3986_resolve_as_it_says() {
    let examples = [
        ("../../../g", "http://a/g"),
        ("../../../../g", "http://a/g"),
        ("/./g", "http://a/g"),
        ("/../g", "http://a/g"),
        ("g.", "http://a/b/c/g."),
        (".g", "http://a/b/c/.g"),
        ("g..", "http://a/b/c/g.."),
        ("..g", "http://a/b/c/..g"),
        ("./../g", "http://a/b/g"),
        ("./g/.", "http://a/b/c/g/"),
        ("g/./h", "http://a/b/c/g/h"),
        ("g/../h", "http://a/b/c/h"),
        ("g;x=1/./y", "http://a/b/c/g;x=1/y"),
        ("g;x=1/../y", "http://a/b/c/y"),
        ("g?y/./x", "http://a/b/c/g?y/./x"),
        ("g?y/../x", "http://a/b/c/g?y/../x"),
        ("g#s/./x", "http://a/b/c/g#s/./x"),
        ("g#s/../x", "http://a/b/c/g#s/../x"),
        ("http:g", "http:g"),
    ];
    for (reference, whole) in examples {
        assert_eq!(
            resolve(BASE, reference).as_deref(),
            Some(whole),
            "{reference}"
        );
    }
}

#[test]
fn a_base_without_a_scheme_is_no_base() {
    assert_eq!(resolve("/b/c", "g"), None);
    assert_eq!(resolve("", "http://a/"), None);
    assert_eq!(resolve(":b", "g"), None);
}

#[test]
fn the_base_s_fragment_is_never_carried() {
    assert_eq!(resolve("http://a/b#f", "").as_deref(), Some("http://a/b"));
    assert_eq!(
        resolve("http://a/b?q#f", "#g").as_deref(),
        Some("http://a/b?q#g")
    );
}

#[test]
fn a_path_below_a_bare_authority_is_below_its_root() {
    assert_eq!(resolve("http://a", "g").as_deref(), Some("http://a/g"));
    assert_eq!(resolve("http://a?q", "").as_deref(), Some("http://a?q"));
}

#[test]
fn a_base_with_no_slash_in_its_path_is_replaced_whole() {
    assert_eq!(resolve("urn:x", "y").as_deref(), Some("urn:y"));
    assert_eq!(resolve("data:x", "/y").as_deref(), Some("data:/y"));
}

#[test]
fn a_reference_with_an_authority_keeps_its_own_query_and_path() {
    assert_eq!(
        resolve("https://a/b?q", "//c/./d/../e?r").as_deref(),
        Some("https://c/e?r")
    );
    assert_eq!(
        resolve("https://u:p@a/b/c", "d").as_deref(),
        Some("https://u:p@a/b/d")
    );
}

#[test]
fn dots_are_taken_out_step_by_step() {
    assert_eq!(without_dots("/a/b/c/./../../g"), "/a/g");
    assert_eq!(without_dots("mid/content=5/../6"), "mid/6");
    assert_eq!(without_dots("/.."), "/");
    assert_eq!(without_dots("/."), "/");
    assert_eq!(without_dots("a/.."), "/");
    assert_eq!(without_dots(""), "");
    assert_eq!(without_dots("//x"), "//x");
    assert_eq!(without_dots("../a/./b"), "a/b");
    assert_eq!(without_dots("./a"), "a");
    assert_eq!(without_dots("."), "");
    assert_eq!(without_dots(".."), "");
}

#[test]
fn the_parts_written_again_are_the_text() {
    let texts = [
        "",
        "http://u:p@a:1/p/q?x=1#f",
        "a/b:c?#",
        "//h#a?b",
        ":x",
        "g?y/../x",
        "mailto:a@b",
        "?",
        "#",
        "//",
    ];
    for text in texts {
        let parts = split(text);
        let mut written = String::new();
        if let Some(scheme) = parts.scheme {
            written.push_str(scheme);
            written.push(':');
        }
        if let Some(authority) = parts.authority {
            written.push_str("//");
            written.push_str(authority);
        }
        written.push_str(parts.path);
        if let Some(query) = parts.query {
            written.push('?');
            written.push_str(query);
        }
        if let Some(fragment) = parts.fragment {
            written.push('#');
            written.push_str(fragment);
        }
        assert_eq!(written, text);
    }
}

#[test]
fn the_parts_are_shown_by_their_scheme_and_their_lengths() {
    let shown = format!("{:?}", split("https://u:hunter2@a/p?token=t#f"));
    assert_eq!(
        shown,
        "Parts { scheme: Some(\"https\"), authority: Some(11), path: 2, query: Some(7), fragment: Some(1) }"
    );
    assert!(!shown.contains("hunter2"));
}
