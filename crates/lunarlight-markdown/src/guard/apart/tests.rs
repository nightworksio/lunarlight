use super::*;
use crate::{Kind, Options, parse};

fn mdx() -> Options {
    Options::new().mdx()
}

/// Where `text` is refused as crossing, if it is read until then.
fn crossing(text: &str, options: &Options) -> Option<usize> {
    let refused = parse(text, options).err()?;
    assert_eq!(refused.reason(), Kind::Crossing, "{text:?}");
    Some(refused.at())
}

fn whole(text: &str, addresses: bool) -> Option<usize> {
    led(text, std::slice::from_ref(&(0..text.len())), addresses)
}

#[test]
fn a_tag_hidden_by_what_a_link_leads_by_is_refused() {
    // Each hides the tags after it from the parse that reads no links.
    for (text, at) in [
        ("[a](b`c) <X>[c</X>` ](d)\n", 2),
        ("[a](b{c) <X>[c</X>} ](d)\n", 2),
        ("[a](b \"{\") <X>[c</X>} ](d)\n", 2),
        ("![a](b '`') <X>[c</X>` ](d)\n", 3),
        ("[a][b`c] <X>[c</X>` ](d)\n\n[b`c]: e\n", 2),
        ("e\n\n> [a](b`c) <X>[c</X>` ](d)\n", 7),
        ("# [a](b`c) <X> ` #\n", 4),
        ("[a](b`c) <X> `\n===\n", 2),
    ] {
        assert_eq!(crossing(text, &mdx()), Some(at), "{text:?}");
        assert_eq!(crossing(text, &mdx().gfm()), Some(at), "{text:?}");
    }
    // Two tags, each of which hides one from that parse and no bracket.
    let text = "[a](<Y c=\">) <X>\"/>[c ![e](<Z d=\">) </X>\"/> ](d)\n";
    assert_eq!(crossing(text, &mdx()), Some(2));
}

#[test]
fn a_bracket_an_address_goes_on_over_is_refused() {
    let gfm = mdx().gfm();
    for (text, at) in [
        ("<Y c=\"https://a\">[b</Y>](c)\n", 15),
        ("<Y c='HTTP://a'>![b</Y>](c)\n", 14),
        ("<Y c=\"(www.a.b\">[b</Y>][r]\n\n[r]: c\n", 14),
        ("# e <Y c=\"d https://a\">[b</Y>](c) #\n", 21),
        ("<Y c=\"https://a\"d='e'>[b</Y>](c)\n", 15),
    ] {
        assert_eq!(crossing(text, &gfm), Some(at), "{text:?}");
    }
    // Without GitHub's additions none of them is an address, and the
    // element is seen to cross the link.
    assert_eq!(crossing("<Y c=\"https://a\">[b</Y>](c)\n", &mdx()), Some(0));
    // What a link leads by goes on over what starts something too.
    let text = "[a](https://x)`q r` <X>[c</X>` ](d)\n";
    assert_eq!(crossing(text, &gfm), Some(2));
}

#[test]
fn a_document_with_addresses_and_links_as_they_are_written_is_read() {
    let both = mdx().gfm();
    for text in [
        "<a href=\"https://a.b/c?d=e\">f [g](h)</a>\n",
        "[<img src=\"https://a.b/c.png\"/>](https://d.e)\n",
        "[<img src=\"https://a.b/c.png\"/>][d]\n\n[d]: e\n",
        "e <a href=\"https://a.b\"/> `f` and [g](https://h.i \"j k\")\n",
        "e <b>f</b> [g](https://en.wikipedia.org/wiki/H_(i)) `j`\n",
        "e <b>f</b> [`g`](h) {i}\n",
        "e <b>f</b>, (see [g](https://h)) or `i`\n",
        "<b>f</b> and `a[0](1, 2)` or `a[0][1]`\n",
        "e <b>f</b> [g][h] and `i`\n\n[h]: j\n",
        // No tag is in the block, so nothing of it is hidden.
        "[a](b \"`\")\n\n<X>c</X>\n",
    ] {
        assert!(parse(text, &both).is_ok(), "{text:?}");
    }
}

#[test]
fn a_block_is_refused_at_its_own_bracket() {
    let text = "a](`<\n\nb](`<";
    assert_eq!(led(text, &[0..5, 7..12], false), Some(1));
    assert_eq!(led(text, std::slice::from_ref(&(7..12)), false), Some(8));
    assert_eq!(led(text, &[], false), None);
    assert_eq!(led("a](`", std::slice::from_ref(&(0..4)), false), None);
}

#[test]
fn what_cannot_be_told_is_refused_where_something_starts_after_it() {
    for text in [
        "](a\\) <b",
        "](\n> a) <b",
        "](a (b) <c",
        "](a \"b\\\" <c",
        "](a \"b\"\n> ) <c",
        "][a\\] <b",
    ] {
        assert_eq!(whole(text, false), Some(0), "{text:?}");
    }
    // What starts something may be the first that a link could lead by.
    assert_eq!(whole("<b ](`", false), Some(3));
    for text in [
        "<b ](a\\)",
        "](a) <b",
        "](a \"b\") <c",
        "<c ](a \"b' d",
        "](a b) <c",
        "][a] <b",
        "][a[ <b",
        "](a",
    ] {
        assert_eq!(whole(text, false), None, "{text:?}");
    }
}

#[test]
fn a_destination_and_a_title_end_where_the_parser_ends_them() {
    let read = |text: &str| resource(text.as_bytes(), 0);
    for (text, end) in [
        (")", 1),
        ("a)b)", 2),
        ("a(b)c)", 6),
        (" a )", 4),
        ("a \"b)\")", 7),
        ("a\n'b' )", 7),
    ] {
        assert_eq!(read(text), Lead::To(end), "{text:?}");
    }
    for text in ["", "a", "a b)", "a \"b", "a \"b\"", "a \"b\" c)"] {
        assert_eq!(read(text), Lead::None, "{text:?}");
    }
    for text in [
        "<a>)", ">a)", "a\\b)", "a<b)", "a{b)", "a`b)", "a (b))", "a >)", "a '\\')", "a '<')",
        "a '{')", "a '`')",
    ] {
        assert_eq!(read(text), Lead::Unclear, "{text:?}");
    }
    let nested = |depth: usize| format!("{}{})", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(read(&nested(32)), Lead::To(65));
    assert_eq!(read(&nested(33)), Lead::None);
}

#[test]
fn a_label_ends_at_the_first_bracket() {
    let read = |text: &str| label(text.as_bytes(), 0);
    assert_eq!(read("]"), Lead::To(1));
    assert_eq!(read("a b]c]"), Lead::To(4));
    for text in ["", "a", "a[b]"] {
        assert_eq!(read(text), Lead::None, "{text:?}");
    }
    for text in ["a\\b]", "a<b]", "a{b]", "a`b]"] {
        assert_eq!(read(text), Lead::Unclear, "{text:?}");
    }
}

#[test]
fn an_address_goes_on_to_a_blank_a_tag_or_a_link_s_end() {
    let over = |text: &str| goes_over(text.as_bytes(), 0, HIDDEN);
    for text in ["/>[", "a]b", "`", "{", "\\"] {
        assert!(over(text), "{text:?}");
    }
    for text in ["", "a", "/> [", "/><[", "](", "][", "] [", "]", "\n["] {
        assert!(!over(text), "{text:?}");
    }
}

#[test]
fn an_address_is_in_the_last_word() {
    let holds = |text: &str| addressed(text.as_bytes(), &(0..text.len()));
    for text in ["https://a", "b HTTP://a", "(www.a", "WWW.a", "b\nwww.a"] {
        assert!(holds(text), "{text:?}");
    }
    for text in ["", "a.b", "a:b", "https://a b", "ww.a", "a@b.c", "://a "] {
        assert!(!holds(text), "{text:?}");
    }
    assert!(!addressed(b"www.a", &(9..12)));
}
