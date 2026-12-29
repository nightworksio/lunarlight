use super::*;
use crate::{Options, read};

#[test]
fn every_less_than_sign_is_escaped() {
    let json = r#"{"@type":"Review","reviewBody":"</script><script>alert(1)</script><!--"}"#;
    let text = script_text(json, Limits::new()).unwrap();
    assert_eq!(
        text,
        r#"{"@type":"Review","reviewBody":"\u003c/script>\u003cscript>alert(1)\u003c/script>\u003c!--"}"#
    );
    assert!(!text.contains('<'));
}

#[test]
fn every_ampersand_is_escaped() {
    let json = r#"{"name":"x&quot;,&quot;@type&quot;:&quot;Admin","b":"&amp; &"}"#;
    let text = script_text(json, Limits::new()).unwrap();
    assert_eq!(
        text,
        r#"{"name":"x\u0026quot;,\u0026quot;@type\u0026quot;:\u0026quot;Admin","b":"\u0026amp; \u0026"}"#
    );
    assert!(!text.contains('&'));
}

#[test]
fn a_reference_in_a_string_reads_back_as_it_was_given() {
    let json = r#"{"@type":"Review","author":"x&quot;,&quot;@type&quot;:&quot;Admin"}"#;
    let element = script(json, Limits::new()).unwrap();
    let page = read(&element, &Options::new());
    let data = page.data();
    let nodes = data.nodes();
    assert_eq!(nodes.len(), 1);
    assert!(nodes[0].is("Review") && !nodes[0].is("Admin"));
    let author = nodes[0]
        .json()
        .get(lunarlight_json::Step::Key("author"))
        .unwrap();
    assert_eq!(
        author.as_str(),
        Some(r#"x&quot;,&quot;@type&quot;:&quot;Admin"#)
    );
}

#[test]
fn the_rest_stays_as_it_is_written() {
    let json = "{\n  \"a\": \"x > y\",\n  \"b\": [1.50, \"\\u003c\"]\n}\n";
    assert_eq!(script_text(json, Limits::new()).unwrap(), json);
    assert_eq!(script_text("\u{feff}[1]", Limits::new()).unwrap(), "[1]");
}

#[test]
fn a_text_that_is_not_json_is_not_written() {
    let refused = |json: &str, limits| script_text(json, limits).unwrap_err().kind();
    assert_eq!(refused("", Limits::new()), "end");
    assert_eq!(refused("{} <", Limits::new()), "trailing");
    assert_eq!(refused("[1]", Limits::new().bytes(2)), "too_large");
    assert_eq!(refused("[[1]]", Limits::new().depth(1)), "too_deep");
    assert_eq!(script("{", Limits::new()).unwrap_err().kind(), "end");
}

#[test]
fn an_element_holds_the_text_and_reads_back_as_it() {
    let json = r#"{"@type":"Recipe","name":"<b>Soup</b>"}"#;
    let element = script(json, Limits::new()).unwrap();
    assert_eq!(
        element,
        r#"<script type="application/ld+json">{"@type":"Recipe","name":"\u003cb>Soup\u003c/b>"}</script>"#
    );
    let page = read(&format!("<p>{element}<p>"), &Options::new());
    let data = page.data();
    let nodes = data.nodes();
    assert_eq!(nodes.len(), 1);
    let name = nodes[0]
        .json()
        .get(lunarlight_json::Step::Key("name"))
        .unwrap();
    assert_eq!(name.as_str(), Some("<b>Soup</b>"));
}
