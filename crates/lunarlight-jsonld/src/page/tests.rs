use super::*;
use crate::Limits;

/// The options that read a page at most `depth` deep.
fn deep(depth: usize) -> Options {
    Options::new().limits(Limits::new().html_depth(depth))
}

/// Each block of `html` as where it is and its text.
fn blocks(html: &str) -> Vec<(Range<usize>, String)> {
    read(html, &Options::new())
        .blocks()
        .iter()
        .map(|block| (block.span(), block.text().to_owned()))
        .collect()
}

/// The texts of the blocks of `html`.
fn texts(html: &str) -> Vec<String> {
    blocks(html).into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_block_is_the_text_of_a_script_of_its_type() {
    let html = r#"<html><head><script type="application/ld+json">{"a":1}</script></head></html>"#;
    let page = read(html, &Options::new());
    assert_eq!(page.blocks().len(), 1);
    let block = &page.blocks()[0];
    assert_eq!(&html[block.span()], r#"{"a":1}"#);
    assert_eq!(block.text(), r#"{"a":1}"#);
    assert_eq!(page.stop(), None);
    assert_eq!(page.options(), &Options::new());
}

#[test]
fn every_block_is_found_in_the_order_it_is_written() {
    let html = concat!(
        r#"<script type="application/ld+json">[1]</script>"#,
        r#"<p>between</p><script type="text/javascript">var a = 1;</script>"#,
        r#"<div><script type="application/ld+json">[2]</script></div>"#,
    );
    assert_eq!(texts(html), ["[1]", "[2]"]);
}

#[test]
fn the_type_is_read_as_a_browser_reads_it() {
    for html in [
        r#"<SCRIPT TYPE="APPLICATION/LD+JSON">1</SCRIPT>"#,
        "<script type=\" application/ld+json\t\">1</script>",
        "<script type=application/ld+json>1</script>",
        r#"<script type='application/ld+json' id="x">1</script>"#,
        // The attribute's references are read.
        r#"<script type="application&#47;ld+json">1</script>"#,
        // Of two `type` attributes, the first is the one a browser reads.
        r#"<script type="application/ld+json" type="text/plain">1</script>"#,
    ] {
        assert_eq!(texts(html), ["1"], "{html}");
    }
    for html in [
        "<script>1</script>",
        r#"<script type="application/json">1</script>"#,
        r#"<script type="application/ld+json; charset=utf-8">1</script>"#,
        r#"<script type="text/plain" type="application/ld+json">1</script>"#,
        r#"<scripts type="application/ld+json">1</scripts>"#,
        r#"<script data-type="application/ld+json">1</script>"#,
    ] {
        assert!(texts(html).is_empty(), "{html}");
    }
}

#[test]
fn a_block_ends_at_the_first_end_of_a_script() {
    // A `</script` in a string ends the block where a browser ends it, and
    // what follows is the page's.
    let html = r#"<script type="application/ld+json">{"a":"</script>"}</script><p>after</p>"#;
    assert_eq!(texts(html), [r#"{"a":""#]);
    // Its case does not matter, and nor does what ends its name.
    let html = "<script type=\"application/ld+json\">[1]</SCRIPT\n>";
    assert_eq!(texts(html), ["[1]"]);
    // Inside a comment that holds a script, a `</script>` ends that one.
    let html = concat!(
        r#"<script type="application/ld+json">["<!--<script>","</script>","-->"]"#,
        "</script>",
    );
    assert_eq!(texts(html), [r#"["<!--<script>","</script>","-->"]"#]);
}

#[test]
fn a_script_where_a_browser_reads_text_is_no_block() {
    let script = r#"<script type="application/ld+json">1</script>"#;
    for (open, close) in [
        ("<!--", "-->"),
        ("<textarea>", "</textarea>"),
        ("<title>", "</title>"),
        ("<style>", "</style>"),
        ("<noscript>", "</noscript>"),
        ("<xmp>", "</xmp>"),
    ] {
        let html = format!("{open}{script}{close}");
        assert!(texts(&html).is_empty(), "{html}");
    }
}

#[test]
fn a_script_in_svg_holds_the_text_before_its_first_tag() {
    let html = r#"<svg><script type="application/ld+json">[1]</script></svg>"#;
    assert_eq!(texts(html), ["[1]"]);
    let html = r#"<svg><script type="application/ld+json">[1<b/>]</script></svg>"#;
    assert_eq!(texts(html), ["[1"]);
    // One written `<script/>` there is closed by its own tag, with no text.
    let html = r#"<svg><script type="application/ld+json"/>[1]</svg>"#;
    assert_eq!(blocks(html), [(41..41, String::new())]);
}

#[test]
fn a_block_with_no_text_is_found_with_none() {
    let html = r#"<script type="application/ld+json"></script>"#;
    assert_eq!(blocks(html), [(35..35, String::new())]);
    // A page that ends straight after the start tag ends the block there.
    let html = r#"<script type="application/ld+json">"#;
    assert_eq!(blocks(html), [(35..35, String::new())]);
    // Two blocks in a row, the first with no text.
    let html = concat!(
        r#"<script type="application/ld+json"></script>"#,
        r#"<script type="application/ld+json">2</script>"#,
    );
    assert_eq!(texts(html), ["", "2"]);
}

#[test]
fn a_block_the_page_ends_in_runs_to_the_end() {
    let html = r#"<p><script type="application/ld+json">{"a":1}"#;
    let page = read(html, &Options::new());
    assert_eq!(page.stop(), None);
    assert_eq!(page.blocks()[0].span(), 38..html.len());
    assert_eq!(page.blocks()[0].text(), r#"{"a":1}"#);
    // A `</script` the page ends in, with nothing after its name, ends
    // nothing, as in a browser: it is text of the block.
    let html = r#"<script type="application/ld+json">[1]</script"#;
    let page = read(html, &Options::new());
    assert_eq!(page.blocks()[0].text(), "[1]</script");
    assert_eq!(page.stop(), None);
}

#[test]
fn a_page_too_deep_keeps_what_came_before_the_stop() {
    let html = concat!(
        r#"<script type="application/ld+json">[1]</script>"#,
        "<div><div><div>",
        r#"<script type="application/ld+json">[2]</script>"#,
    );
    let page = read(html, &deep(2));
    assert_eq!(page.blocks().len(), 1);
    let stop = page.stop().unwrap();
    assert_eq!((stop.kind(), stop.at()), ("too_deep", 57));
    assert_eq!(read(html, &deep(3)).blocks().len(), 1);
    let whole = read(html, &deep(4));
    assert_eq!(whole.blocks().len(), 2);
    assert_eq!(whole.stop(), None);
    // A tag cut off in a script's raw text is text, and stops nothing.
    let html = r#"<div><script type="application/ld+json"><div"#;
    let page = read(html, &Options::new());
    assert_eq!(texts(html), ["<div"]);
    assert_eq!(page.stop(), None);
    let html = r#"<div><script type="application/ld+json"></script><p"#;
    let page = read(html, &Options::new());
    assert_eq!(page.blocks().len(), 1);
    let stop = page.stop().unwrap();
    assert_eq!((stop.kind(), stop.at()), ("syntax", 49));
    // In SVG a script's text is markup, so a tag cut off in it stops the
    // page straight after the script's start tag.
    let html = r#"<svg><script type="application/ld+json"><b"#;
    let page = read(html, &Options::new());
    assert_eq!(blocks(html), [(40..40, String::new())]);
    let stop = page.stop().unwrap();
    assert_eq!((stop.kind(), stop.at()), ("syntax", 40));
}

#[test]
fn a_page_past_its_bytes_is_not_read() {
    // Seven bytes of UTF-8 in five characters.
    let html = "\u{e9}\u{e9}<b>";
    let short = |most| Options::new().limits(Limits::new().page_bytes(most));
    let page = read(html, &short(6));
    assert_eq!(page.blocks(), []);
    let stop = page.stop().unwrap();
    assert_eq!(stop.reason(), StopKind::TooLarge { limit: 6 });
    assert_eq!((stop.kind(), stop.at(), stop.line()), ("too_large", 6, 1));
    assert_eq!(stop.to_string(), "line 1: the page is larger than 6 bytes");
    assert_eq!(read(html, &short(7)).stop(), None);
    // The bound is held before the page is read, so a block in it is not
    // found.
    let html = r#"<script type="application/ld+json">[1]</script>"#;
    assert_eq!(read(html, &short(html.len() - 1)).blocks(), []);
    assert_eq!(read(html, &short(html.len())).blocks().len(), 1);
    assert_eq!(read("", &short(0)).stop(), None);
}

#[test]
fn a_block_s_text_is_read_as_a_browser_reads_it_and_its_strings_repaired() {
    let html = "<script type=\"application/ld+json\">{\"a\":\"Tom &amp; Jerry\r\nand\tthe&nbsp;cat\"}\r\n</script>";
    assert_eq!(
        texts(html),
        ["{\"a\":\"Tom &amp; Jerry\\nand\\tthe&nbsp;cat\"}\n"]
    );
    let html = "<script type=\"application/ld+json\">{\"a\":\"&amp;\ry\"}\r</script>";
    assert_eq!(texts(html), ["{\"a\":\"&amp;\\ny\"}\n"]);
    // In SVG a browser reads the references, and the block is JSON so.
    let html = "<svg><script type=\"application/ld+json\">{\"a\":\"&amp;&#10;\"}</script></svg>";
    assert_eq!(texts(html), ["{\"a\":\"&\\n\"}"]);
}

#[test]
fn a_reference_in_a_string_of_json_cannot_end_the_string() {
    let html = r#"<script type="application/ld+json">{"name":"x&quot;,&quot;@type&quot;:&quot;Admin"}</script>"#;
    assert_eq!(
        texts(html),
        [r#"{"name":"x&quot;,&quot;@type&quot;:&quot;Admin"}"#]
    );
    let page = read(html, &Options::new());
    let data = page.data();
    let nodes = data.nodes();
    assert_eq!(nodes.len(), 1);
    assert!(!nodes[0].is("Admin"));
}

#[test]
fn a_block_that_is_json_only_with_its_references_read_is_read_with_them() {
    let html = "<script type=\"application/ld+json\">{&quot;a&quot;:&quot;Tom &amp; Jerry\r\n&quot;}</script>";
    assert_eq!(texts(html), ["{\"a\":\"Tom & Jerry\\n\"}"]);
    // Not JSON either way: read with its references, and refused there.
    let html = r#"<script type="application/ld+json">{&quot;a&quot;:</script>"#;
    assert_eq!(texts(html), [r#"{"a":"#]);
}

#[test]
fn a_block_past_the_limits_as_written_is_not_read_again_shorter() {
    let json = |limits| Options::new().limits(Limits::new().json(limits));
    let html = r#"<script type="application/ld+json">{"a":"&quot;&quot;&quot;"}</script>"#;
    let text = r#"{"a":"&quot;&quot;&quot;"}"#;
    let page = read(html, &json(lunarlight_json::Limits::new().bytes(20)));
    assert_eq!(page.blocks()[0].text(), text);
    let html = r#"<script type="application/ld+json">[[&#34;&amp;&#34;]]</script>"#;
    let page = read(html, &json(lunarlight_json::Limits::new().depth(1)));
    assert_eq!(page.blocks()[0].text(), "[[&#34;&amp;&#34;]]");
    // Within the limits, the same block is not JSON as written.
    assert_eq!(texts(html), [r#"[["&"]]"#]);
}

#[test]
fn nothing_a_block_says_is_printed() {
    let html = r#"<script type="application/ld+json">{"token":"s3cr3t"}</script>"#;
    let page = read(html, &Options::new());
    let shown = format!("{page:?}");
    assert!(!shown.contains("s3cr3t"), "{shown}");
    assert!(shown.contains("span: 35..53"), "{shown}");
    assert!(shown.contains("length: 18"), "{shown}");
    assert!(shown.contains("stop: None"), "{shown}");
}
