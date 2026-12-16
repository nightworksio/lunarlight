use super::super::text;
use super::*;
use crate::{Kind, Limits};

const DEPTH: usize = 128;

#[test]
fn within_the_limits_it_reads_as_text_does() {
    for html in [
        "",
        "plain",
        "<p>A <b>bold</b> <a href=\"https://example.org/r\">release</a>.</p>",
        "<h1>Title</h1><p>Caf&eacute; &amp; more&nbsp;here</p>",
        "<ul><li>one<ul><li>two</li></ul></li><li>three</li></ul><ol start=\"3\"><li>c</li></ol>",
        "<blockquote><p>quoted</p><blockquote>again</blockquote></blockquote>",
        "<pre>  code\n  kept</pre><br>after",
        "<script>x()</script><style>p{}</style><template>t</template>shown",
        "a<b",
    ] {
        let read = text(html, Limits::default()).unwrap();
        assert_eq!(text_flattened(html, DEPTH), read, "{html:?}");
    }
}

#[test]
fn a_long_text_is_read_whole() {
    let html = "<p>word &amp; word</p>".repeat(20_000);
    assert!(html.len() > Limits::default().most_bytes());
    let error = text(&html, Limits::default()).unwrap_err();
    assert!(matches!(error.reason(), Kind::TooLarge { .. }));
    let read = text_flattened(&html, DEPTH);
    assert_eq!(read, vec!["word & word"; 20_000].join("\n\n"));
}

#[test]
fn past_the_depth_the_text_is_kept_beside_the_deepest_element() {
    let nested = "<ul><li>a<ul><li>b<ul><li>c</li></ul></li></ul></li></ul>";
    assert_eq!(text_flattened(nested, 6), "- a\n  - b\n    - c");
    // The third list is the deepest, and its item is read beside the
    // others in it, holding nothing, and its text after it.
    assert_eq!(text_flattened(nested, 5), "- a\n  - b\n    -\n\nc");
    // Past the second item, the third list holds nothing, and the third
    // item ends the second, as an item does, beside it.
    assert_eq!(text_flattened(nested, 4), "- a\n  - b\n\n  - c");
    let error = text(nested, Limits::default().depth(5)).unwrap_err();
    assert_eq!(error.reason(), Kind::TooDeep { limit: 5 });
    // At no depth at all, every element is beside the others: each item
    // holds nothing, and each text is a block of its own after one.
    assert_eq!(text_flattened(nested, 0), "-\n\na\n\n-\n\nb\n\n-\n\nc");
    assert_eq!(text_flattened("<p>a</p><p>b</p>", 0), "a\n\nb");
}

#[test]
fn what_is_never_shown_is_left_out_past_the_depth_too() {
    let deep = "<div>".repeat(4);
    for dropped in [
        "<script>steal()</script>",
        "<style>p { color: red }</style>",
        "<iframe>frame</iframe>",
        "<noscript>no</noscript>",
        "<script>a</p>b",
    ] {
        let html = format!("{deep}{dropped}kept");
        let kept = if dropped.ends_with('b') { "" } else { "kept" };
        assert_eq!(text_flattened(&html, 2), kept, "{dropped:?}");
    }
    // An element that holds others holds nothing past the depth, so its
    // text is shown with the rest.
    assert_eq!(
        text_flattened(&format!("{deep}<template>t</template>x"), 2),
        "tx"
    );
}

#[test]
fn html_nested_without_end_is_read_in_a_loop() {
    let deep = "<div><b>".repeat(20_000) + "deep";
    assert_eq!(text_flattened(&deep, DEPTH), "deep");
    let quotes = "<blockquote>".repeat(20_000) + "q";
    assert_eq!(
        text_flattened(&quotes, DEPTH),
        format!("{}q", "> ".repeat(DEPTH))
    );
    // With no bound at all, the reader nests it all, on the heap, in time
    // that grows with the square of the depth.
    let unbounded = "<div>".repeat(2_000) + "all";
    assert_eq!(text_flattened(&unbounded, usize::MAX), "all");
}
