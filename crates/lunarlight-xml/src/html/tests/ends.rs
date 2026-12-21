use super::*;

/// The bytes the element named `name`, the `nth` of that name, stands in.
fn outer_of(text: &str, name: &str, nth: usize) -> String {
    outers(text)
        .into_iter()
        .filter(|(found, _)| found.eq_ignore_ascii_case(name))
        .nth(nth)
        .map_or_else(|| panic!("{text}: no {name} {nth}"), |(_, outer)| outer)
}

#[test]
fn a_paragraph_ends_where_a_block_starts() {
    assert_eq!(
        steps("<p>a<p>b<div>c</div>d"),
        [
            "<<p>", "ta", ">@4", "<<p>", "tb", ">@8", "<<div>", "tc", "></div>", "td", "eof"
        ]
    );
    for block in [
        "address",
        "article",
        "aside",
        "blockquote",
        "center",
        "details",
        "dialog",
        "dir",
        "div",
        "dl",
        "fieldset",
        "figcaption",
        "figure",
        "footer",
        "form",
        "header",
        "hgroup",
        "hr",
        "listing",
        "main",
        "menu",
        "nav",
        "ol",
        "p",
        "plaintext",
        "pre",
        "search",
        "section",
        "summary",
        "table",
        "ul",
        "xmp",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "H1",
    ] {
        let text = format!("<!DOCTYPE html><p>a<{block}>");
        assert_eq!(outer_of(&text, "p", 0), "<p>a", "{block}");
    }
    for inline in [
        "span", "b", "a", "img", "br", "input", "em", "strong", "font", "button",
    ] {
        let text = format!("<p>a<{inline}>b</p>");
        assert_eq!(outer_of(&text, "p", 0), text, "{inline}");
    }
}

#[test]
fn a_table_ends_a_paragraph_only_outside_quirks_mode() {
    let quirks = "<p>a<table></table></p>";
    assert_eq!(outer_of(quirks, "p", 0), quirks);
    for doctype in [
        "<!DOCTYPE html>",
        "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Transitional//EN\" \
         \"http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd\">",
    ] {
        let text = format!("{doctype}<p>a<table></table></p>");
        assert_eq!(outer_of(&text, "p", 0), "<p>a", "{doctype}");
    }
    let old =
        "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.01 Transitional//EN\"><p>a<table></table></p>";
    assert_eq!(outer_of(old, "p", 0), "<p>a<table></table></p>");
    // Only the first thing read decides: a document type after an element
    // is too late.
    let late = "<b></b><!DOCTYPE html><p>a<table></table></p>";
    assert_eq!(outer_of(late, "p", 0), "<p>a<table></table></p>");
    let spaced = " <!-- x --> <!DOCTYPE html><p>a<table>";
    assert_eq!(outer_of(spaced, "p", 0), "<p>a");
}

#[test]
fn an_end_tag_closes_what_is_open_inside_its_element() {
    assert_eq!(
        steps("<p><span>a</p>"),
        ["<<p>", "<<span>", "ta", ">@10", "></p>", "eof"]
    );
    assert_eq!(
        steps("<div><span><b>x</div>"),
        [
            "<<div>", "<<span>", "<<b>", "tx", ">@15", ">@15", "></div>", "eof"
        ]
    );
    assert_eq!(
        steps("<html><body><p>a</body></html>"),
        [
            "<<html>", "<<body>", "<<p>", "ta", ">@16", "></body>", "></html>", "eof"
        ]
    );
    assert_eq!(
        steps("<html><body><p>a"),
        [
            "<<html>", "<<body>", "<<p>", "ta", ">@16", ">@16", ">@16", "eof"
        ]
    );
    // A paragraph in a button is out of a block's reach.
    assert_eq!(
        steps("<p><button><div>"),
        ["<<p>", "<<button>", "<<div>", ">@16", ">@16", ">@16", "eof"]
    );
}

#[test]
fn an_end_tag_with_nothing_to_close_is_stray() {
    assert_eq!(
        steps("<div></p></div>"),
        ["<<div>", "x</p>", "></div>", "eof"]
    );
    assert_eq!(
        steps("<p>a</br>b</p>"),
        ["<<p>", "ta", "x</br>", "tb", "></p>", "eof"]
    );
    assert_eq!(
        steps("<span><div></span></div>"),
        ["<<span>", "<<div>", "x</span>", "></div>", ">@24", "eof"]
    );
    assert_eq!(
        steps("<b><i>x</b>y</i>"),
        ["<<b>", "<<i>", "tx", ">@7", "></b>", "ty", "x</i>", "eof"]
    );
    // An element in a cell is out of reach of an end tag outside it.
    assert_eq!(
        outer_of("<div><table><tr><td></div>x</table></div>", "div", 0),
        "<div><table><tr><td></div>x</table></div>"
    );
}

#[test]
fn a_list_item_ends_at_the_next() {
    assert_eq!(
        steps("<ul><li>a<li>b</ul>"),
        [
            "<<ul>", "<<li>", "ta", ">@9", "<<li>", "tb", ">@14", "></ul>", "eof"
        ]
    );
    let nested = "<li>a<ul><li>b</ul><li>c";
    assert_eq!(outer_of(nested, "li", 0), "<li>a<ul><li>b</ul>");
    assert_eq!(outer_of(nested, "li", 1), "<li>b");
    assert_eq!(outer_of(nested, "li", 2), "<li>c");
    assert_eq!(
        steps("<li><div><li>"),
        ["<<li>", "<<div>", ">@9", ">@9", "<<li>", ">@13", "eof"]
    );
    // `</li>` looks no further than a list.
    assert_eq!(
        steps("<li><ul></li></ul>"),
        ["<<li>", "<<ul>", "x</li>", "></ul>", ">@18", "eof"]
    );
    // Past any other element WHATWG calls special, it closes the item.
    assert_eq!(
        steps("<li><div></li>"),
        ["<<li>", "<<div>", ">@9", "></li>", "eof"]
    );
    let terms = "<dl><dt>a<dd>b<dt>c<dd>d</dl>";
    assert_eq!(outer_of(terms, "dt", 0), "<dt>a");
    assert_eq!(outer_of(terms, "dd", 0), "<dd>b");
    assert_eq!(outer_of(terms, "dt", 1), "<dt>c");
    assert_eq!(outer_of(terms, "dd", 1), "<dd>d");
    assert_eq!(outer_of("<dt><section><dd>", "dt", 0), "<dt><section><dd>");
}

#[test]
fn a_heading_ends_at_another_and_at_any_heading_end_tag() {
    assert_eq!(
        steps("<h1>a<h2>b</h1>"),
        ["<<h1>", "ta", ">@5", "<<h2>", "tb", "></h1>", "eof"]
    );
    assert_eq!(
        steps("<h1><span><h2>"),
        ["<<h1>", "<<span>", "<<h2>", ">@14", ">@14", ">@14", "eof"]
    );
}

#[test]
fn an_option_ends_at_the_next_option_group_or_rule() {
    assert_eq!(
        steps("<select><optgroup><option>a<option>b<optgroup><option>c</select>"),
        [
            "<<select>",
            "<<optgroup>",
            "<<option>",
            "ta",
            ">@27",
            "<<option>",
            "tb",
            ">@36",
            ">@36",
            "<<optgroup>",
            "<<option>",
            "tc",
            ">@55",
            ">@55",
            "></select>",
            "eof"
        ]
    );
    let ruled = "<select><option>a<hr><option>b</select>";
    assert_eq!(outer_of(ruled, "option", 0), "<option>a");
    assert_eq!(outer_of(ruled, "hr", 0), "<hr>");
    let listed = "<datalist><option>a<option>b</datalist>";
    assert_eq!(outer_of(listed, "option", 0), "<option>a");
    assert_eq!(outer_of(listed, "option", 1), "<option>b");
    // A select in a select ends the first, and is passed over.
    assert_eq!(
        steps("<select><option>a<select>b"),
        [
            "<<select>",
            "<<option>",
            "ta",
            ">@17",
            ">@17",
            "x<select>",
            "tb",
            "eof"
        ]
    );
    let inputs = "<select><option>a<input></select>";
    assert_eq!(outer_of(inputs, "select", 0), "<select><option>a");
    let tabled = "<table><tr><td><select><table>";
    assert_eq!(outer_of(tabled, "select", 0), "<select>");
}

#[test]
fn table_parts_end_where_the_next_part_starts() {
    assert_eq!(
        steps("<table><tr><td>a<td>b<tr><td>c</table>"),
        [
            "<<table>",
            "<<tr>",
            "<<td>",
            "ta",
            ">@16",
            "<<td>",
            "tb",
            ">@21",
            ">@21",
            "<<tr>",
            "<<td>",
            "tc",
            ">@30",
            ">@30",
            "></table>",
            "eof"
        ]
    );
    let sections = "<table><thead><tr><th>h<tbody><tr><td>d<tfoot><tr><td>f</table>";
    assert_eq!(outer_of(sections, "thead", 0), "<thead><tr><th>h");
    assert_eq!(outer_of(sections, "tbody", 0), "<tbody><tr><td>d");
    assert_eq!(outer_of(sections, "tfoot", 0), "<tfoot><tr><td>f");
    assert_eq!(outer_of(sections, "th", 0), "<th>h");
    let rows = "<table><tbody><tr><td>a<tr><td>b</tbody></table>";
    assert_eq!(outer_of(rows, "tr", 0), "<tr><td>a");
    assert_eq!(outer_of(rows, "td", 1), "<td>b");
    let cells = "<table><tbody><td>a<th>b</table>";
    assert_eq!(outer_of(cells, "td", 0), "<td>a");
    let captioned = "<table><caption>c<colgroup><col><col><tr><td>x</table>";
    assert_eq!(outer_of(captioned, "caption", 0), "<caption>c");
    assert_eq!(outer_of(captioned, "colgroup", 0), "<colgroup><col><col>");
    let spaced = "<table><colgroup> x</table>";
    assert_eq!(
        steps(spaced),
        [
            "<<table>",
            "<<colgroup>",
            "t ",
            ">@18",
            "tx",
            "></table>",
            "eof"
        ]
    );
    assert_eq!(
        steps("<table><colgroup></colgroup></table>"),
        [
            "<<table>",
            "<<colgroup>",
            "></colgroup>",
            "></table>",
            "eof"
        ]
    );
    let nested = "<table><tr><td><table><tr><td>i</table>o</table>";
    assert_eq!(outer_of(nested, "td", 0), "<td><table><tr><td>i</table>o");
    assert_eq!(
        steps("<table><table>"),
        ["<<table>", ">@7", "<<table>", ">@14", "eof"]
    );
    assert_eq!(
        steps("<table><form><tr><td>a</table>"),
        [
            "<<table>",
            "<<form>",
            ">@13",
            "<<tr>",
            "<<td>",
            "ta",
            ">@22",
            ">@22",
            "></table>",
            "eof"
        ]
    );
    let selected = "<table><tr><td><select><option>a<td>b</table>";
    assert_eq!(outer_of(selected, "select", 0), "<select><option>a");
    assert_eq!(outer_of(selected, "td", 1), "<td>b");
    let caption_cell = "<table><caption><td>x</table>";
    assert_eq!(outer_of(caption_cell, "caption", 0), "<caption>");
    // Table parts in a template that a table includes are elements.
    let part = "<tr><td>a<td>b</tr>";
    assert_eq!(outer_of(part, "td", 0), "<td>a");
    assert_eq!(outer_of(part, "tr", 0), part);
}

#[test]
fn a_table_tag_out_of_place_is_stray() {
    assert_eq!(
        steps("<table><tr><td>a</td></td></tr></tbody></table>"),
        [
            "<<table>",
            "<<tr>",
            "<<td>",
            "ta",
            "></td>",
            "x</td>",
            "></tr>",
            "x</tbody>",
            "></table>",
            "eof"
        ]
    );
    assert_eq!(
        steps("<table></caption></table>"),
        ["<<table>", "x</caption>", "></table>", "eof"]
    );
    assert_eq!(
        steps("<div><td></div>"),
        ["<<div>", "<<td>", "x</div>", ">@15", ">@15", "eof"]
    );
}

#[test]
fn the_head_ends_where_the_body_begins() {
    let text = "<html><head><title>T</title><meta charset=utf-8><body><p>x</body></html>";
    assert_eq!(
        outer_of(text, "head", 0),
        "<head><title>T</title><meta charset=utf-8>"
    );
    assert_eq!(
        steps("<head><title>T</title>\n  Hello"),
        [
            "<<head>",
            "<<title>",
            "tT",
            "></title>",
            "t\n  ",
            ">@25",
            "tHello",
            "eof"
        ]
    );
    assert_eq!(steps("<head>Hi"), ["<<head>", ">@6", "tHi", "eof"]);
    assert_eq!(
        steps("<head><div>"),
        ["<<head>", ">@6", "<<div>", ">@11", "eof"]
    );
    assert_eq!(
        steps("<head><style>a</style><link rel=x></head>"),
        [
            "<<head>",
            "<<style>",
            "ta",
            "></style>",
            "<<link rel=x>",
            ">@34",
            "></head>",
            "eof"
        ]
    );
    assert_eq!(
        steps("<head><template><p>x</template></head>"),
        [
            "<<head>",
            "<<template>",
            "<<p>",
            "tx",
            ">@20",
            "></template>",
            "></head>",
            "eof"
        ]
    );
}

/// A reference gives the tree the characters it says, as WHATWG's tokenizer
/// emits them, so a reference to space is space in a `head` and a
/// `colgroup`, and before the document type, as the space written as it is.
#[test]
fn a_reference_to_space_is_space_where_text_ends_an_element() {
    assert_eq!(
        steps("<head>&#xa\r10F"),
        ["<<head>", "t\n\n", ">@11", "t10F", "eof"]
    );
    assert_eq!(
        steps("<head>\r\n\r\n10F"),
        ["<<head>", "t\n\n", ">@10", "t10F", "eof"]
    );
    assert_eq!(
        steps("<head>&#9;&#10;&#12;&#13;&#32;&Tab;&NewLine;x"),
        ["<<head>", "t\t\n\x0c\r \t\n", ">@44", "tx", "eof"]
    );
    assert_eq!(
        steps("<head> &amp;x"),
        ["<<head>", "t ", ">@7", "t&x", "eof"]
    );
    assert_eq!(
        steps("<head>&nbsp;x"),
        ["<<head>", ">@6", "t\u{a0}x", "eof"]
    );
    assert_eq!(
        steps("<table><colgroup>&#32;x</table>"),
        [
            "<<table>",
            "<<colgroup>",
            "t ",
            ">@22",
            "tx",
            "></table>",
            "eof"
        ]
    );
    let spaced = "&#32;<!DOCTYPE html><p>a<table>";
    assert_eq!(outer_of(spaced, "p", 0), "<p>a");
    // The fuzz target `xml_parse` found it: `&#xa`, without its `;`, read
    // as text that ends the `head`, where the line ends that `Escape`
    // writes in its place stay in it.
    let found = "\"><>r:\rfa>><<head>&#xa\r10F&l`";
    let options = Options::new(2)
        .text(8)
        .doctype(crate::Doctype::Named)
        .entities(crate::Entities::Kept)
        .html();
    assert_eq!(
        steps_within(found, options),
        [
            "t\"><>r:\nfa>><",
            "<<head>",
            "t\n\n",
            ">@23",
            "t10F&l`",
            "eof"
        ]
    );
}

#[test]
fn ruby_annotations_end_at_the_next() {
    let text = "<ruby>a<rb>b<rt>c<rp>(<rt>d</ruby>";
    assert_eq!(outer_of(text, "rb", 0), "<rb>b");
    assert_eq!(outer_of(text, "rt", 0), "<rt>c");
    assert_eq!(outer_of(text, "rp", 0), "<rp>(");
    assert_eq!(outer_of(text, "rt", 1), "<rt>d");
    let container = "<ruby><rtc><rt>a<rtc>b</ruby>";
    assert_eq!(outer_of(container, "rtc", 0), "<rtc><rt>a");
    assert_eq!(outer_of(container, "rt", 0), "<rt>a");
    // Outside a ruby nothing ends them.
    assert_eq!(outer_of("<rt>a<rp>b", "rt", 0), "<rt>a<rp>b");
}

#[test]
fn a_button_link_or_nobr_ends_at_the_next_of_its_kind() {
    for name in ["button", "a", "nobr"] {
        let text = format!("<{name}>x<{name}>y");
        assert_eq!(outer_of(&text, name, 0), format!("<{name}>x"), "{name}");
    }
    let form = "<form><form></form>";
    assert_eq!(steps(form), ["<<form>", "x<form>", "></form>", "eof"]);
    assert_eq!(
        steps("<form><table><form></table></form>"),
        [
            "<<form>",
            "<<table>",
            "x<form>",
            "></table>",
            "></form>",
            "eof"
        ]
    );
    let templated = "<form><template><form></form></template></form>";
    assert_eq!(outer_of(templated, "form", 1), "<form></form>");
}

#[test]
fn what_a_table_holds_ends_as_the_part_it_is_in_says() {
    let cases: &[(&str, &[&str])] = &[
        // A caption holds what is no table part, a table among it.
        (
            "<table><caption><b>x</b></caption></table>",
            &[
                "<<table>",
                "<<caption>",
                "<<b>",
                "tx",
                "></b>",
                "></caption>",
                "></table>",
                "eof",
            ],
        ),
        (
            "<table><caption><table></table></caption></table>",
            &[
                "<<table>",
                "<<caption>",
                "<<table>",
                "></table>",
                "></caption>",
                "></table>",
                "eof",
            ],
        ),
        // A table part ends what is open inside its table.
        (
            "<table><b><tr><td>x",
            &[
                "<<table>", "<<b>", ">@10", "<<tr>", "<<td>", "tx", ">@19", ">@19", ">@19", "eof",
            ],
        ),
        // A section outside a table ends at the next part, which the body
        // then holds.
        (
            "<div><tbody><caption>x",
            &[
                "<<div>",
                "<<tbody>",
                ">@12",
                "<<caption>",
                "tx",
                ">@22",
                ">@22",
                "eof",
            ],
        ),
        // A form in a table is closed by its own tag.
        (
            "<table><form>x</table>",
            &["<<table>", "<<form>", ">@13", "tx", "></table>", "eof"],
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(steps(text), *expected, "{text}");
    }
}

#[test]
fn a_select_holds_what_is_no_table_part_and_a_second_head_is_stray() {
    assert_eq!(
        steps("<select><b>x</b></select>"),
        ["<<select>", "<<b>", "tx", "></b>", "></select>", "eof"]
    );
    assert_eq!(
        steps("<html><head></head><head></head></html>"),
        [
            "<<html>", "<<head>", "></head>", "x<head>", "x</head>", "></html>", "eof"
        ]
    );
}

#[test]
fn a_list_or_a_button_stands_between_an_end_tag_and_what_it_would_close() {
    assert_eq!(
        steps("<ul><li><ol></li></ol></li></ul>"),
        [
            "<<ul>", "<<li>", "<<ol>", "x</li>", "></ol>", "></li>", "></ul>", "eof"
        ]
    );
    assert_eq!(
        steps("<p><button></p></button></p>"),
        ["<<p>", "<<button>", "x</p>", "></button>", "></p>", "eof"]
    );
    // What else stands between them is closed with the `p`.
    assert_eq!(
        steps("<b><p><colgroup></p>"),
        [
            "<<b>",
            "<<p>",
            "<<colgroup>",
            ">@16",
            "></p>",
            ">@20",
            "eof"
        ]
    );
}
